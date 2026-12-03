use std::io::{BufRead, Read};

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
