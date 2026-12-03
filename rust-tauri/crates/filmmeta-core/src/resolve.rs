use crate::{catalog, FieldDefinition, ANALOG_PREFIX, PREFIX};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct RawMetadata {
    pub path: String,
    pub format: String,
    pub is_dng: bool,
    pub exif: BTreeMap<String, String>,
    pub xmp: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataSnapshot {
    pub path: String,
    pub format: String,
    pub is_dng: bool,
    pub values: BTreeMap<String, String>,
    pub sources: BTreeMap<String, String>,
    pub exif: BTreeMap<String, String>,
    pub xmp: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

fn value(map: &BTreeMap<String, String>, key: &str) -> String {
    map.get(key).map(|s| s.trim().to_owned()).unwrap_or_default()
}

fn custom(raw: &RawMetadata, field: &FieldDefinition) -> (String, String) {
    let own = format!("{PREFIX}{}", field.xmp_property);
    let own_value = value(&raw.xmp, &own);
    if !own_value.is_empty() {
        return (own_value, own);
    }
    if let Some(name) = &field.analog_property {
        let tag = format!("{ANALOG_PREFIX}{name}");
        let legacy = value(&raw.xmp, &tag);
        if !legacy.is_empty() {
            return (legacy, tag);
        }
    }
    (String::new(), String::new())
}

fn standard(raw: &RawMetadata, field: &FieldDefinition) -> (String, String) {
    let Some(tag) = &field.exif_tag else {
        return (String::new(), String::new());
    };
    let mut tags = vec![tag.as_str()];
    if field.id == "film.iso" {
        tags.extend(["Exif.Photo.RecommendedExposureIndex", "Exif.Photo.ISOSpeed"]);
    }
    for tag in tags {
        let result = value(&raw.exif, tag);
        if !result.is_empty() {
            return (result, tag.to_owned());
        }
    }
    for tag in &field.standard_xmp {
        let result = value(&raw.xmp, tag);
        if !result.is_empty() {
            return (result, tag.clone());
        }
    }
    (String::new(), String::new())
}

pub fn resolve(raw: RawMetadata) -> MetadataSnapshot {
    let mut values = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for field in catalog() {
        let mut selected = custom(&raw, field);
        if selected.0.is_empty() && field.exif_tag.is_some() && !raw.is_dng {
            selected = standard(&raw, field);
        }
        values.insert(field.id.clone(), selected.0);
        sources.insert(field.id.clone(), selected.1);
    }
    for id in ["film.name", "scanner.model"] {
        if sources[id].starts_with(ANALOG_PREFIX) {
            let role = id.split('.').next().unwrap();
            let maker_field = catalog().iter().find(|f| f.id == format!("{role}.manufacturer")).unwrap();
            let legacy_maker = value(&raw.xmp,
                &format!("{ANALOG_PREFIX}{}", maker_field.analog_property.as_ref().unwrap()));
            let maker = if legacy_maker.is_empty() { custom(&raw, maker_field).0 } else { legacy_maker };
            let name = &values[id];
            let prefix = format!("{maker} ");
            if !maker.is_empty() && name.to_lowercase().starts_with(&prefix.to_lowercase()) {
                let remainder: String = name.chars().skip(prefix.chars().count()).collect();
                values.insert(id.to_owned(), remainder.trim().to_owned());
            }
        }
    }
    let mut method = value(&raw.xmp, &format!("{PREFIX}DigitizationType"));
    if method != "scan" && method != "camera" {
        method = if ["scanner.manufacturer", "scanner.model"].iter()
            .any(|id| sources[*id].starts_with(ANALOG_PREFIX)) { "scan" } else { "" }.to_owned();
    }
    values.insert("method".to_owned(), method.clone());
    if raw.is_dng {
        let routes: &[(&str, &str)] = match method.as_str() {
            "camera" => &[("copy_camera", "camera"), ("copy_lens", "lens")],
            "scan" => &[("scanner", "camera")],
            _ => &[],
        };
        for (target, original) in routes {
            for field in catalog().iter().filter(|f| f.role == *target) {
                if !values[&field.id].is_empty() {
                    continue;
                }
                if let Some(original_field) = catalog().iter()
                    .find(|f| f.id == format!("{original}.{}", field.field)) {
                    let selected = standard(&raw, original_field);
                    values.insert(field.id.clone(), selected.0);
                    sources.insert(field.id.clone(), selected.1);
                }
            }
        }
    }
    MetadataSnapshot { path: raw.path, format: raw.format, is_dng: raw.is_dng,
        values, sources, exif: raw.exif, xmp: raw.xmp, warnings: raw.warnings }
}
