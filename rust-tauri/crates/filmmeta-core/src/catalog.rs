use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const NAMESPACE: &str = "urn:filmmeta:metadata:1.0/";
pub const PREFIX: &str = "Xmp.fm.";
pub const ANALOG_NAMESPACE: &str = "http://analogexif.sourceforge.net/ns";
pub const ANALOG_PREFIX: &str = "Xmp.AnalogExif.";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldDefinition {
    pub id: String,
    pub role: String,
    pub field: String,
    pub label_key: String,
    pub xmp_property: String,
    pub analog_property: Option<String>,
    pub exif_tag: Option<String>,
    pub standard_xmp: Vec<String>,
    pub default_visible: bool,
}

pub fn catalog() -> &'static [FieldDefinition] {
    static FIELDS: OnceLock<Vec<FieldDefinition>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../ui/catalog/fields.json"))
            .expect("the embedded field catalog must be valid")
    })
}
