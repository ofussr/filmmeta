//! Compatibility with Python schema.make_tags; only explicitly edited fields; empty strings explicitly delete custom metadata.
use crate::{catalog, MetadataSnapshot, PREFIX, ANALOG_PREFIX};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Omitted fields are unchanged; empty strings remove custom XMP only.
pub type WritePatch = BTreeMap<String, String>;
pub fn has_custom_value(s:&MetadataSnapshot,id:&str)->bool{
    catalog().iter().find(|f|f.id==id).is_some_and(|f|
        s.xmp.contains_key(&format!("{PREFIX}{}",f.xmp_property)) ||
        f.analog_property.as_ref().is_some_and(|p|s.xmp.contains_key(&format!("{ANALOG_PREFIX}{p}"))))
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteOptions {
    #[serde(default)]
    pub standard_exif: bool,
    #[serde(default)]
    pub analog_exif: bool,
}
#[derive(Debug)]
pub(crate) struct Plan {
    pub xmp: BTreeMap<String, Option<String>>,
    pub exif: BTreeMap<String, String>,
}
fn legacy_name(name: &str, maker: &str) -> String {
    if maker.is_empty() || name.eq_ignore_ascii_case(maker)
        || name.to_lowercase().starts_with(&format!("{} ",maker.to_lowercase())) { name.into() }
    else { format!("{maker} {name}") }
}
fn old(s: &MetadataSnapshot, key: &str) -> String {
    s.values.get(key).cloned().unwrap_or_default()
}
pub(crate) fn plan(patch: &WritePatch, opt: WriteOptions, s: &MetadataSnapshot) -> Result<Plan,String> {
    let mut xmp=BTreeMap::new(); let mut exif=BTreeMap::new(); let mut edited=BTreeMap::new();
    let method=patch.get("method").map(|s|s.trim()).unwrap_or("");
    if !matches!(method,""|"scan"|"camera") {return Err("Digitization method must be scan or camera".into());}
    let inactive=|role:&str| (method=="scan" && matches!(role,"copy_camera"|"copy_lens")) || (method=="camera" && role=="scanner");
    for (key, val) in patch {
        if key=="method" { if !method.is_empty(){xmp.insert(format!("{PREFIX}DigitizationType"),Some(method.into()));} continue; }
        let f=catalog().iter().find(|f|f.id==*key).ok_or_else(||format!("Unknown field: {key}"))?;
        let val=val.trim();
        if inactive(&f.role) {continue;}
        if val.is_empty() {
            if has_custom_value(s,key){
                edited.insert(key.clone(),String::new());
                xmp.insert(format!("{PREFIX}{}",f.xmp_property),None);
                if let Some(legacy)=&f.analog_property{xmp.insert(format!("{ANALOG_PREFIX}{legacy}"),None);}
            }
            continue;
        }
        if key=="film.iso" && (!val.bytes().all(|b|b.is_ascii_digit()) || val.parse::<u16>().ok().filter(|n|*n>0).is_none()) {return Err("ISO must be an integer from 1 to 65535".into());}
        if matches!(key.as_str(),"film.grain"|"exposure.number") && !val.bytes().all(|b|b.is_ascii_digit()) {return Err(format!("{key} must be a non-negative integer"));}
        if val.chars().any(|c| matches!(c,'\0'..='\u{8}'|'\u{b}'|'\u{c}'|'\u{e}'..='\u{1f}'|'\u{fffe}'|'\u{ffff}')) {return Err(format!("Invalid XML character in {key}"));}
        edited.insert(key.clone(),val.to_owned());
        xmp.insert(format!("{PREFIX}{}",f.xmp_property),Some(val.into()));
        if opt.analog_exif {if let Some(legacy)=&f.analog_property {xmp.insert(format!("{ANALOG_PREFIX}{legacy}"),Some(val.into()));}}
        if opt.standard_exif && !s.is_dng { if let Some(tag)=&f.exif_tag {
            exif.insert(tag.clone(),val.into());
            for key in &f.standard_xmp {xmp.insert(key.clone(),Some(val.into()));}
        }}
    }
    if xmp.is_empty(){return Err("No metadata changes to write".into());}
    if opt.analog_exif {
        for (role,field) in [("film","name"),("scanner","model")] {
            let maker_key=format!("{role}.manufacturer");let name_key=format!("{role}.{field}");
            if !edited.contains_key(&maker_key) && !edited.contains_key(&name_key) {continue;}
            // The original custom fields, not an inferred DNG digitizer or EXIF fallback.
            let get=|id:&str| {
                let explicit=s.sources.get(id).is_some_and(|k|k.starts_with(PREFIX)||k.starts_with(ANALOG_PREFIX));
                edited.get(id).cloned().unwrap_or_else(||if explicit{old(s,id)}else{String::new()})
            };
            let maker=get(&maker_key);let name=get(&name_key);
            let (maker_tag,name_tag)=if role=="film"{("FilmMaker","Film")}else{("ScannerMaker","Scanner")};
            if !name.is_empty(){xmp.insert(format!("{ANALOG_PREFIX}{name_tag}"),Some(legacy_name(&name,&maker)));}
            if !maker.is_empty(){xmp.insert(format!("{ANALOG_PREFIX}{maker_tag}"),Some(maker));}
        }
    }
    // Only the namespaces controlled by the selected compatibility policy are cleared.
    for f in catalog().iter().filter(|f|inactive(&f.role)){
        xmp.insert(format!("{PREFIX}{}",f.xmp_property),None);
        if opt.analog_exif {if let Some(p)=&f.analog_property{xmp.insert(format!("{ANALOG_PREFIX}{p}"),None);}}
    }
    xmp.insert(format!("{PREFIX}SchemaVersion"),Some("1".into()));
    let previous=format!("{PREFIX}PreviousDigitizerExif");
    if !exif.is_empty() && !s.xmp.contains_key(&previous) {
        let snapshot:BTreeMap<_,_>=catalog().iter().filter_map(|f|f.exif_tag.as_ref()).filter_map(|tag|s.exif.get(tag).map(|v|(tag,v))).collect();
        if !snapshot.is_empty(){xmp.insert(previous,Some(serde_json::to_string(&snapshot).map_err(|e|e.to_string())?));}
    }
    Ok(Plan{xmp,exif})
}
