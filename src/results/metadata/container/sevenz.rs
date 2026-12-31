//! 7z archive metadata structures (header-only listing; no unpack).

use std::collections::BTreeMap;

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use crate::results::MinimalFallback;

/// Single entry in a 7z archive (path and declared sizes from the header; no decompression).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SevenZipEntry {
    /// Entry path as stored in the archive
    pub path: String,
    /// Uncompressed size in bytes
    pub uncompressed_size: Option<u64>,
    /// Compressed size in bytes when the header records a per-entry packed size
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compressed_size: Option<u64>,
    /// Detected type from extension (e.g. "Pdf", "Image"); best-effort, no decompression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_type: Option<String>,
}

/// 7z archive metadata
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SevenZipMetadata {
    /// Archive file size in bytes
    pub file_size: Option<usize>,
    /// Number of file entries (directories and filtered OS junk omitted)
    pub file_count: Option<usize>,
    /// Entry paths and header-only sizes (no decompression)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<SevenZipEntry>>,
    /// Total uncompressed size in bytes (sum of listed entry sizes)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_uncompressed: Option<u64>,
    /// Total compressed size in bytes when per-entry packed sizes are present
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_compressed: Option<u64>,
    /// Count of listed entries by `detected_type` (e.g. {"Pdf": 42, "Image": 1})
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_type_counts: Option<BTreeMap<String, usize>>,
    /// True when the header or a content block is encrypted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encrypted: Option<bool>,
    /// True when listing stopped at an entry-count or declared-size cap
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    /// Note when listing is skipped or truncated
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Serialize for SevenZipMetadata {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("SevenZipMetadata", 10)?;
        crate::serialize_optional!(state, self.file_size, "file_size");
        crate::serialize_optional!(state, self.file_count, "file_count");
        crate::serialize_optional!(state, self.entries, "entries");
        crate::serialize_optional!(state, self.total_uncompressed, "total_uncompressed");
        crate::serialize_optional!(state, self.total_compressed, "total_compressed");
        crate::serialize_optional!(state, self.entry_type_counts, "entry_type_counts");
        crate::serialize_optional!(state, self.encrypted, "encrypted");
        crate::serialize_optional!(state, self.truncated, "truncated");
        crate::serialize_optional!(state, self.note, "note");
        state.end()
    }
}

crate::impl_minimal_fallback!(SevenZipMetadata, file_size);
