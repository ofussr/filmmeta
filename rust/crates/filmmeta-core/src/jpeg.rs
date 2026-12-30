use std::io::BufRead;

const XMP_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const EXTENDED_HEADER: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";

/// Walk header segments, stopping before compressed pixels. Never scan arbitrary
/// image bytes for XML: thumbnails and image data can contain misleading strings.
pub fn packets<R: BufRead>(reader: &mut R) -> Result<(Vec<Vec<u8>>, bool), String> {
    let mut start = [0; 2];
    reader.read_exact(&mut start).map_err(|e| e.to_string())?;
    if start != [0xff, 0xd8] {
        return Err("Invalid JPEG header".to_owned());
    }
    let mut packets = Vec::new();
    let mut extended = false;
    loop {
        let mut byte = [0; 1];
        reader.read_exact(&mut byte).map_err(|_| "Truncated JPEG header".to_owned())?;
        if byte[0] != 0xff {
            return Err("Invalid JPEG marker".to_owned());
        }
        while byte[0] == 0xff {
            reader.read_exact(&mut byte).map_err(|_| "Truncated JPEG marker".to_owned())?;
        }
        let marker = byte[0];
        if marker == 0xda || marker == 0xd9 {
            return Ok((packets, extended));
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        let mut length = [0; 2];
        reader.read_exact(&mut length).map_err(|_| "Truncated JPEG segment".to_owned())?;
        let length = usize::from(u16::from_be_bytes(length));
        if length < 2 {
            return Err("Invalid JPEG segment length".to_owned());
        }
        let mut data = vec![0; length - 2];
        reader.read_exact(&mut data).map_err(|_| "Truncated JPEG segment data".to_owned())?;
        if marker == 0xe1 {
            if let Some(xml) = data.strip_prefix(XMP_HEADER) {
                packets.push(xml.to_vec());
            } else if data.starts_with(EXTENDED_HEADER) {
                extended = true;
            }
        }
    }
}

// Header walker for writing; retains marker fill bytes and the complete scan/tail.
use std::io::{Read,Write};
use sha2::{Digest,Sha256};
fn header<R:Read>(reader:&mut R)->Result<(Vec<u8>,u8,Vec<u8>),String>{
    let mut prefix=vec![0xff];let mut one=[0u8;1];
    reader.read_exact(&mut one).map_err(|e|e.to_string())?;
    if one[0]!=0xff{return Err("Invalid JPEG marker".into());}
    loop {reader.read_exact(&mut one).map_err(|e|e.to_string())?;prefix.push(one[0]);if one[0]!=0xff{break;}if prefix.len()>65536{return Err("Too many JPEG fill bytes".into());}}
    let marker=one[0];
    if matches!(marker,0xda|0xd9|0x01|0xd0..=0xd7){return Ok((prefix,marker,Vec::new()));}
    if marker==0 || marker==0xd8{return Err("Invalid JPEG marker".into());}
    let mut n=[0;2];reader.read_exact(&mut n).map_err(|e|e.to_string())?;
    let len=u16::from_be_bytes(n) as usize;if len<2{return Err("Invalid JPEG segment length".into());}
    let mut data=vec![0;len-2];reader.read_exact(&mut data).map_err(|e|e.to_string())?;
    prefix.extend_from_slice(&n);
    Ok((prefix,marker,data))
}
pub(crate) fn replace<R:Read,W:Write>(mut input:R,mut output:W,packet:&[u8])->Result<(),String>{
    let mut soi=[0;2];input.read_exact(&mut soi).map_err(|e|e.to_string())?;
    if soi!=[0xff,0xd8]{return Err("Not a JPEG".into());}
    let len=u16::try_from(packet.len()+XMP_HEADER.len()+2).map_err(|_|"XMP too large for JPEG APP1; extended XMP writing is not supported")?;
    output.write_all(&soi).map_err(|e|e.to_string())?;
    let mut inserted=false;
    loop {
        let (prefix,marker,data)=header(&mut input)?;
        if !inserted && marker!=0xe0 {
            for bytes in [&[0xff,0xe1][..],&len.to_be_bytes(),XMP_HEADER,packet]{output.write_all(bytes).map_err(|e|e.to_string())?;}
            inserted=true;
        }
        if marker==0xe1 && data.starts_with(EXTENDED_HEADER){return Err("Extended JPEG XMP cannot be safely edited".into());}
        if marker!=0xe1 || !data.starts_with(XMP_HEADER){
            output.write_all(&prefix).and_then(|_|output.write_all(&data)).map_err(|e|e.to_string())?;
        }
        if matches!(marker,0xda|0xd9){std::io::copy(&mut input,&mut output).map_err(|e|e.to_string())?;return Ok(());}
    }
}
pub(crate) fn protected_hash<R:Read>(mut input:R,allow_exif:bool)->Result<[u8;32],String>{
    let mut soi=[0;2];input.read_exact(&mut soi).map_err(|e|e.to_string())?;
    if soi!=[0xff,0xd8]{return Err("Not a JPEG".into());}
    let mut h=Sha256::new();h.update(soi);
    loop {
        let (prefix,marker,data)=header(&mut input)?;
        if marker!=0xe1 || !(data.starts_with(XMP_HEADER) || (allow_exif && data.starts_with(b"Exif\0\0"))){
            h.update(prefix);h.update(data);
        }
        if matches!(marker,0xda|0xd9){
            let mut buffer=[0;65536];loop{let n=input.read(&mut buffer).map_err(|e|e.to_string())?;if n==0{break;}h.update(&buffer[..n]);}
            return Ok(h.finalize().into());
        }
    }
}
