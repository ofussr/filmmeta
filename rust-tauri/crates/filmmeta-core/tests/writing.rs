use base64::{engine::general_purpose::STANDARD,Engine};
use filmmeta_core::{read_photo,write_photo,WriteOptions,WritePatch,PREFIX,ANALOG_PREFIX};
use serde::Deserialize;
use std::{fs,path::{Path,PathBuf}};
#[derive(Deserialize)]
struct Fixture{name:String,extension:String,data:String}
fn fixtures()->Vec<Fixture>{serde_json::from_str(include_str!("fixtures/python-oracle.json")).unwrap()}
fn fixture(dir:&Path,name:&str)->(PathBuf,Vec<u8>){
    let f=fixtures().into_iter().find(|f|f.name==name).unwrap();
    let p=dir.join(format!("{}{}",f.name,f.extension));let b=STANDARD.decode(f.data).unwrap();fs::write(&p,&b).unwrap();(p,b)
}
fn patch(fields:&[(&str,&str)])->WritePatch{fields.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect()}
fn opts()->WriteOptions{WriteOptions{standard_exif:true,analog_exif:true}}
#[test]
fn write_all_python_fixtures_and_verify_backup(){
    let dir=tempfile::tempdir().unwrap();
    let path=dir.path().join("Плёнка");fs::create_dir(&path).unwrap();
    for f in fixtures(){
        let (p,original)=fixture(&path,&f.name);
        let original_snapshot=read_photo(&p).unwrap();
        let r=write_photo(&p,&patch(&[("film.name","Кодак & \"Gold\" <200>"),("film.iso","200")]),WriteOptions::default())
            .unwrap_or_else(|e|panic!("{}: {e}",f.name));
        assert_eq!(r.snapshot.values["film.name"],"Кодак & \"Gold\" <200>");
        assert_eq!(r.snapshot.values["film.iso"],"200");
        assert_eq!(r.snapshot.is_dng,original_snapshot.is_dng);
        assert_eq!(fs::read(r.backup.as_ref().unwrap()).unwrap(),original);
        assert!(!r.standard_exif_written);
        assert!(r.image_blocks_verified>0);
        assert_eq!(r.snapshot.exif,original_snapshot.exif);
    }
}
#[test]
fn mirrors_are_optional_and_dng_exif_never_replaced(){
    let d=tempfile::tempdir().unwrap();
    for name in ["empty-jpeg","standard-jpeg","standard-tiff","dng-camera","dng-detected-by-tag"]{
        let (p,b)=fixture(d.path(),name);
        let old=read_photo(&p).unwrap();
        let r=write_photo(&p,&patch(&[("film.name","Gold 200"),("film.manufacturer","Kodak"),("film.iso","200"),("camera.model","Nikon F80S"),("lens.model","Nikkor"),("method","scan")]),opts()).unwrap_or_else(|e|panic!("{name}: {e}"));
        assert_eq!(r.snapshot.xmp[&format!("{ANALOG_PREFIX}Film")],"Kodak Gold 200");
        assert_eq!(r.snapshot.values["film.name"],"Gold 200");
        assert_eq!(fs::read(r.backup.unwrap()).unwrap(),b);
        if old.is_dng{assert_eq!(r.snapshot.exif,old.exif);assert!(!r.standard_exif_written);}
        else{assert_eq!(r.snapshot.exif["Exif.Image.Model"],"Nikon F80S");assert_eq!(r.snapshot.exif["Exif.Photo.ISOSpeedRatings"],"200");assert!(r.standard_exif_written);}
    }
}
#[test]
fn switches_digitization_mode_and_keeps_distinct_backups(){
    let d=tempfile::tempdir().unwrap();let (p,original)=fixture(d.path(),"own-jpeg");
    let r=write_photo(&p,&patch(&[("method","scan"),("scanner.manufacturer","Plustek"),("scanner.model","OpticFilm 8300i")]),opts()).unwrap();
    assert_eq!(r.snapshot.values["method"],"scan");assert_eq!(r.snapshot.values["scanner.model"],"OpticFilm 8300i");
    let after=fs::read(&p).unwrap();
    let r2=write_photo(&p,&patch(&[("method","camera"),("copy_camera.model","Nikon Z8")]),opts()).unwrap();
    assert_eq!(r2.snapshot.values["method"],"camera");assert_eq!(r2.snapshot.values["copy_camera.model"],"Nikon Z8");
    assert!(!r2.snapshot.xmp.contains_key(&format!("{PREFIX}ScannerModel")));
    assert!(!r2.snapshot.xmp.contains_key(&format!("{ANALOG_PREFIX}Scanner")));
    assert_ne!(r.backup,r2.backup);assert_eq!(fs::read(r.backup.unwrap()).unwrap(),original);assert_eq!(fs::read(r2.backup.unwrap()).unwrap(),after);
}
#[test]
fn invalid_patches_do_not_touch_original_or_create_backups(){
    let d=tempfile::tempdir().unwrap();let (p,b)=fixture(d.path(),"empty-jpeg");
    for fields in [vec![("film.iso","NaN")],vec![("method","unknown")],vec![("unknown","x")],vec![("film.name","")],vec![("film.name","\u{0}")],vec![("film.iso","65536")]]{
        assert!(write_photo(&p,&patch(&fields),opts()).is_err());assert_eq!(fs::read(&p).unwrap(),b);
    }
    assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
}
#[test]
fn oversized_and_extended_jpeg_are_refused(){
    let d=tempfile::tempdir().unwrap();let (p,mut b)=fixture(d.path(),"empty-jpeg");
    let too_big="x".repeat(70_000);
    assert!(write_photo(&p,&patch(&[("film.name",&too_big)]),WriteOptions::default()).is_err());
    assert_eq!(fs::read(&p).unwrap(),b);
    let data=b"http://ns.adobe.com/xmp/extension/\0bogus";
    let mut segment=vec![0xff,0xe1];segment.extend(((data.len()+2)as u16).to_be_bytes());segment.extend(data);
    b.splice(2..2,segment);fs::write(&p,&b).unwrap();
    assert!(write_photo(&p,&patch(&[("film.name","x")]),WriteOptions::default()).is_err());assert_eq!(fs::read(&p).unwrap(),b);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
}
#[cfg(unix)]
#[test]
fn refuses_symbolic_and_hard_links(){
    let d=tempfile::tempdir().unwrap();let (p,b)=fixture(d.path(),"empty-jpeg");
    let link=d.path().join("link.jpg");std::os::unix::fs::symlink(&p,&link).unwrap();
    let q=patch(&[("film.name","x")]);assert!(write_photo(&link,&q,WriteOptions::default()).is_err());assert_eq!(fs::read(&p).unwrap(),b);
    fs::remove_file(&link).unwrap();fs::hard_link(&p,&link).unwrap();assert!(write_photo(&p,&q,WriteOptions::default()).is_err());assert_eq!(fs::read(&p).unwrap(),b);
}

