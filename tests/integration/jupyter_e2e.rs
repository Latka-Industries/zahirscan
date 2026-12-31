//! End-to-end integration tests for Jupyter notebook metadata.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn jupyter_e2e_fixture_kernel_and_sketch() {
    let path = format!("{}/tests/fixtures/sample.ipynb", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Jupyter"));
    let meta = result.outputs[0]
        .jupyter_metadata
        .as_ref()
        .expect("jupyter_metadata");
    assert_eq!(meta.kernel_name.as_deref(), Some("python3"));
    assert_eq!(meta.language.as_deref(), Some("python"));
    assert_eq!(meta.nbformat, Some(4));
    assert_eq!(meta.cell_count, Some(4));
    assert_eq!(meta.code_cell_count, Some(1));
    assert_eq!(meta.markdown_cell_count, Some(2));
    assert_eq!(meta.raw_cell_count, Some(1));
    assert_eq!(meta.cells.len(), 4);
    assert!(
        meta.cells.iter().any(|c| c.cell_type == "markdown"
            && c.preview.as_deref() == Some("# ZahirScan notebook sample")),
        "cells: {:?}",
        meta.cells
    );
    assert!(
        result.outputs[0].templates.is_empty(),
        "notebooks are metadata-only"
    );
}

#[test]
fn jupyter_e2e_json_omits_empty_sketch() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("empty.ipynb");
    fs::write(
        &path,
        r#"{"nbformat":4,"nbformat_minor":5,"metadata":{"kernelspec":{"name":"python3","language":"python"}},"cells":[]}"#,
    )
    .expect("write");
    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    let json = serde_json::to_value(&result.outputs[0]).expect("serialize");
    let meta = json.get("jupyter_metadata").expect("jupyter_metadata");
    assert_eq!(
        meta.get("kernel_name").and_then(|v| v.as_str()),
        Some("python3")
    );
    assert_eq!(meta.get("cell_count").and_then(|v| v.as_u64()), Some(0));
    assert!(meta.get("cells").is_none());
    assert!(meta.get("sketch_truncated").is_none());
    assert!(json.get("code_metadata").is_none());
}
