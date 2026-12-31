//! WebAssembly module (`.wasm`) metadata extraction.
//!
//! Validates the `\0asm` header and version, then inventories sections, imports,
//! and exports via [`wasmparser`]. Function bodies are not executed.

use anyhow::Result;
use memmap2::Mmap;
use wasmparser::{Parser, Payload};

use crate::config::RuntimeConfig;
use crate::parsers::ParseResult;
use crate::results::{WasmMetadata, WasmSection};

/// WebAssembly magic bytes (`\0asm`).
const WASM_MAGIC: &[u8] = b"\0asm";
/// Bytes in a complete WASM header (magic + version).
const WASM_HEADER_LEN: usize = 8;
/// Maximum section rows emitted in `wasm_metadata.sections`.
const MAX_SECTIONS: usize = 64;
/// Maximum import / export names emitted.
const MAX_NAMES: usize = 64;

/// True when `bytes` starts with the WebAssembly magic.
#[must_use]
pub(crate) fn has_wasm_magic(bytes: &[u8]) -> bool {
    bytes.len() >= WASM_MAGIC.len() && bytes.starts_with(WASM_MAGIC)
}

/// Extract WebAssembly module metadata. Header inventory only; never executes.
///
/// Invalid magic still returns [`Ok`] with `magic_ok: false` so a misnamed `.wasm`
/// file is reported instead of a size-only fallback.
///
/// # Errors
///
/// Infallible: always returns `Ok`. Parse failures leave later inventory fields unset.
pub fn extract_wasm_metadata(
    mmap: &Mmap,
    stats: &ParseResult,
    _config: &RuntimeConfig,
) -> Result<WasmMetadata> {
    Ok(extract_wasm_metadata_from_bytes(
        mmap.as_ref(),
        stats.byte_count,
    ))
}

fn extract_wasm_metadata_from_bytes(content: &[u8], file_size: usize) -> WasmMetadata {
    let mut meta = WasmMetadata {
        file_size: Some(file_size),
        magic_ok: Some(has_wasm_magic(content)),
        ..WasmMetadata::default()
    };

    if content.len() >= WASM_HEADER_LEN && has_wasm_magic(content) {
        let version = u32::from_le_bytes([content[4], content[5], content[6], content[7]]);
        meta.version = Some(version);
    } else {
        return meta;
    }

    let mut sections = Vec::new();
    let mut section_count = 0_usize;
    let mut import_count = 0_usize;
    let mut export_count = 0_usize;
    let mut imports = Vec::new();
    let mut exports = Vec::new();

    for payload in Parser::new(0).parse_all(content) {
        let payload = match payload {
            Ok(p) => p,
            Err(e) => {
                log::debug!("wasmparser failed: {e}");
                break;
            }
        };

        if let Some((id, range)) = payload.as_section() {
            section_count += 1;
            if sections.len() < MAX_SECTIONS {
                sections.push(WasmSection {
                    id,
                    name: section_name(&payload, id),
                    size: range.end.saturating_sub(range.start),
                });
            }
        }

        match payload {
            Payload::ImportSection(reader) => {
                for item in reader.into_imports() {
                    match item {
                        Ok(import) => {
                            import_count = import_count.saturating_add(1);
                            if imports.len() < MAX_NAMES {
                                imports.push(format!("{}.{}", import.module, import.name));
                            }
                        }
                        Err(e) => {
                            log::debug!("wasm import parse failed: {e}");
                            break;
                        }
                    }
                }
            }
            Payload::ExportSection(reader) => {
                for item in reader {
                    match item {
                        Ok(export) => {
                            export_count = export_count.saturating_add(1);
                            if exports.len() < MAX_NAMES {
                                exports.push(export.name.to_string());
                            }
                        }
                        Err(e) => {
                            log::debug!("wasm export parse failed: {e}");
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    meta.section_count = Some(section_count);
    if !sections.is_empty() {
        meta.sections = Some(sections);
    }
    meta.import_count = Some(import_count);
    meta.export_count = Some(export_count);
    if !imports.is_empty() {
        meta.imports = Some(imports);
    }
    if !exports.is_empty() {
        meta.exports = Some(exports);
    }
    meta
}

fn section_name(payload: &Payload<'_>, id: u8) -> String {
    if let Payload::CustomSection(reader) = payload {
        let name = reader.name();
        if !name.is_empty() {
            return name.to_string();
        }
    }
    match id {
        0 => "custom",
        1 => "type",
        2 => "import",
        3 => "function",
        4 => "table",
        5 => "memory",
        6 => "global",
        7 => "export",
        8 => "start",
        9 => "element",
        10 => "code",
        11 => "data",
        12 => "data_count",
        13 => "tag",
        _ => "unknown",
    }
    .to_string()
}

crate::no_template_mining!(
    extract_wasm_templates,
    "WebAssembly modules are binary; header inventory only, no template mining or execution."
);
