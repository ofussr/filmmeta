//! Read-only, bounded preview pipeline. All CMS operations precede 8-bit quantization.
use image::{ImageDecoder, DynamicImage, metadata::Orientation};
use moxcms::{ColorProfile, Layout, TransformOptions};
use std::{fs::File, io::{BufReader,Read,Seek,SeekFrom,Cursor}, path::Path, sync::atomic::{AtomicBool, Ordering}};
use std::time::Instant;
use tiff::{ColorType, decoder::{Decoder, DecodingResult}, tags::Tag};

#[derive(Debug)]
pub struct Preview {
    pub rgba: Vec<u8>, pub width: u32, pub height: u32,
    pub description: String,
}
const MAX_PIXELS: u64 = 60_000_000;
const MAX_EDGE: u32 = 2048;
fn checked(w:u32,h:u32)->Result<(),String>{
    if w==0 || h==0 || u64::from(w)*u64::from(h)>MAX_PIXELS {
        return Err("Preview dimensions exceed the 60 MP limit".into());
    } Ok(())
}
fn check_cancel(cancel:&AtomicBool)->Result<(),String>{
    if cancel.load(Ordering::Relaxed){Err("Cancelled".into())}else{Ok(())}
}

fn render_rgb(mut rgb:Vec<u16>,w:u32,h:u32,bits:u8,icc:Option<Vec<u8>>,raw:bool,
    orientation:Orientation,source:&str,declared_srgb:bool,cancel:&AtomicBool)->Result<Preview,String>{
    checked(w,h)?;
    if rgb.len()!=w as usize*h as usize*3{return Err("Unexpected RGB sample count".into());}
    check_cancel(cancel)?;
    let stage=Instant::now();
    let profile_text=if raw{"RGB diagnostic (no ICC conversion)".into()}else if let Some(icc)=icc {
        let profile=ColorProfile::new_from_slice(&icc).map_err(|e|format!("Invalid ICC profile: {e}"))?;
        let dst=ColorProfile::new_srgb();
        let transform=profile.create_transform_16bit(Layout::Rgb,&dst,Layout::Rgb,TransformOptions::default())
            .map_err(|e|format!("Unsupported ICC conversion: {e}"))?;
        // Work in bounded chunks, retaining 16-bit values throughout the transform.
        let mut out=vec![0u16; w as usize*3];
        for line in rgb.chunks_exact_mut(w as usize*3){
            check_cancel(cancel)?;
            transform.transform(line,&mut out).map_err(|e|e.to_string())?;
            line.copy_from_slice(&out);
        }
        let name=match &profile.description {
            Some(moxcms::ProfileText::PlainString(s))=>s.clone(),
            Some(moxcms::ProfileText::Description(s))=>s.ascii_string.clone(),
            Some(moxcms::ProfileText::Localizable(s))=>s.first().map(|x|x.value.clone()).unwrap_or_default(),
            None=>String::new(),
        };
        format!("{}ICC v{} → sRGB",if name.is_empty(){String::new()}else{format!("{} · ",name.chars().take(80).collect::<String>())},icc.get(8).copied().unwrap_or_default())
    } else if declared_srgb {"sRGB (declared)".into()} else {"No ICC; sRGB assumed".into()};
    eprintln!("[preview] icc_ms={}",stage.elapsed().as_millis());
    check_cancel(cancel)?;
    let stage=Instant::now();
    // Resize in 16-bit precision before quantization. No adjustments to source.
    let img=image::ImageBuffer::<image::Rgb<u16>,_>::from_raw(w,h,rgb).ok_or("Invalid RGB layout")?;
    let mut img=DynamicImage::ImageRgb16(img);
    img.apply_orientation(orientation);
    if img.width().max(img.height())>MAX_EDGE {img=img.resize(MAX_EDGE,MAX_EDGE,image::imageops::FilterType::Triangle);}
    eprintln!("[preview] orientation_resize_ms={}",stage.elapsed().as_millis());
    check_cancel(cancel)?;
    let stage=Instant::now();
    let rgba=img.to_rgba8();
    eprintln!("[preview] rgba_ms={}",stage.elapsed().as_millis());
    Ok(Preview{width:rgba.width(),height:rgba.height(),rgba:rgba.into_raw(),
        description:format!("{source} · {w} × {h} · {bits} bit/channel\n{profile_text}")})
}
fn jpeg(path:&Path,raw:bool,cancel:&AtomicBool)->Result<Preview,String>{
    jpeg_reader(BufReader::new(File::open(path).map_err(|e|e.to_string())?),raw,cancel,"JPEG",false)
}
fn jpeg_reader<R: std::io::BufRead+Seek>(reader:R,raw:bool,cancel:&AtomicBool,source:&str,srgb:bool)->Result<Preview,String>{
    check_cancel(cancel)?;
    let stage=Instant::now();
    let mut d=image::codecs::jpeg::JpegDecoder::new(reader).map_err(|e|e.to_string())?;
    let (w,h)=d.dimensions();checked(w,h)?;
    let icc=d.icc_profile().map_err(|e|e.to_string())?;
    let orientation=d.orientation().map_err(|e|e.to_string())?;
    eprintln!("[preview] jpeg_header_ms={}",stage.elapsed().as_millis());
    let stage=Instant::now();
    let img=DynamicImage::from_decoder(d).map_err(|e|e.to_string())?.to_rgb16();
    eprintln!("[preview] jpeg_decode_rgb16_ms={}",stage.elapsed().as_millis());
    render_rgb(img.into_raw(),w,h,8,icc,raw,orientation,source,srgb,cancel)
}
fn tiff_preview(path:&Path,raw:bool,cancel:&AtomicBool)->Result<Preview,String>{
    let stage=Instant::now();
    let open=||Decoder::new(BufReader::new(File::open(path).map_err(|e|e.to_string())?)).map_err(|e|e.to_string());
    let mut d=open()?;
    let dng=d.get_tag(Tag::Unknown(50706)).is_ok() || path.extension().is_some_and(|e|e.eq_ignore_ascii_case("dng"));
    // Consider only rendered RGB/gray directories. Never interpret CFA, LinearRaw or IR as RGB.
    // DNG can store a complete rendered JPEG in a SubIFD. Accept only declared sRGB,
    // reduced-image IFDs with a single bounded JPEG strip and no separate ICC to inherit.
    let mut jpeg_candidates=Vec::new();
    if dng {
        let ptrs=d.get_tag_u64_vec(Tag::SubIfd).unwrap_or_default();
        for ptr in ptrs.into_iter().take(32) {
            if let Ok(dir)=d.read_directory(tiff::tags::IfdPointer(ptr)){
                let mut tags=d.read_directory_tags(&dir);
                if tags.get_tag_u32(Tag::NewSubfileType).unwrap_or(0)&1==0 ||
                    tags.get_tag_u32(Tag::Unknown(50970)).ok()!=Some(2) ||
                    tags.get_tag_u32(Tag::Compression).ok()!=Some(7) ||
                    tags.get_tag(Tag::IccProfile).is_ok() {continue;}
                let w=tags.get_tag_u32(Tag::ImageWidth).unwrap_or(0);
                let h=tags.get_tag_u32(Tag::ImageLength).unwrap_or(0);
                if checked(w,h).is_err(){continue;}
                if let (Ok(o),Ok(n))=(tags.get_tag_u64_vec(Tag::StripOffsets),tags.get_tag_u64_vec(Tag::StripByteCounts)){
                    if o.len()==1 && n.len()==1 && n[0]<=16*1024*1024 && n[0]>4{
                        jpeg_candidates.push((u64::from(w)*u64::from(h),o[0],n[0]));
                    }
                }
            }
        }
    }
    let mut best=None;
    for idx in 0..32 {
        check_cancel(cancel)?;
        let (w,h)=d.dimensions().map_err(|e|e.to_string())?;
        let kind=d.colortype().ok();
        let phot=d.get_tag_u32(Tag::PhotometricInterpretation).unwrap_or(0);
        let subclass=d.get_tag_u32(Tag::NewSubfileType).unwrap_or(0);
        let valid=matches!(kind,Some(ColorType::RGB(8|16))) && phot==2 && subclass&4==0;
        if valid && checked(w,h).is_ok() {
            let prof=d.get_tag(Tag::IccProfile).is_ok();
            let srgb=d.get_tag_u32(Tag::Unknown(50970)).ok()==Some(2);
            let score=(if dng {u64::from(prof||srgb)}else{u64::from(subclass&1==0)},u64::from(w)*u64::from(h));
            if best.as_ref().is_none_or(|(s,_)|score>*s){best=Some((score,idx));}
        }
        if !d.more_images(){break;}
        if d.next_image().is_err(){break;}
    }
    jpeg_candidates.sort_unstable_by(|a,b|b.0.cmp(&a.0));
    for (area,offset,len) in jpeg_candidates {
        if best.as_ref().is_some_and(|(score,_)|score.0==1 && score.1>=area){continue;}
        check_cancel(cancel)?;
        let mut f=File::open(path).map_err(|e|e.to_string())?;
        if offset.checked_add(len).is_none_or(|end|end>f.metadata().map(|m|m.len()).unwrap_or(0)){continue;}
        if f.seek(SeekFrom::Start(offset)).is_err(){continue;}
        let mut bytes=vec![0;len as usize];
        if f.read_exact(&mut bytes).is_err() || !bytes.starts_with(&[255,216]){continue;}
        if let Ok(p)=jpeg_reader(Cursor::new(bytes),raw,cancel,"DNG embedded JPEG",true){return Ok(p);}
    }
    let (_,idx)=best.ok_or("No supported rendered RGB TIFF/DNG image (RAW/IR decoding is not enabled)")?;
    let mut d=open()?;
    d.seek_to_image(idx).map_err(|e|e.to_string())?;
    let (w,h)=d.dimensions().map_err(|e|e.to_string())?;
    let icc=if d.get_tag(Tag::IccProfile).is_ok(){Some(d.get_tag_u8_vec(Tag::IccProfile).map_err(|e|e.to_string())?)}else{None};
    let orient=Orientation::from_exif(d.get_tag_u32(Tag::Orientation).unwrap_or(1) as u8).unwrap_or(Orientation::NoTransforms);
    let srgb=d.get_tag_u32(Tag::Unknown(50970)).ok()==Some(2);
    eprintln!("[preview] tiff_header_ms={}",stage.elapsed().as_millis());
    let stage=Instant::now();
    let (rgb,bits)=match d.read_image().map_err(|e|e.to_string())?{
        DecodingResult::U8(v)=>(v.into_iter().map(|x|u16::from(x)*257).collect(),8),
        DecodingResult::U16(v)=>(v,16),
        _=>return Err("Unsupported TIFF sample representation".into())
    };
    eprintln!("[preview] tiff_decode_rgb16_ms={}",stage.elapsed().as_millis());
    render_rgb(rgb,w,h,bits,icc,raw,orient,if dng{"DNG embedded preview"}else{"TIFF"},srgb,cancel)
}
pub fn load(path:&Path,raw:bool,cancel:&AtomicBool)->Result<Preview,String>{
    let start=Instant::now();
    let result=load_inner(path,raw,cancel);
    eprintln!("[preview] total_ms={} success={}",start.elapsed().as_millis(),result.is_ok());
    result
}
fn load_inner(path:&Path,raw:bool,cancel:&AtomicBool)->Result<Preview,String>{
    check_cancel(cancel)?;
    let mut f=File::open(path).map_err(|e|e.to_string())?;
    let mut magic=[0;4];f.read_exact(&mut magic).map_err(|e|e.to_string())?;drop(f);
    if magic.starts_with(&[0xff,0xd8]){jpeg(path,raw,cancel)}
    else if &magic==b"II*\0" || &magic==b"MM\0*"{tiff_preview(path,raw,cancel)}
    else{Err("Unsupported preview format".into())}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn sixteen_bit_profiles_and_raw(){
        let stop=AtomicBool::new(false);
        let values=vec![12000,38000,22000,50000,15000,30000];
        let raw=render_rgb(values.clone(),2,1,16,None,true,Orientation::NoTransforms,"test",false,&stop).unwrap();
        for profile in [ColorProfile::new_adobe_rgb(),ColorProfile::new_display_p3(),ColorProfile::new_pro_photo_rgb()]{
            let icc=profile.encode().unwrap();
            assert_eq!(icc[8],4);
            if let Ok(dir)=std::env::var("FILMMETA_ICC_TEST_EXPORT"){
                // Optional independent reference run, never save input photographs.
                let name=format!("{:x}",icc.iter().fold(0u64,|a,b|a.wrapping_mul(31).wrapping_add(u64::from(*b))));
                std::fs::write(Path::new(&dir).join(format!("{name}.icc")),&icc).unwrap();
                let actual=render_rgb(values.clone(),2,1,16,Some(icc.clone()),false,Orientation::NoTransforms,"test",false,&stop).unwrap();
                std::fs::write(Path::new(&dir).join(format!("{name}.rgba")),actual.rgba).unwrap();
            }
            let out=render_rgb(values.clone(),2,1,16,Some(icc),false,Orientation::NoTransforms,"test",false,&stop).unwrap();
            assert_ne!(out.rgba,raw.rgba);
            assert_eq!(out.rgba.len(),8);
        }
        let srgb=render_rgb(values,2,1,16,Some(ColorProfile::new_srgb().encode().unwrap()),false,Orientation::Rotate90,"test",true,&stop).unwrap();
        assert_eq!((srgb.width,srgb.height),(1,2));
        for (a,b) in srgb.rgba.iter().zip(raw.rgba.iter()){assert!(a.abs_diff(*b)<=2);}
    }
    #[test]
    fn tiff_16_profile_and_no_file_changes(){
        let path=std::env::temp_dir().join(format!("filmmeta-preview-{}-16.tif",std::process::id()));
        {
            let mut enc=tiff::encoder::TiffEncoder::new(File::create(&path).unwrap()).unwrap();
            let mut im=enc.new_image::<tiff::encoder::colortype::RGB16>(2,1).unwrap();
            im.encoder().write_tag(Tag::IccProfile,ColorProfile::new_adobe_rgb().encode().unwrap().as_slice()).unwrap();
            im.write_data(&[12000,38000,22000,50000,15000,30000]).unwrap();
        }
        let original=std::fs::read(&path).unwrap();
        let stop=AtomicBool::new(false);
        let managed=load(&path,false,&stop).unwrap();
        let raw=load(&path,true,&stop).unwrap();
        assert_ne!(managed.rgba,raw.rgba);
        assert!(managed.description.contains("16 bit/channel"));
        assert_eq!(std::fs::read(&path).unwrap(),original);
        stop.store(true,Ordering::Relaxed);
        assert!(load(&path,false,&stop).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn bad_profile_is_error(){
        let stop=AtomicBool::new(false);
        assert!(render_rgb(vec![0,0,0],1,1,16,Some(vec![0;64]),false,Orientation::NoTransforms,"test",false,&stop).is_err());
    }
}
