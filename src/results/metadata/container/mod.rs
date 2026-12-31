//! Container/archive metadata structures (ZIP, TAR, 7z, etc.)

pub mod archive;
pub mod sevenz;
pub mod zip;

pub use archive::{ArchiveEntry, ArchiveMetadata};
pub use sevenz::{SevenZipEntry, SevenZipMetadata};
pub use zip::{ZipEntry, ZipMetadata};
