//! WebAssembly module (`.wasm`) metadata: header, sections, imports, exports.
//!
//! Output is produced by [`crate::parsers::models::wasm::extract_wasm_metadata`].
//! Modules are never executed.

use serde::{Deserialize, Serialize};

use crate::results::MinimalFallback;

/// One section in a [`WasmMetadata`] inventory (`id`, short `name`, payload `size`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WasmSection {
    /// Section id byte (`0` custom, `1` type, …).
    pub id: u8,
    /// Short section name (`type`, `import`, `export`, `code`, or a custom name).
    pub name: String,
    /// Section payload size in bytes (excludes the id and size LEB).
    pub size: u64,
}

/// WebAssembly module metadata: header validation plus capped section / import / export lists.
///
/// Empty `sections`, `imports`, and `exports` lists are omitted from JSON.
/// Modules are never executed.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct WasmMetadata {
    /// File size in bytes
    pub file_size: Option<usize>,
    /// True when the file starts with the WebAssembly magic `\0asm`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_ok: Option<bool>,
    /// Module version from the 4-byte header (core modules use `1`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Number of sections observed (full count; list may be capped)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_count: Option<usize>,
    /// Capped section inventory
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<WasmSection>>,
    /// Number of imports (full count; name list may be capped)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_count: Option<usize>,
    /// Number of exports (full count; name list may be capped)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_count: Option<usize>,
    /// Capped import names as `module.field`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imports: Option<Vec<String>>,
    /// Capped export names
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exports: Option<Vec<String>>,
}

crate::impl_minimal_fallback!(WasmMetadata, file_size);
