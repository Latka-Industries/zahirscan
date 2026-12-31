//! 7z archive metadata extraction.
//!
//! Header-only listing: [`sevenz_rust2::Archive::read`] parses the archive header
//! (and decodes an encoded header when needed) without unpacking solid blocks
//! or mining entry contents. Encrypted headers skip listing rather than failing
//! the scan. Declared entry counts and uncompressed totals are capped.

use std::collections::BTreeMap;
use std::io::Cursor;

use anyhow::Result;
use sevenz_rust2::{Archive, Error as SevenZError, Password};

use crate::config::RuntimeConfig;
use crate::parsers::ParseResult;
use crate::parsers::container::zip::ZipOmit;
use crate::results::metadata::{SevenZipEntry, SevenZipMetadata};
use crate::utils::{filetypes::detect_file_type, path_string_helper::should_ignore_path};

/// 7z signature: `7z` + `BC AF 27 1C`.
const SEVENZ_MAGIC: &[u8] = &[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];

/// Maximum file entries emitted in `sevenz_metadata.entries`.
const MAX_SEVENZ_ENTRIES: usize = 4096;
/// Cap on the sum of declared uncompressed sizes of listed entries (1 GiB).
const MAX_SEVENZ_UNCOMPRESSED: u64 = 1 << 30;

/// True when `bytes` starts with the 7z signature.
#[must_use]
pub(crate) fn has_sevenz_magic(bytes: &[u8]) -> bool {
    bytes.len() >= SEVENZ_MAGIC.len() && bytes.starts_with(SEVENZ_MAGIC)
}

/// Extract 7z metadata from archive bytes. Header-only; never unpacks entries.
///
/// Encrypted headers return [`Ok`] with `encrypted: true` and no entry list.
///
/// # Errors
///
/// Returns [`anyhow::Error`] when the bytes are not a readable 7z archive
/// (missing signature, truncated header, or unsupported structure).
pub fn extract_sevenz_metadata(
    content: &[u8],
    stats: &ParseResult,
    config: &RuntimeConfig,
) -> Result<SevenZipMetadata> {
    if !has_sevenz_magic(content) {
        anyhow::bail!("7z parse error: missing 7z signature");
    }

    let mut cursor = Cursor::new(content);
    match Archive::read(&mut cursor, &Password::empty()) {
        Ok(archive) => Ok(list_archive(&archive, stats, config)),
        Err(err) if is_encrypted_header_error(&err) => Ok(encrypted_skip(stats)),
        Err(err) => Err(anyhow::anyhow!("7z parse error: {err}")),
    }
}

fn is_encrypted_header_error(err: &SevenZError) -> bool {
    matches!(
        err,
        SevenZError::PasswordRequired | SevenZError::MaybeBadPassword(_)
    )
}

fn encrypted_skip(stats: &ParseResult) -> SevenZipMetadata {
    SevenZipMetadata {
        file_size: Some(stats.byte_count),
        encrypted: Some(true),
        note: Some("encrypted 7z header; listing skipped.".to_string()),
        ..Default::default()
    }
}

fn list_archive(
    archive: &Archive,
    stats: &ParseResult,
    config: &RuntimeConfig,
) -> SevenZipMetadata {
    let mut entries = Vec::new();
    let mut total_uncompressed: u64 = 0;
    let mut total_compressed: u64 = 0;
    let mut any_compressed_size = false;
    let mut entry_type_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut encrypted = false;
    let mut truncated = false;
    let mut notes: Vec<&str> = Vec::new();

    for (index, file) in archive.files.iter().enumerate() {
        if archive.is_file_encrypted(index) {
            encrypted = true;
        }
        if file.is_directory || file.is_anti_item {
            continue;
        }
        let path = file.name().replace('\\', "/");
        if ZipOmit::should_ignore_path_prefix(&path) || should_ignore_path(&path, config) {
            continue;
        }

        if entries.len() >= MAX_SEVENZ_ENTRIES {
            truncated = true;
            notes.push("entry listing capped.");
            break;
        }

        let size = file.size;
        let next_total = total_uncompressed.saturating_add(size);
        if next_total > MAX_SEVENZ_UNCOMPRESSED {
            truncated = true;
            notes.push("declared uncompressed total exceeds cap.");
            break;
        }
        total_uncompressed = next_total;

        let compressed = file.compressed_size;
        if compressed > 0 {
            any_compressed_size = true;
            total_compressed = total_compressed.saturating_add(compressed);
        }

        let detected_type = detect_file_type(&path).as_metadata_name().to_string();
        *entry_type_counts.entry(detected_type.clone()).or_default() += 1;

        entries.push(SevenZipEntry {
            path,
            uncompressed_size: Some(size),
            compressed_size: (compressed > 0).then_some(compressed),
            detected_type: Some(detected_type),
        });
    }

    if encrypted {
        notes.push("encrypted 7z content; listing is header-only.");
    }

    SevenZipMetadata {
        file_size: Some(stats.byte_count),
        file_count: Some(entries.len()),
        entries: Some(entries),
        total_uncompressed: Some(total_uncompressed),
        total_compressed: any_compressed_size.then_some(total_compressed),
        entry_type_counts: Some(entry_type_counts),
        encrypted: Some(encrypted),
        truncated: truncated.then_some(true),
        note: if notes.is_empty() {
            None
        } else {
            Some(notes.join(" "))
        },
    }
}

crate::no_template_mining!(
    extract_sevenz_templates,
    "7z archives are containers; no template mining."
);
