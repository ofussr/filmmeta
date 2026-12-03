use crate::{jpeg, resolve, xmp, MetadataSnapshot, RawMetadata};
use exif::{Context, In, Tag, Value};
use std::{collections::BTreeMap, fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path};

const READ_LIMIT: u64 = 2_000_000_000;
pub type ReadError = String;

pub fn is_supported(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str())
        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "tif" | "tiff" | "dng"))
}

pub fn read_photo(path: &Path) -> Result<MetadataSnapshot, ReadError> {
    if !is_supported(path) {
        return Err("Supported extensions: JPG, JPEG, TIF, TIFF, DNG".to_owned());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() >= READ_LIMIT {
        return Err("Files of 2 GB or larger are outside the current read limit".to_owned());
    }
    let mut reader = BufReader::new(file);
    let mut header = [0; 4];
    reader.read_exact(&mut header).map_err(|_| "Incomplete image header".to_owned())?;
    if header == *b"II+\0" || header == *b"MM\0+" {
        return Err("BigTIFF is outside the current compatibility scope".to_owned());
    }
    let jpeg_format = header[..3] == [0xff, 0xd8, 0xff];
    let tiff_format = header == *b"II*\0" || header == *b"MM\0*";
    if !jpeg_format && !tiff_format {
        return Err("The file is not a JPEG, classic TIFF, or DNG image".to_owned());
    }
    reader.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut warnings = Vec::new();
    let mut parser = exif::Reader::new();
    parser.continue_on_error(true);
    let exif = match parser.read_from_container(&mut reader) {
        Ok(exif) => Some(exif),
        Err(exif::Error::PartialResult(partial)) => {
            let (exif, errors) = partial.into_inner();
            warnings.extend(errors.into_iter().map(|e| format!("EXIF: {e}")));
            Some(exif)
        }
        Err(exif::Error::NotFound(_)) if jpeg_format => None,
        Err(e) => return Err(format!("Cannot parse image metadata: {e}")),
    };
    let mut raw = RawMetadata {
        path: path.to_string_lossy().into_owned(),
        is_dng: path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("dng"))
            || exif.as_ref().is_some_and(|e| e.get_field(Tag(Context::Tiff, 50706), In::PRIMARY).is_some()),
        warnings,
        ..Default::default()
    };
    raw.format = if raw.is_dng { "DNG" } else if jpeg_format { "JPEG" } else { "TIFF" }.to_owned();
    if let Some(exif) = &exif {
        for (tag, key) in [
            (Tag::Make, "Exif.Image.Make"), (Tag::Model, "Exif.Image.Model"),
            (Tag::LensMake, "Exif.Photo.LensMake"), (Tag::LensModel, "Exif.Photo.LensModel"),
            (Tag::LensSerialNumber, "Exif.Photo.LensSerialNumber"),
            (Tag::PhotographicSensitivity, "Exif.Photo.ISOSpeedRatings"),
            (Tag::RecommendedExposureIndex, "Exif.Photo.RecommendedExposureIndex"),
            (Tag::ISOSpeed, "Exif.Photo.ISOSpeed")
        ] {
            if let Some(field) = exif.get_field(tag, In::PRIMARY) {
                let text = scalar(&field.value);
                if !text.is_empty() { raw.exif.insert(key.to_owned(), text); }
            }
        }
    }

    let packets = if jpeg_format {
        reader.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        let (packets, extended) = jpeg::packets(&mut reader)?;
        if extended {
            raw.warnings.push("Extended JPEG XMP is present; only the standard packet is read in this prototype".to_owned());
        }
        packets
    } else {
        exif.as_ref().and_then(|e| e.get_field(Tag(Context::Tiff, 700), In::PRIMARY))
            .and_then(|f| match &f.value {
                Value::Byte(bytes) | Value::Undefined(bytes, _) => Some(bytes.clone()),
                Value::Ascii(parts) => Some(parts.join(&0u8)),
                _ => None,
            }).into_iter().collect()
    };
    for packet in packets {
        match xmp::parse(&packet) {
            Ok(values) => merge(&mut raw.xmp, values),
            Err(error) => raw.warnings.push(error),
        }
    }
    Ok(resolve(raw))
}

fn merge(target: &mut BTreeMap<String, String>, values: BTreeMap<String, String>) {
    for (key, value) in values { target.entry(key).or_insert(value); }
}

fn scalar(value: &Value) -> String {
    match value {
        Value::Ascii(parts) => parts.iter().map(|s| String::from_utf8_lossy(s).trim().to_owned()).collect::<Vec<_>>().join(", "),
        Value::Short(items) => items.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
        Value::Long(items) => items.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
        Value::Byte(items) => items.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
        _ => value.display_as(Tag(Context::Tiff, 0)).to_string().trim().to_owned()
    }
}
