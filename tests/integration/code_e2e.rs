//! End-to-end integration tests for code/script metadata: file on disk → extract_zahir → Output/JSON.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn code_file_type_detection_py() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("script.py");
    let content = "print(1)\n";
    fs::write(&path, content).expect("write");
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
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Code"));
    let meta = result.outputs[0]
        .code_metadata
        .as_ref()
        .expect("code_metadata");
    assert_eq!(meta.script_type, "python");
    assert_eq!(meta.byte_count, content.len());
    assert_eq!(meta.line_count, 1);
}

#[test]
fn code_e2e_full_mode() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("main.rs");
    let content = "fn main() {\n    println!(\"hi\");\n}\n";
    fs::write(&path, content).expect("write");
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
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Code"));
    let meta = result.outputs[0]
        .code_metadata
        .as_ref()
        .expect("code_metadata");
    assert_eq!(meta.script_type, "rust");
    assert_eq!(meta.byte_count, content.len());
    assert_eq!(meta.line_count, 3);
}

#[test]
fn code_e2e_templates_mode() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("app.js");
    fs::write(&path, "console.log('hello');\n").expect("write");
    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Templates,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Code"));
    assert!(result.outputs[0].templates.is_empty());
    assert!(result.outputs[0].code_metadata.is_some());
}

#[test]
fn code_e2e_json_contains_code_metadata() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("script.py");
    fs::write(&path, "x = 1\n").expect("write");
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
    assert!(json.get("code_metadata").is_some());
    let meta = json.get("code_metadata").unwrap();
    assert_eq!(
        meta.get("script_type").and_then(|v| v.as_str()),
        Some("python")
    );
    assert!(meta.get("byte_count").is_some());
    assert!(meta.get("line_count").is_some());
    assert!(meta.get("imports").is_none());
    assert!(meta.get("functions").is_none());
}

#[test]
fn code_e2e_rust_fixture_structure_sketch() {
    let path = format!("{}/tests/fixtures/sample.rs", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    let meta = result.outputs[0]
        .code_metadata
        .as_ref()
        .expect("code_metadata");
    assert_eq!(meta.script_type, "rust");
    assert!(
        meta.imports.iter().any(|i| i.contains("std::fs::File")),
        "imports: {:?}",
        meta.imports
    );
    assert!(
        meta.functions.iter().any(|f| f.name == "open_file"),
        "functions: {:?}",
        meta.functions
    );
    assert!(
        meta.types.iter().any(|t| t.name == "Lookup"),
        "types: {:?}",
        meta.types
    );
    assert!(result.outputs[0].templates.is_empty());
}

#[test]
fn code_e2e_python_fixture_structure_sketch() {
    let path = format!("{}/tests/fixtures/sample.py", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    let meta = result.outputs[0]
        .code_metadata
        .as_ref()
        .expect("code_metadata");
    assert_eq!(meta.script_type, "python");
    assert!(
        meta.imports.iter().any(|i| i.contains("pathlib")),
        "imports: {:?}",
        meta.imports
    );
    assert!(
        meta.types.iter().any(|t| t.name == "Greeter"),
        "types: {:?}",
        meta.types
    );
    assert!(
        meta.functions.iter().any(|f| f.name == "load_home"),
        "functions: {:?}",
        meta.functions
    );
}

#[test]
fn code_e2e_real_crate_source_has_structure() {
    let path = format!(
        "{}/src/results/metadata/code.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    let meta = result.outputs[0]
        .code_metadata
        .as_ref()
        .expect("code_metadata");
    assert_eq!(meta.script_type, "rust");
    assert!(
        meta.types.iter().any(|t| t.name == "CodeMetadata"),
        "types: {:?}",
        meta.types
    );
    assert!(
        meta.functions
            .iter()
            .any(|f| f.name == "minimal_fallback" || f.name == "default"),
        "functions: {:?}",
        meta.functions
    );
}
