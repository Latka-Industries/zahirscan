//! EML email (`.eml`) metadata: MIME headers, attachment names, short body sketch.
//!
//! Output is produced by [`crate::parsers::structured::extract_eml_metadata`].
//! Full message bodies and attachment bytes are never copied into metadata.

use serde::{Deserialize, Serialize};

use crate::results::MinimalFallback;

/// One attachment row in a [`EmlMetadata`] inventory.
///
/// `size_hint` is the decoded body length when known. Attachment bytes are never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct EmlAttachment {
    /// Filename from `Content-Disposition` or `Content-Type` `name`, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// Attachment MIME type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Decoded body length in bytes, when the part body can be measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_hint: Option<usize>,
}

/// EML metadata: file size, MIME headers, attachment inventory, and a short body preview.
///
/// Empty header fields and empty `attachments` are omitted from JSON.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EmlMetadata {
    /// File size in bytes
    pub file_size: Option<usize>,
    /// `From` header (decoded)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// `To` header (decoded)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// `Cc` header (decoded)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cc: Option<String>,
    /// `Subject` header (decoded)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// `Date` header
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// `Message-ID` header
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// Root `Content-Type` MIME type
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Number of attachments observed (full count; list may be capped)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_count: Option<usize>,
    /// Capped attachment inventory (`filename`, `content_type`, `size_hint`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmlAttachment>>,
    /// Short collapsed body sketch. Full bodies are never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_preview: Option<String>,
}

crate::impl_minimal_fallback!(EmlMetadata, file_size);
