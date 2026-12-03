mod catalog;
mod jpeg;
mod reader;
mod resolve;
mod xmp;

pub use catalog::{catalog, FieldDefinition, ANALOG_NAMESPACE, ANALOG_PREFIX, NAMESPACE, PREFIX};
pub use reader::{is_supported, read_photo, ReadError};
pub use resolve::{resolve, MetadataSnapshot, RawMetadata};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
