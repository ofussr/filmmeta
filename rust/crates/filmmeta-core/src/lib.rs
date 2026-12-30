mod catalog;
mod jpeg;
mod reader;
mod resolve;
mod xmp;

pub use catalog::{catalog, FieldDefinition, ANALOG_NAMESPACE, ANALOG_PREFIX, NAMESPACE, PREFIX};
pub use reader::{is_supported, read_photo, ReadError};
pub use resolve::{resolve, MetadataSnapshot, RawMetadata};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod write_plan;
mod writer;
mod verify;
pub use writer::{write_with_backup,write_photo, WriteReport};
pub use write_plan::{has_custom_value, WriteOptions, WritePatch};