#[test]
fn explicit_clearing_preserves_standard_metadata(){
    let d=tempfile::tempdir().unwrap();
    for name in ["empty-jpeg","standard-tiff","dng-camera"]{
        let (p,_)=fixture(d.path(),name);
        let added=write_photo(&p,&patch(&[("film.name","Gold 200"),("film.manufacturer","Kodak"),("film.iso","200")]),opts()).unwrap();
        let before=fs::read(&p).unwrap();
        let r=write_photo(&p,&patch(&[("film.name",""),("film.iso","")]),WriteOptions::default()).unwrap();
        assert!(!r.snapshot.xmp.contains_key(&format!("{PREFIX}FilmName")));
        assert!(!r.snapshot.xmp.contains_key(&format!("{ANALOG_PREFIX}Film")));
        assert!(!r.snapshot.xmp.contains_key(&format!("{PREFIX}FilmISO")));
        assert_eq!(r.snapshot.values["film.manufacturer"],"Kodak");
        assert_eq!(r.snapshot.values["film.name"],"");
        assert_eq!(r.snapshot.exif,added.snapshot.exif);
        assert_eq!(fs::read(r.backup.unwrap()).unwrap(),before);
        assert!(!r.standard_exif_written);
        if !r.snapshot.is_dng{assert_eq!(r.snapshot.values["film.iso"],"200");}
    }
}

#[test]
fn no_backup_preserves_previous_copies(){
 let dir=tempfile::tempdir().unwrap();
 for f in fixtures(){
 let (p,original)=fixture(dir.path(),&f.name);
 let old=write_photo(&p,&patch(&[("film.name","old")]),WriteOptions::default()).unwrap().backup.unwrap();
 let n=fs::read_dir(dir.path()).unwrap().count();
 let report=filmmeta_core::write_with_backup(&p,&patch(&[("film.name","new")]),WriteOptions::default(),false).unwrap();
 assert!(report.backup.is_none());assert_eq!(read_photo(&p).unwrap().values["film.name"],"new");
 assert_eq!(fs::read(old).unwrap(),original);assert_eq!(n,fs::read_dir(dir.path()).unwrap().count());
 }
}
