use crate::{catalog, ANALOG_NAMESPACE, ANALOG_PREFIX, NAMESPACE, PREFIX};
use std::collections::BTreeMap;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const MAX_PACKET: usize = 16 * 1024 * 1024;

fn canonical(ns: Option<&str>, name: &str) -> Option<String> {
    let prefix = match ns? {
        NAMESPACE => PREFIX,
        n if n == ANALOG_NAMESPACE || n == format!("{ANALOG_NAMESPACE}/") => ANALOG_PREFIX,
        "http://ns.adobe.com/tiff/1.0/" => "Xmp.tiff.",
        "http://ns.adobe.com/exif/1.0/" => "Xmp.exif.",
        "http://cipa.jp/exif/1.0/" => "Xmp.exifEX.",
        "http://ns.adobe.com/exif/1.0/aux/" => "Xmp.aux.",
        _ => return None,
    };
    Some(format!("{prefix}{name}"))
}

fn known(key: &str) -> bool {
    ["DigitizationType", "SchemaVersion", "PreviousDigitizerExif"].iter()
        .any(|p| key == format!("{PREFIX}{p}"))
        || catalog().iter().any(|f| {
            key == format!("{PREFIX}{}", f.xmp_property)
                || f.analog_property.as_ref().is_some_and(|p| key == format!("{ANALOG_PREFIX}{p}"))
                || f.standard_xmp.iter().any(|tag| tag == key)
        })
}

fn decode(data: &[u8]) -> Result<String, String> {
    if data.len() > MAX_PACKET {
        return Err("XMP packet exceeds the 16 MiB parser limit".to_owned());
    }
    let (body, little) = if data.starts_with(&[0xff, 0xfe]) {
        (&data[2..], Some(true))
    } else if data.starts_with(&[0xfe, 0xff]) {
        (&data[2..], Some(false))
    } else { (data, None) };
    if let Some(little) = little {
        if body.len() % 2 != 0 {
            return Err("XMP contains incomplete UTF-16 data".to_owned());
        }
        let words: Vec<u16> = body.chunks_exact(2).map(|c| {
            if little { u16::from_le_bytes([c[0], c[1]]) }
            else { u16::from_be_bytes([c[0], c[1]]) }
        }).collect();
        String::from_utf16(&words).map_err(|e| format!("Invalid UTF-16 XMP: {e}"))
    } else {
        String::from_utf8(body.to_vec()).map_err(|e| format!("Invalid UTF-8 XMP: {e}"))
    }
}

pub fn parse(data: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let text = decode(data)?;
    let text = text.trim_matches('\0').trim_start_matches('\u{feff}');
    let document = roxmltree::Document::parse_with_options(text, roxmltree::ParsingOptions {
        allow_dtd: false, nodes_limit: 100_000, ..Default::default()
    }).map_err(|e| format!("Invalid XMP: {e}"))?;
    let mut result = BTreeMap::new();
    for description in document.descendants().filter(|n| n.has_tag_name((RDF, "Description"))
        && n.parent().is_some_and(|p| p.has_tag_name((RDF, "RDF")))) {
        for attr in description.attributes() {
            if let Some(key) = canonical(attr.namespace(), attr.name()).filter(|k| known(k)) {
                insert(&mut result, key, attr.value().trim().to_owned());
            }
        }
        for property in description.children().filter(|n| n.is_element()) {
            let Some(key) = canonical(property.tag_name().namespace(), property.tag_name().name())
                .filter(|k| known(k)) else { continue };
            let container = property.children().find(|n| {
                n.has_tag_name((RDF, "Seq")) || n.has_tag_name((RDF, "Bag")) || n.has_tag_name((RDF, "Alt"))
            });
            let value = if let Some(container) = container {
                let mut unique = Vec::new();
                for item in container.children().filter(|n| n.has_tag_name((RDF, "li"))) {
                    let item = simple_text(item);
                    if !unique.contains(&item) { unique.push(item); }
                }
                unique.join(", ")
            } else if let Some(resource) = property.attribute((RDF, "resource")) {
                resource.trim().to_owned()
            } else { simple_text(property) };
            insert(&mut result, key, value);
        }
    }
    Ok(result)
}

fn simple_text(node: roxmltree::Node<'_, '_>) -> String {
    node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>().trim().to_owned()
}
fn insert(map: &mut BTreeMap<String, String>, key: String, value: String) {
    if !value.is_empty() { map.entry(key).or_insert(value); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_dtd_entities() {
        assert!(parse(br#"<!DOCTYPE x [<!ENTITY secret SYSTEM "file:///etc/passwd">]><x/>"#).is_err());
    }
    #[test]
    fn reads_utf16_attributes_by_uri() {
        let xml = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:q="urn:filmmeta:metadata:1.0/" q:FilmName="Плёнка"/></rdf:RDF>"#;
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(parse(&bytes).unwrap()["Xmp.fm.FilmName"], "Плёнка");
    }
}
