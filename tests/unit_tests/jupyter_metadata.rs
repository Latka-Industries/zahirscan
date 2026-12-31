//! Unit tests for Jupyter notebook metadata: kernel, cell counts, and compact sketch.

use crate::get_test_config;
use std::time::Duration;
use zahirscan::parsers::structured::extract_jupyter_metadata;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::JupyterMetadata;
use zahirscan::utils::filetypes::detect_file_type;

fn get_test_stats(byte_count: usize) -> ParseResult {
    ParseResult {
        file_path: "sample.ipynb".to_string(),
        file_type: FileType::Jupyter,
        line_count: 0,
        byte_count,
        token_count: byte_count / 4,
        duration: Duration::ZERO,
        is_binary: false,
        ..Default::default()
    }
}

fn extract(json: &str) -> JupyterMetadata {
    let stats = get_test_stats(json.len());
    extract_jupyter_metadata(json.as_bytes(), &stats).unwrap()
}

#[test]
fn detect_ipynb_as_jupyter_even_when_path_missing() {
    assert_eq!(detect_file_type("notebook.ipynb"), FileType::Jupyter);
    assert_eq!(detect_file_type("NOTEBOOK.IPYNB"), FileType::Jupyter);
}

#[test]
fn detect_ipynb_on_disk_is_jupyter_not_code() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("on_disk.ipynb");
    std::fs::write(
        &path,
        r#"{"nbformat":4,"nbformat_minor":5,"metadata":{},"cells":[]}"#,
    )
    .unwrap();
    assert_eq!(detect_file_type(path.to_str().unwrap()), FileType::Jupyter);
}

#[test]
fn extract_kernel_counts_and_sketch() {
    let json = r##"{
      "nbformat": 4,
      "nbformat_minor": 5,
      "metadata": {
        "kernelspec": {"name": "python3", "language": "python", "display_name": "Python 3"},
        "language_info": {"name": "python"}
      },
      "cells": [
        {"cell_type": "markdown", "source": ["# Title\n", "\n", "Body\n"]},
        {"cell_type": "code", "source": "print('hello')\nprint('world')\n", "outputs": []},
        {"cell_type": "raw", "source": ["raw note\n"]}
      ]
    }"##;
    let meta = extract(json);
    assert_eq!(meta.nbformat, Some(4));
    assert_eq!(meta.nbformat_minor, Some(5));
    assert_eq!(meta.kernel_name.as_deref(), Some("python3"));
    assert_eq!(meta.language.as_deref(), Some("python"));
    assert_eq!(meta.cell_count, Some(3));
    assert_eq!(meta.code_cell_count, Some(1));
    assert_eq!(meta.markdown_cell_count, Some(1));
    assert_eq!(meta.raw_cell_count, Some(1));
    assert_eq!(meta.cells.len(), 3);
    assert_eq!(meta.cells[0].cell_type, "markdown");
    assert_eq!(meta.cells[0].preview.as_deref(), Some("# Title"));
    assert_eq!(meta.cells[1].cell_type, "code");
    assert_eq!(meta.cells[1].preview.as_deref(), Some("print('hello')"));
    assert_eq!(meta.cells[2].cell_type, "raw");
    assert_eq!(meta.cells[2].preview.as_deref(), Some("raw note"));
    assert!(!meta.sketch_truncated);
}

#[test]
fn jupyter_metadata_omits_empty_sketch_fields_in_json() {
    let meta = extract(r#"{"nbformat":4,"nbformat_minor":4,"metadata":{},"cells":[]}"#);
    let json = serde_json::to_value(&meta).unwrap();
    assert!(json.get("cells").is_none());
    assert!(json.get("sketch_truncated").is_none());
    assert_eq!(json.get("cell_count").and_then(|v| v.as_u64()), Some(0));
}

#[test]
fn extract_jupyter_caps_cell_sketch() {
    let mut cells = String::from("[");
    for i in 0..40 {
        if i > 0 {
            cells.push(',');
        }
        cells.push_str(&format!(
            r#"{{"cell_type":"code","source":["print({i})\n"]}}"#
        ));
    }
    cells.push(']');
    let json = format!(r#"{{"nbformat":4,"metadata":{{}},"cells":{cells}}}"#);
    let meta = extract(&json);
    assert_eq!(meta.cell_count, Some(40));
    assert_eq!(meta.code_cell_count, Some(40));
    assert_eq!(meta.cells.len(), 32);
    assert!(meta.sketch_truncated);
}

#[test]
fn extract_jupyter_nbformat3_worksheets() {
    let json = r#"{
      "nbformat": 3,
      "nbformat_minor": 0,
      "metadata": {"language_info": {"name": "python"}},
      "worksheets": [
        {"cells": [{"cell_type": "code", "input": "x = 1\n", "source": "x = 1\n"}]}
      ]
    }"#;
    let meta = extract(json);
    assert_eq!(meta.nbformat, Some(3));
    assert_eq!(meta.language.as_deref(), Some("python"));
    assert_eq!(meta.cell_count, Some(1));
    assert_eq!(meta.code_cell_count, Some(1));
}

#[test]
fn invalid_jupyter_json_is_error() {
    let stats = get_test_stats(3);
    assert!(extract_jupyter_metadata(b"not json", &stats).is_err());
}

#[test]
fn jupyter_templates_are_empty() {
    let stats = get_test_stats(2);
    let config = get_test_config();
    let mining =
        zahirscan::parsers::structured::extract_jupyter_templates(b"{}", &stats, &config).unwrap();
    assert!(mining.templates.is_empty());
}

#[test]
fn minimal_fallback_jupyter_metadata_has_empty_sketch() {
    let meta = zahirscan::results::create_minimal_fallback::<JupyterMetadata>(42);
    assert_eq!(meta.file_size, Some(42));
    assert!(meta.cells.is_empty());
    assert!(!meta.sketch_truncated);
}
