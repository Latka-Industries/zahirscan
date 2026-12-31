//! Jupyter notebook (`.ipynb`) metadata: kernel, cell counts, compact sketch.
//!
//! Output is produced by [`crate::parsers::structured::jupyter::extract_jupyter_metadata`].
//! Cell sources are never dumped in full, and notebooks are never executed.

use serde::{Deserialize, Serialize};

use crate::results::MinimalFallback;

fn is_false(v: &bool) -> bool {
    !*v
}

/// One cell in a compact [`JupyterMetadata`] sketch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct JupyterCellSketch {
    /// Notebook `cell_type` (`markdown`, `code`, `raw`, or another label).
    pub cell_type: String,
    /// First non-empty source line, truncated. Omitted when the cell has no previewable text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// Jupyter notebook metadata: kernel / language, cell counts by type, and a capped cell sketch.
///
/// Empty `cells` and a false `sketch_truncated` are omitted from JSON.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct JupyterMetadata {
    /// File size in bytes
    pub file_size: Option<usize>,
    /// Notebook `nbformat` major version
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nbformat: Option<u64>,
    /// Notebook `nbformat_minor` version
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nbformat_minor: Option<u64>,
    /// `metadata.kernelspec.name` when present
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kernel_name: Option<String>,
    /// Kernel language, or `metadata.language_info.name` as fallback
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Total number of cells
    pub cell_count: Option<usize>,
    /// Number of `code` cells
    pub code_cell_count: Option<usize>,
    /// Number of `markdown` cells
    pub markdown_cell_count: Option<usize>,
    /// Number of `raw` cells
    pub raw_cell_count: Option<usize>,
    /// Compact cell sketch (`cell_type` + short first-line preview; capped)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<JupyterCellSketch>,
    /// True when the cell sketch hit its cap or a preview was shortened
    #[serde(default, skip_serializing_if = "is_false")]
    pub sketch_truncated: bool,
}

crate::impl_minimal_fallback!(JupyterMetadata, file_size);
