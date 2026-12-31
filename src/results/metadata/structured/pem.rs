//! PEM / certificate (`.pem`, `.crt`, `.cer`) metadata: block inventory.
//!
//! Output is produced by [`crate::parsers::structured::extract_pem_metadata`].
//! Parsing is text (and optional DER) only: no chain validation, trust store, or
//! signature checks. Private-key blocks record the label and presence flag;
//! key bytes are never copied into metadata.

use serde::{Deserialize, Serialize};

use crate::results::MinimalFallback;

fn is_false(v: &bool) -> bool {
    !*v
}

/// One PEM (or DER) block in a [`PemMetadata`] inventory.
///
/// Certificate blocks may include `subject`, `issuer`, validity, and SANs.
/// Private-key blocks set `private_key` and omit any key material.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct PemBlock {
    /// PEM label (`CERTIFICATE`, `PRIVATE KEY`, …) or `CERTIFICATE` for DER.
    pub label: String,
    /// Certificate subject distinguished name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Certificate issuer distinguished name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// Validity start (`notBefore`) as UTC RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_before: Option<String>,
    /// Validity end (`notAfter`) as UTC RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_after: Option<String>,
    /// Subject Alternative Names (capped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sans: Option<Vec<String>>,
    /// True when the block is a private key. Key bytes are never stored.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private_key: bool,
}

/// PEM / certificate metadata: file size, block count, and a capped block inventory.
///
/// Empty `blocks` is omitted from JSON. There is no crypto validation story.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PemMetadata {
    /// File size in bytes
    pub file_size: Option<usize>,
    /// Number of PEM / DER blocks observed (full count; list may be capped)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_count: Option<usize>,
    /// Capped block inventory
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<PemBlock>>,
}

crate::impl_minimal_fallback!(PemMetadata, file_size);
