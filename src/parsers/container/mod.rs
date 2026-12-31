use anyhow::Result;
use memmap2::Mmap;

use crate::config::RuntimeConfig;
use crate::parsers::{FileType, ParseResult};
use crate::results::MiningResult;

pub mod archive;
pub mod sevenz;
pub mod zip;

/// Dispatch by file type; fills `zip_metadata`, `archive_metadata`, or `sevenz_metadata` and returns templates.
///
/// # Errors
///
/// Propagates errors from ZIP, TAR, or 7z metadata extractors, or their template helpers.
pub fn process(
    stats: &mut ParseResult,
    mmap: &Mmap,
    config: &RuntimeConfig,
) -> Result<MiningResult> {
    match stats.file_type {
        FileType::Zip => crate::process_with_metadata!(
            stats,
            mmap,
            config,
            zip_metadata,
            zip::extract_zip_metadata(mmap, stats, config),
            crate::results::ZipMetadata,
            FileType::Zip,
            zip::extract_zip_templates(mmap, stats, config)
        ),
        FileType::Archive => crate::process_with_metadata!(
            stats,
            mmap,
            config,
            archive_metadata,
            archive::extract_archive_metadata(mmap, stats, config),
            crate::results::ArchiveMetadata,
            FileType::Archive,
            archive::extract_archive_templates(mmap, stats, config)
        ),
        FileType::SevenZip => crate::process_with_metadata!(
            stats,
            mmap,
            config,
            sevenz_metadata,
            sevenz::extract_sevenz_metadata(mmap, stats, config),
            crate::results::SevenZipMetadata,
            FileType::SevenZip,
            sevenz::extract_sevenz_templates(mmap, stats, config)
        ),
        _ => unreachable!("container::process called with {:?}", stats.file_type),
    }
}
