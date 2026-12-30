//! Transactional writer: prepare, verify, back up, then atomic replacement.
use crate::{jpeg,xmp,verify,read_photo,write_plan::{plan,Plan,WriteOptions,WritePatch},MetadataSnapshot};
use exifkit::{Exif,ExifReader,ExifWriter,tag};
use exifkit::ifd::IfdKind;
use exifkit::tag::Tag;
use serde::Serialize;
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,FileTimes,Metadata},io::{BufReader,BufWriter,Write},path::{Path,PathBuf}};
use tempfile::NamedTempFile;

const WRITE_LIMIT:u64=1_000_000_000;
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct WriteReport{
    pub path:PathBuf,
    pub backup:Option<PathBuf>,
    pub format:String,
    pub image_blocks_verified:usize,
    pub standard_exif_written:bool,
    pub snapshot:MetadataSnapshot,
}
fn safe_meta(path:&Path)->Result<Metadata,String>{
    let m=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !m.file_type().is_file(){return Err("Only regular, non-symlink files can be written".into());}
    #[cfg(unix)] {
        use std::os::unix::fs::MetadataExt;
        if m.nlink()!=1{return Err("Hard-linked files cannot be safely replaced".into());}
    }
    if m.len()>=WRITE_LIMIT{return Err("Files of 1 GB or larger are outside the current write limit".into());}
    Ok(m)
}
fn unchanged(path:&Path,baseline:&Metadata,hash:&[u8;32])->Result<(),String>{
    let m=safe_meta(path)?;
    if m.len()!=baseline.len() || m.modified().ok()!=baseline.modified().ok() {return Err("Original file changed concurrently".into());}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        if m.ino()!=baseline.ino()||m.dev()!=baseline.dev(){return Err("Original file was replaced concurrently".into());}
    }
    if &verify::digest(path)?!=hash{return Err("Original file data changed concurrently".into());}
    Ok(())
}
fn tmp(path:&Path)->Result<NamedTempFile,String>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let suffix=format!(".{}",path.extension().and_then(|e|e.to_str()).unwrap_or("tmp"));
    tempfile::Builder::new().prefix(".filmmeta-").suffix(&suffix).tempfile_in(parent).map_err(|e|e.to_string())
}
fn read_exif(path:&Path,is_jpeg:bool)->Result<Exif,String>{
    match ExifReader::new().read_from(File::open(path).map_err(|e|e.to_string())?){
        Ok((exif,diag))=>{
            if diag.iter().next().is_some(){return Err(format!("EXIF diagnostics; refusing potentially unsafe write: {diag:?}"));}
            Ok(exif)
        },
        Err(exifkit::Error::NoExif) if is_jpeg=>Ok(Exif::new()),
        Err(e)=>Err(e.to_string()),
    }
}
fn standard_tag(key:&str)->Result<(Tag,u16,String),String>{
    let (tag,ifd)=match key{
        "Exif.Image.Make"=>(Tag::MAKE,"IFD0"),
        "Exif.Image.Model"=>(Tag::MODEL,"IFD0"),
        "Exif.Photo.LensMake"=>(Tag::LENS_MAKE,"IFD0/34665:0"),
        "Exif.Photo.LensModel"=>(Tag::LENS_MODEL,"IFD0/34665:0"),
        "Exif.Photo.LensSerialNumber"=>(Tag::LENS_SERIAL_NUMBER,"IFD0/34665:0"),
        "Exif.Photo.ISOSpeedRatings"=>(Tag::PHOTOGRAPHIC_SENSITIVITY,"IFD0/34665:0"),
        _=>return Err(format!("Unsupported EXIF mirror {key}")),
    };
    Ok((tag,tag.id(),ifd.into()))
}
fn set_standard(exif:&mut Exif,p:&Plan)->Result<(),String>{
    for (key,v) in &p.exif{
        // Avoid Exif 3.0 automatic conversion of unrelated non-ASCII metadata.
        // Unicode remains available in the authoritative FilmMeta XMP.
        if !v.is_ascii(){return Err(format!("Standard EXIF mirror requires ASCII: {key} (disable the optional mirror for Unicode)"));}
        let result=match key.as_str(){
            "Exif.Image.Make"=>exif.set(tag::MAKE,v.as_str()),
            "Exif.Image.Model"=>exif.set(tag::MODEL,v.as_str()),
            "Exif.Photo.LensMake"=>exif.set(tag::LENS_MAKE,v.as_str()),
            "Exif.Photo.LensModel"=>exif.set(tag::LENS_MODEL,v.as_str()),
            "Exif.Photo.LensSerialNumber"=>exif.set(tag::LENS_SERIAL_NUMBER,v.as_str()),
            "Exif.Photo.ISOSpeedRatings"=>exif.set(tag::PHOTOGRAPHIC_SENSITIVITY,vec![v.parse::<u16>().map_err(|e|e.to_string())?]),
            _=>return Err(format!("Unsupported EXIF mirror {key}")),
        };result.map_err(|e|e.to_string())?;
    }
    Ok(())
}
fn write_exif(src:&Path,dst:&mut NamedTempFile,exif:&Exif)->Result<(),String>{
    let mut out=BufWriter::new(dst.as_file_mut());
    ExifWriter::new().write_stream(exif,File::open(src).map_err(|e|e.to_string())?,&mut out).map_err(|e|e.to_string())?;
    out.flush().map_err(|e|e.to_string())
}
fn exif_entries(exif:&Exif)->BTreeMap<(IfdKind,Tag),exifkit::value::Value>{
    exif.entries().filter(|(_,e)|!matches!(e.tag().id(),273|324|513|330|34665|34853|40965|700))
        .map(|(ifd,e)|((ifd,e.tag()),e.value().clone())).collect()
}
fn check_exif(expected:&Exif,actual:&Exif)->Result<(),String>{
    if expected.thumbnail()!=actual.thumbnail(){return Err("EXIF thumbnail verification failed".into());}
    let a=exif_entries(expected);let b=exif_entries(actual);
    for (k,v) in a {if b.get(&k)!=Some(&v){return Err(format!("EXIF verification failed: {} in {}",k.1,k.0));}}
    Ok(())
}
fn apply_attrs(file:&File,meta:&Metadata)->Result<(),String>{
    file.set_permissions(meta.permissions()).map_err(|e|e.to_string())?;
    let mut times=FileTimes::new();if let Ok(t)=meta.modified(){times=times.set_modified(t);}if let Ok(t)=meta.accessed(){times=times.set_accessed(t);}
    file.set_times(times).map_err(|e|e.to_string())?;
    file.sync_all().map_err(|e|e.to_string())
}
fn backup(path:&Path,meta:&Metadata,hash:&[u8;32])->Result<PathBuf,String>{
    let name=path.file_name().ok_or("Missing file name")?;
    for i in 0..10000 {
        let mut basename=name.to_os_string();
        basename.push(if i==0{".filmmeta.bak".into()}else{format!(".filmmeta.{i}.bak")});
        let target=path.with_file_name(basename);
        let mut stream=match fs::OpenOptions::new().write(true).create_new(true).open(&target){
            Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string()),
        };
        let result=(||{
            std::io::copy(&mut File::open(path).map_err(|e|e.to_string())?,&mut stream).map_err(|e|e.to_string())?;
            apply_attrs(&stream,meta)?;
            if &verify::digest(&target)?!=hash{return Err("Backup verification failed: source changed or bad copy".into());}Ok(())
        })();
        drop(stream);
        if let Err(e)=result{let _=fs::remove_file(&target);return Err(e);}
        return Ok(target);
    }
    Err("Too many backup files".into())
}
/// Apply explicit field edits and custom-field deletions, keeping a verified, uniquely named original backup.
/// Both the unchanged source and the temporary result are checked before replacement.
pub fn write_photo(path:&Path,patch:&WritePatch,opt:WriteOptions)->Result<WriteReport,String>{
    write_with_backup(path,patch,opt,true)
}
pub fn write_with_backup(path:&Path,patch:&WritePatch,opt:WriteOptions,keep:bool)->Result<WriteReport,String>{
    let baseline=safe_meta(path)?;let hash=verify::digest(path)?;
    let snap=read_photo(path)?;let p=plan(patch,opt,&snap)?;
    let jpeg_format=snap.format=="JPEG";
    let mut dst=tmp(path)?;
    let packet;
    let image_blocks_verified;
    if jpeg_format{
        let (packets,extended)=jpeg::packets(&mut BufReader::new(File::open(path).map_err(|e|e.to_string())?))?;
        if extended || packets.len()>1{return Err("Multiple or extended JPEG XMP packets are not supported for writing".into());}
        packet=xmp::patch(packets.first().map(Vec::as_slice),&p.xmp)?;
        let mut stage=None;
        if !p.exif.is_empty(){
            let mut exif=read_exif(path,true)?;set_standard(&mut exif,&p)?;
            let mut t=tmp(path)?;write_exif(path,&mut t,&exif)?;
            check_exif(&exif,&read_exif(t.path(),true)?)?;
            stage=Some((t,exif));
        }
        let input=stage.as_ref().map(|(t,_)|t.path()).unwrap_or(path);
        { let mut output=BufWriter::new(dst.as_file_mut()); jpeg::replace(BufReader::new(File::open(input).map_err(|e|e.to_string())?),&mut output,&packet)?; output.flush().map_err(|e|e.to_string())?; }
        if let Some((_,expected))=stage {check_exif(&expected,&read_exif(dst.path(),true)?)?;}
        let original=jpeg::protected_hash(BufReader::new(File::open(path).map_err(|e|e.to_string())?),!p.exif.is_empty())?;
        let result=jpeg::protected_hash(BufReader::new(File::open(dst.path()).map_err(|e|e.to_string())?),!p.exif.is_empty())?;
        if original!=result{return Err("JPEG non-edited segments or image scan changed".into());}
        let (actual,ext)=jpeg::packets(&mut BufReader::new(File::open(dst.path()).map_err(|e|e.to_string())?))?;
        if ext || actual.as_slice()!=[packet.clone()]{return Err("JPEG XMP verification failed".into());}
        image_blocks_verified=1;
    }else{
        let original=verify::tiff(path)?;image_blocks_verified=original.image_count();
        let mut exif=read_exif(path,false)?;
        let old=exif.get(tag::XML_PACKET).map_err(|e|e.to_string())?;
        packet=xmp::patch(old.as_deref(),&p.xmp)?;
        set_standard(&mut exif,&p)?;
        exif.set(tag::XML_PACKET,packet.clone()).map_err(|e|e.to_string())?;
        write_exif(path,&mut dst,&exif)?;
        let actual=read_exif(dst.path(),false)?;
        if actual.get(tag::XML_PACKET).map_err(|e|e.to_string())?.as_deref()!=Some(packet.as_slice()){return Err("TIFF XMP verification failed".into());}
        let mut allowed=BTreeSet::new();
        for k in p.exif.keys(){let (_,id,ifd)=standard_tag(k)?;allowed.insert((ifd,id));}
        original.compare(&verify::tiff(dst.path())?,&allowed)?;
        check_exif(&exif,&actual)?;
    }
    // Verify independent reader observes every planned property, not just raw bytes.
    let mut current=read_photo(dst.path())?;
    for (key,val) in &p.xmp{
        if current.xmp.get(key)!=val.as_ref(){return Err(format!("Independent reader XMP mismatch: {key}"));}
    }
    for (key,val) in &p.exif{
        // ISO textual representation is numerically canonical in native EXIF.
        let actual=current.exif.get(key).ok_or_else(||format!("Missing EXIF mirror: {key}"))?;
        if if key=="Exif.Photo.ISOSpeedRatings"{actual.parse::<u16>().ok()!=val.parse::<u16>().ok()}else{actual!=val}{return Err(format!("Independent reader EXIF mismatch: {key}"));}
    }
    dst.as_file().sync_all().map_err(|e|e.to_string())?;
    apply_attrs(dst.as_file(),&baseline)?;
    unchanged(path,&baseline,&hash)?;
    let backup=if keep{Some(backup(path,&baseline,&hash)?)}else{None};
    let retained=backup.as_ref().map(|p|format!("; backup retained at {}",p.display())).unwrap_or_default();
    unchanged(path,&baseline,&hash).map_err(|e|format!("{e}{retained}"))?;
    dst.persist(path).map_err(|e|format!("Atomic replacement failed: {}{retained}",e.error))?;
    current.path=path.to_string_lossy().into_owned();
    Ok(WriteReport{path:path.into(),backup,format:snap.format,image_blocks_verified,standard_exif_written:!p.exif.is_empty(),snapshot:current})
}
