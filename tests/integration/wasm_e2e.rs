//! End-to-end integration tests for WebAssembly module metadata.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

const MINIMAL_WASM: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

#[test]
fn wasm_e2e_reports_header_and_skips_templates() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("empty.wasm");
    fs::write(&path, MINIMAL_WASM).expect("write");

    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Wasm"));
    let meta = result.outputs[0]
        .wasm_metadata
        .as_ref()
        .expect("wasm_metadata");
    assert_eq!(meta.magic_ok, Some(true));
    assert_eq!(meta.version, Some(1));
    assert!(
        result.outputs[0].templates.is_empty(),
        "WASM modules are metadata-only"
    );
}
