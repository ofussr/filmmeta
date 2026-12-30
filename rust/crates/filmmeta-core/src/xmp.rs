use crate::{catalog, ANALOG_NAMESPACE, ANALOG_PREFIX, NAMESPACE, PREFIX};
use std::collections::BTreeMap;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const MAX_PACKET: usize = 16 * 1024 * 1024;

pub(crate) fn canonical(ns: Option<&str>, name: &str) -> Option<String> {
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

// Patch only the affected property spans, retaining other XML bytes, namespace
// declarations, padding, packet processing instructions and opaque vendor data.
const EMPTY_PACKET: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"></rdf:RDF></x:xmpmeta>"#;
fn escape(value: &str) -> String {
    value.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")
        .replace('\t',"&#9;").replace('\n',"&#10;").replace('\r',"&#13;")
}
fn split_key(key:&str)->Result<(&str,&str,&str),String>{
    let rest=key.strip_prefix("Xmp.").ok_or_else(||format!("Invalid XMP key {key}"))?;
    let (prefix,prop)=rest.split_once('.').ok_or_else(||format!("Invalid XMP key {key}"))?;
    let uri=match prefix{
        "fm"=>NAMESPACE,"AnalogExif"=>ANALOG_NAMESPACE,"tiff"=>"http://ns.adobe.com/tiff/1.0/",
        "exif"=>"http://ns.adobe.com/exif/1.0/","exifEX"=>"http://cipa.jp/exif/1.0/","aux"=>"http://ns.adobe.com/exif/1.0/aux/",
        _=>return Err(format!("Unsupported namespace {prefix}")),
    };
    if !known(key){return Err(format!("Unknown XMP property {key}"));}
    Ok((prefix,uri,prop))
}
pub(crate) fn patch(packet:Option<&[u8]>, updates:&BTreeMap<String,Option<String>>)->Result<Vec<u8>,String>{
    let raw=packet.unwrap_or(EMPTY_PACKET.as_bytes());
    let utf16=if raw.starts_with(&[0xff,0xfe]){Some(true)}else if raw.starts_with(&[0xfe,0xff]){Some(false)}else{None};
    let decoded=decode(raw)?;
    let text=decoded.trim_start_matches('\u{feff}').trim_end_matches('\0');
    let prefix_len=decoded.len()-decoded.trim_start_matches('\u{feff}').len();
    let suffix=&decoded[prefix_len+text.len()..];
    let doc=roxmltree::Document::parse_with_options(text,roxmltree::ParsingOptions{allow_dtd:false,nodes_limit:100_000,..Default::default()}).map_err(|e|format!("Cannot safely edit XMP: {e}"))?;
    if doc.descendants().any(|n|n.pi().is_some_and(|p|p.target=="xpacket" && p.value.is_some_and(|v|{ let normalized:String=v.chars().filter(|c|!c.is_whitespace()).collect(); normalized.contains("end=\"r\"")||normalized.contains("end='r'") }))){return Err("Read-only XMP packet".into());}
    let mut roots=doc.descendants().filter(|n|n.has_tag_name((RDF,"RDF")));
    let rdf=roots.next().ok_or("XMP has no RDF root")?;
    if roots.next().is_some(){return Err("Multiple RDF roots; cannot safely edit XMP".into());}
    let mut removals=Vec::new();
    for d in rdf.children().filter(|n|n.has_tag_name((RDF,"Description"))){
        let other=d.attribute((RDF,"about")).is_some_and(|s|!s.is_empty()) || d.attribute((RDF,"nodeID")).is_some();
        for a in d.attributes(){
            if canonical(a.namespace(),a.name()).is_some_and(|k|updates.contains_key(&k)){
                if other{return Err("Edited property belongs to another RDF subject".into());}
                removals.push(a.range());
            }
        }
        for p in d.children().filter(|n|n.is_element()){
            if canonical(p.tag_name().namespace(),p.tag_name().name()).is_some_and(|k|updates.contains_key(&k)){
                if other{return Err("Edited property belongs to another RDF subject".into());}
                removals.push(p.range());
            }
        }
    }
    let mut namespaces=BTreeMap::new();let mut properties=String::new();
    for (key,value) in updates {
        let (p,uri,name)=split_key(key)?;
        if let Some(v)=value {
            namespaces.insert(p,uri);
            if key=="Xmp.exif.ISOSpeedRatings" {properties+=&format!("<{p}:{name}><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></{p}:{name}>",escape(v));}
            else {properties+=&format!("<{p}:{name}>{}</{p}:{name}>",escape(v));}
        }
    }
    let mut desc=String::from("<rdf:Description xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" rdf:about=\"\"");
    for (prefix,uri) in namespaces{desc+=&format!(" xmlns:{prefix}=\"{uri}\"");}
    desc+=&format!(">{properties}</rdf:Description>");
    // Insert at the exact end tag. A self-closing RDF root is conservatively refused.
    let range=rdf.range();
    let end=text[range.clone()].rfind("</").ok_or("Self-closing RDF root not supported for writing")?+range.start;
    let mut edited=text.to_owned();edited.insert_str(end,&desc);
    removals.sort_by_key(|r|std::cmp::Reverse(r.start));
    for r in removals {if r.end>end{return Err("Invalid XMP patch range".into());}edited.replace_range(r,"");}
    let parsed=parse(edited.as_bytes())?;
    for (key,v) in updates {
        match v {Some(v) if parsed.get(key)==Some(v)=>{},None if !parsed.contains_key(key)=>{},_=>return Err(format!("XMP verification failed: {key}"))}
    }
    let result=format!("{}{}{}",&decoded[..prefix_len],edited,suffix);
    let out=if let Some(le)=utf16 {
        let mut buf=if le{vec![0xff,0xfe]}else{vec![0xfe,0xff]};
        for w in result.encode_utf16(){buf.extend(if le{w.to_le_bytes()}else{w.to_be_bytes()});}buf
    } else {result.into_bytes()};
    if out.len()>MAX_PACKET{return Err("Edited XMP exceeds 16 MiB".into());}
    Ok(out)
}

#[cfg(test)]
mod writer_tests {
    use super::*;
    #[test]
    fn retains_vendor_xml_exactly_and_patches_aliases() {
        let orig=r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:other="urn:filmmeta:metadata:1.0/" xmlns:vendor="LSI/" other:FilmName='old' vendor:settings="&lt;settings&gt;&amp;&#xD;"><vendor:opaque><vendor:item>Keep me</vendor:item></vendor:opaque><other:FilmName>duplicate</other:FilmName></rdf:Description></rdf:RDF>"#;
        let key=format!("{PREFIX}FilmName");
        let out=patch(Some(orig.as_bytes()),&BTreeMap::from([(key.clone(),Some("Кодак & <Gold>".into()))])).unwrap();
        let xml=String::from_utf8(out.clone()).unwrap();
        assert!(xml.contains(r#"vendor:settings="&lt;settings&gt;&amp;&#xD;"><vendor:opaque><vendor:item>Keep me</vendor:item></vendor:opaque>"#));
        assert!(!xml.contains("other:FilmName"));
        assert_eq!(parse(&out).unwrap()[&key],"Кодак & <Gold>");
        let deleted=patch(Some(&out),&BTreeMap::from([(key.clone(),None)])).unwrap();
        assert!(!parse(&deleted).unwrap().contains_key(&key));
    }
    #[test]
    fn preserves_utf16_encoding() {
        let xml=r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:fm="urn:filmmeta:metadata:1.0/" fm:FilmName="Плёнка"/></rdf:RDF>"#;
        for le in [true,false] {
            let mut input=if le{vec![0xff,0xfe]}else{vec![0xfe,0xff]};
            for w in xml.encode_utf16(){input.extend(if le{w.to_le_bytes()}else{w.to_be_bytes()});}
            let out=patch(Some(&input),&BTreeMap::from([(format!("{PREFIX}FilmName"),Some("Kodak".into()))])).unwrap();
            assert_eq!(out[..2],input[..2]);assert_eq!(parse(&out).unwrap()[&format!("{PREFIX}FilmName")],"Kodak");
        }
    }
    #[test]
    fn refuses_read_only_or_malformed_xml() {
        let map=BTreeMap::from([(format!("{PREFIX}FilmName"),Some("Kodak".into()))]);
        for raw in [b"<broken".as_slice(),b"<!DOCTYPE x [<!ENTITY a 'x'>]><x>&a;</x>",br#"<?xpacket begin=""?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description/></rdf:RDF><?xpacket end="r"?>"#] {
            assert!(patch(Some(raw),&map).is_err());
        }
    }
}
