//! Unit tests for WebAssembly module metadata: detection, header validation, inventory.

use crate::get_test_config;
use std::fs;
use std::time::Duration;
use zahirscan::parsers::models::wasm::extract_wasm_metadata;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::WasmMetadata;
use zahirscan::utils::filetypes::detect_file_type;

/// Empty core module: magic + version 1.
const MINIMAL_WASM: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

/// Module with `env.log` import and `run` export (no execution).
const IMPORT_EXPORT_WASM: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // header
    0x01, 0x04, 0x01, 0x60, 0x00, 0x00, // type: () -> ()
    0x02, 0x0b, 0x01, 0x03, b'e', b'n', b'v', 0x03, b'l', b'o', b'g', 0x00,
    0x00, // import env.log
    0x03, 0x02, 0x01, 0x00, // function type 0
    0x07, 0x07, 0x01, 0x03, b'r', b'u', b'n', 0x00, 0x01, // export "run" func 1
    0x0a, 0x04, 0x01, 0x02, 0x00, 0x0b, // code: empty body
];

fn get_test_stats(path: &str, byte_count: usize) -> ParseResult {
    ParseResult {
        file_path: path.to_string(),
        file_type: FileType::Wasm,
        line_count: 0,
        byte_count,
        token_count: 0,
        duration: Duration::ZERO,
        is_binary: true,
        ..Default::default()
    }
}

fn extract_from_bytes(path: &str, bytes: &[u8]) -> WasmMetadata {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(path);
    fs::write(&file, bytes).unwrap();
    let mmap = unsafe { memmap2::Mmap::map(&fs::File::open(&file).unwrap()).unwrap() };
    let stats = get_test_stats(file.to_str().unwrap(), bytes.len());
    extract_wasm_metadata(&mmap, &stats, &get_test_config()).expect("extract")
}

#[test]
fn detect_wasm_extension_even_when_path_missing() {
    assert_eq!(detect_file_type("mod.wasm"), FileType::Wasm);
    assert_eq!(detect_file_type("MOD.WASM"), FileType::Wasm);
}

#[test]
fn detect_wasm_magic_when_extension_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("payload.bin");
    fs::write(&path, MINIMAL_WASM).unwrap();
    assert_eq!(detect_file_type(path.to_str().unwrap()), FileType::Wasm);
}

#[test]
fn wat_stays_code() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mod.wat");
    fs::write(&path, "(module)\n").unwrap();
    assert_eq!(detect_file_type(path.to_str().unwrap()), FileType::Code);
}

#[test]
fn extract_minimal_module_header() {
    let meta = extract_from_bytes("empty.wasm", MINIMAL_WASM);
    assert_eq!(meta.file_size, Some(MINIMAL_WASM.len()));
    assert_eq!(meta.magic_ok, Some(true));
    assert_eq!(meta.version, Some(1));
    assert_eq!(meta.section_count, Some(0));
    assert!(meta.sections.is_none());
    assert_eq!(meta.import_count, Some(0));
    assert_eq!(meta.export_count, Some(0));
    assert!(meta.imports.is_none());
    assert!(meta.exports.is_none());
}

#[test]
fn extract_lists_sections_imports_and_exports() {
    let meta = extract_from_bytes("mod.wasm", IMPORT_EXPORT_WASM);
    assert_eq!(meta.magic_ok, Some(true));
    assert_eq!(meta.version, Some(1));
    assert_eq!(meta.import_count, Some(1));
    assert_eq!(meta.export_count, Some(1));
    assert_eq!(
        meta.imports.as_deref(),
        Some(["env.log".to_string()].as_slice())
    );
    assert_eq!(
        meta.exports.as_deref(),
        Some(["run".to_string()].as_slice())
    );
    let sections = meta.sections.expect("sections");
    let names: Vec<_> = sections.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"type"), "{names:?}");
    assert!(names.contains(&"import"), "{names:?}");
    assert!(names.contains(&"export"), "{names:?}");
    assert!(names.contains(&"code"), "{names:?}");
    assert_eq!(meta.section_count, Some(sections.len()));
}

#[test]
fn bad_magic_sets_magic_ok_false() {
    let meta = extract_from_bytes("bad.wasm", b"not wasm");
    assert_eq!(meta.magic_ok, Some(false));
    assert!(meta.version.is_none());
    assert!(meta.sections.is_none());
}

#[test]
fn wasm_templates_are_empty() {
    let stats = get_test_stats("mod.wasm", MINIMAL_WASM.len());
    let mining = zahirscan::parsers::models::wasm::extract_wasm_templates(
        MINIMAL_WASM,
        &stats,
        &get_test_config(),
    )
    .unwrap();
    assert!(mining.templates.is_empty());
}

#[test]
fn minimal_fallback_wasm_metadata_has_file_size() {
    let meta = zahirscan::results::create_minimal_fallback::<WasmMetadata>(42);
    assert_eq!(meta.file_size, Some(42));
    assert!(meta.sections.is_none());
}
