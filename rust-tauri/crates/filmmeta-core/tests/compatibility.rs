use base64::{engine::general_purpose::STANDARD, Engine};
use filmmeta_core::{catalog, read_photo};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    name: String, extension: String, data: String,
    values: BTreeMap<String, String>, sources: BTreeMap<String, String>, is_dng: bool,
}
#[test]
fn matches_all_python_oracles_and_preserves_images() {
    let fixtures: Vec<Fixture> = serde_json::from_str(include_str!("fixtures/python-oracle.json")).unwrap();
    assert_eq!(fixtures.len(), 28);
    let folder = tempfile::tempdir().unwrap();
    let unicode = folder.path().join("Фото Мирущенко");
    fs::create_dir(&unicode).unwrap();
    for fixture in fixtures {
        let path = unicode.join(format!("{}{}", fixture.name, fixture.extension));
        let bytes = STANDARD.decode(fixture.data).unwrap();
        fs::write(&path, &bytes).unwrap();
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        let actual = read_photo(&path).unwrap_or_else(|e| panic!("{}: {e}", fixture.name));
        assert_eq!(actual.is_dng, fixture.is_dng, "{}", fixture.name);
        assert_eq!(actual.values, fixture.values, "{} values", fixture.name);
        assert_eq!(actual.sources, fixture.sources, "{} sources", fixture.name);
        assert_eq!(Sha256::digest(fs::read(&path).unwrap()), Sha256::digest(&bytes), "{}", fixture.name);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        fs::OpenOptions::new().read(true).write(true).open(&path).unwrap();
    }
}
#[test]
fn keeps_default_visibility() {
    assert_eq!(catalog().len(), 29);
    assert_eq!(catalog().iter().filter(|f| f.default_visible).count(), 14);
}
#[test]
fn rejects_bigtiff_and_bad_headers() {
    let folder = tempfile::tempdir().unwrap();
    for (i, bytes) in [b"II+\0".as_slice(), b"MM\0+", b"not a photo", b"II*"].iter().enumerate() {
        let path = folder.path().join(format!("{i}.tif"));
        fs::write(&path, bytes).unwrap();
        assert!(read_photo(&path).is_err());
    }
}
#[test]
fn refuses_non_image_extensions() {
    assert!(read_photo(Path::new("not-a-photo.txt")).is_err());
}
