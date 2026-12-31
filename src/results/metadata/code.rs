//! Code/script file metadata (script type, size, line count; zero-copy extras: BOM, line endings, etc.;
//! optional compact structure sketch: imports, functions, types, comments).

use serde::{Deserialize, Serialize};

use crate::results::MinimalFallback;

fn is_false(v: &bool) -> bool {
    !*v
}

/// Named function or method in a [`CodeMetadata`] structure sketch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CodeFunction {
    /// Function or method name
    pub name: String,
    /// Parameter list or remainder of the signature when it fits on the declaration line
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// Named type in a [`CodeMetadata`] structure sketch (`class`, `struct`, `enum`, …).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CodeType {
    /// Type, class, struct, enum, trait, or interface name
    pub name: String,
    /// Kind label when known (`class`, `struct`, `enum`, `trait`, `interface`, `type`, …)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// Code/script file metadata: language, size, line count, zero-copy extras, and an optional compact sketch.
///
/// Sketch fields (`imports`, `functions`, `types`, `comments`) are omitted from JSON when empty so
/// older readers stay compatible. Lists are capped; [`Self::sketch_truncated`] is set when a cap is hit.
/// The full source is never included.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CodeMetadata {
    /// Detected script/language (e.g. "python", "rust", "shell") from extension + optional shebang
    pub script_type: String,
    /// File size in bytes
    pub byte_count: usize,
    /// Number of lines
    pub line_count: usize,
    /// BOM if present (e.g. "UTF-8", "UTF-16LE", "UTF-16BE")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bom: Option<String>,
    /// Dominant line ending: "lf", "crlf", "cr", or "mixed"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_ending: Option<String>,
    /// True if file ends with newline
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trailing_newline: Option<bool>,
    /// Longest line length in bytes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_line_length: Option<usize>,
    /// Number of blank (empty or whitespace-only) lines
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blank_line_count: Option<usize>,
    /// Indentation of first non-blank lines: "spaces", "tabs", or "mixed"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indentation: Option<String>,
    /// Compact import / include list (capped; omitted when empty)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    /// Compact function / method list (capped; omitted when empty)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<CodeFunction>,
    /// Compact type / class / struct / enum list (capped; omitted when empty)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<CodeType>,
    /// Short comment or doc excerpts when cheap (capped; omitted when empty)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    /// True when a sketch list hit its cap or the scan stopped at the byte limit
    #[serde(default, skip_serializing_if = "is_false")]
    pub sketch_truncated: bool,
}

impl Default for CodeMetadata {
    fn default() -> Self {
        Self {
            script_type: "unknown".to_string(),
            byte_count: 0,
            line_count: 0,
            bom: None,
            line_ending: None,
            trailing_newline: None,
            max_line_length: None,
            blank_line_count: None,
            indentation: None,
            imports: Vec::new(),
            functions: Vec::new(),
            types: Vec::new(),
            comments: Vec::new(),
            sketch_truncated: false,
        }
    }
}

impl MinimalFallback for CodeMetadata {
    fn minimal_fallback(file_size_bytes: usize) -> Self {
        Self {
            script_type: "unknown".to_string(),
            byte_count: file_size_bytes,
            line_count: 0,
            bom: None,
            line_ending: None,
            trailing_newline: None,
            max_line_length: None,
            blank_line_count: None,
            indentation: None,
            imports: Vec::new(),
            functions: Vec::new(),
            types: Vec::new(),
            comments: Vec::new(),
            sketch_truncated: false,
        }
    }
}
