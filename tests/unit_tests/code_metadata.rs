//! Unit tests for code/script metadata: detect_file_type fallback and extract_code_metadata

use crate::get_test_config;
use std::fs::File;
use std::time::Duration;
use tempfile::TempDir;
use zahirscan::parsers::code::extract_code_metadata;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::utils::filetypes::detect_file_type;

fn get_test_stats(file_path: &str, byte_count: usize, line_count: usize) -> ParseResult {
    ParseResult {
        file_path: file_path.to_string(),
        file_type: FileType::Code,
        line_count,
        byte_count,
        token_count: byte_count / 4,
        duration: Duration::ZERO,
        is_binary: false,
        ..Default::default()
    }
}

#[test]
fn detect_file_type_known_types_stay_known() {
    // Our FILE_EXTENSION_MAP first — never hit linguist
    assert_eq!(detect_file_type("foo.txt"), FileType::Text);
    assert_eq!(detect_file_type("foo.zip"), FileType::Zip);
    assert_eq!(detect_file_type("foo.sqlite3"), FileType::Sqlite);
    assert_eq!(detect_file_type("data.json"), FileType::Json);
    assert_eq!(detect_file_type("readme.md"), FileType::Markdown);
    assert_eq!(detect_file_type("track.aif"), FileType::Audio);
    assert_eq!(detect_file_type("track.aiff"), FileType::Audio);
    assert_eq!(detect_file_type("track.aifc"), FileType::Audio);
}

#[test]
fn detect_file_type_unknown_then_linguist_code() {
    // Unknown to our map → linguist fallback (extension/filename; file must exist) → Code if recognized.
    let dir = TempDir::new().unwrap();
    for (name, content) in [
        ("script.py", b"print(1)\n" as &[u8]),
        ("main.rs", b"fn main() {}\n"),
        ("app.js", b"console.log(1)\n"),
        ("run.sh", b"echo hi\n"),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        let path_str = path.to_str().unwrap();
        assert_eq!(detect_file_type(path_str), FileType::Code, "{}", name);
    }
}

#[test]
fn detect_file_type_unknown_stays_unknown() {
    // Unknown to our map and linguist returns empty or path doesn't exist
    assert_eq!(detect_file_type("file.xyz"), FileType::Unknown);
    assert_eq!(detect_file_type("data.unknown"), FileType::Unknown);
}

#[test]
fn extract_code_metadata_script_type_from_path() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("main.rs");
    let content = b"fn main() {}\n";
    std::fs::write(&path, content).unwrap();

    let file = File::open(&path).unwrap();
    let mmap = unsafe { memmap2::Mmap::map(&file).unwrap() };
    let path_str = path.to_str().unwrap();
    let stats = get_test_stats(path_str, content.len(), 1);
    let config = get_test_config();

    let meta = extract_code_metadata(&mmap, &stats, &config).unwrap();
    assert_eq!(meta.script_type, "rust");
    assert_eq!(meta.byte_count, content.len());
    assert_eq!(meta.line_count, 1);
}

#[test]
fn extract_code_metadata_shebang_override() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("script.py");
    let content = b"#!/usr/bin/env python3\nprint(42)\n";
    std::fs::write(&path, content).unwrap();

    let file = File::open(&path).unwrap();
    let mmap = unsafe { memmap2::Mmap::map(&file).unwrap() };
    let path_str = path.to_str().unwrap();
    let stats = get_test_stats(path_str, content.len(), 2);
    let config = get_test_config();

    let meta = extract_code_metadata(&mmap, &stats, &config).unwrap();
    assert_eq!(meta.script_type, "python");
    assert_eq!(meta.byte_count, content.len());
    assert_eq!(meta.line_count, 2);
}

fn extract_from_temp(name: &str, content: &str) -> zahirscan::results::CodeMetadata {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    let file = File::open(&path).unwrap();
    let mmap = unsafe { memmap2::Mmap::map(&file).unwrap() };
    let path_str = path.to_str().unwrap();
    let stats = get_test_stats(path_str, content.len(), content.lines().count());
    let config = get_test_config();
    extract_code_metadata(&mmap, &stats, &config).unwrap()
}

#[test]
fn extract_code_structure_rust_imports_types_functions_comments() {
    let content = "\
//! File-level rustdoc excerpt.
use std::fs::File;

/// Opens a path.
pub fn open_file(path: &str) -> File {
    File::open(path).unwrap()
}

pub struct Config {
    pub name: String,
}

pub enum Mode {
    Fast,
    Full,
}
";
    let meta = extract_from_temp("lib.rs", content);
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
        meta.types
            .iter()
            .any(|t| t.name == "Config" && t.kind.as_deref() == Some("struct")),
        "types: {:?}",
        meta.types
    );
    assert!(
        meta.types
            .iter()
            .any(|t| t.name == "Mode" && t.kind.as_deref() == Some("enum")),
        "types: {:?}",
        meta.types
    );
    assert!(
        meta.comments
            .iter()
            .any(|c| c.contains("File-level rustdoc")),
        "comments: {:?}",
        meta.comments
    );
}

#[test]
fn extract_code_structure_python_imports_class_functions_docstring() {
    let content = "\
\"\"\"Module docstring for the sketch.\"\"\"

import os
from pathlib import Path

class Greeter:
    def greet(self, name):
        return name

def load_home():
    return Path(os.getcwd())
";
    let meta = extract_from_temp("app.py", content);
    assert_eq!(meta.script_type, "python");
    assert!(
        meta.imports.iter().any(|i| i.contains("import os")),
        "imports: {:?}",
        meta.imports
    );
    assert!(
        meta.imports
            .iter()
            .any(|i| i.contains("from pathlib import Path")),
        "imports: {:?}",
        meta.imports
    );
    assert!(
        meta.types
            .iter()
            .any(|t| t.name == "Greeter" && t.kind.as_deref() == Some("class")),
        "types: {:?}",
        meta.types
    );
    let names: Vec<_> = meta.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"greet"), "functions: {names:?}");
    assert!(names.contains(&"load_home"), "functions: {names:?}");
    assert!(
        meta.comments.iter().any(|c| c.contains("Module docstring")),
        "comments: {:?}",
        meta.comments
    );
}

#[test]
fn extract_code_structure_javascript_require_and_function() {
    let content = "\
'use strict';
const spawnSync = require('child_process').spawnSync;

function run() {
  return spawnSync;
}
";
    let meta = extract_from_temp("run.js", content);
    assert_eq!(meta.script_type, "javascript");
    assert!(
        meta.imports.iter().any(|i| i.contains("child_process")),
        "imports: {:?}",
        meta.imports
    );
    assert!(
        meta.functions.iter().any(|f| f.name == "run"),
        "functions: {:?}",
        meta.functions
    );
}

#[test]
fn code_metadata_omits_empty_sketch_fields_in_json() {
    let meta = extract_from_temp("emptyish.py", "x = 1\n");
    let json = serde_json::to_value(&meta).unwrap();
    assert!(json.get("imports").is_none());
    assert!(json.get("functions").is_none());
    assert!(json.get("types").is_none());
    assert!(json.get("comments").is_none());
    assert!(json.get("sketch_truncated").is_none());
    assert_eq!(
        json.get("script_type").and_then(|v| v.as_str()),
        Some("python")
    );
}

#[test]
fn code_metadata_deserializes_legacy_json_without_sketch_fields() {
    let json = r#"{
        "script_type": "rust",
        "byte_count": 12,
        "line_count": 1,
        "line_ending": "lf"
    }"#;
    let meta: zahirscan::results::CodeMetadata = serde_json::from_str(json).unwrap();
    assert_eq!(meta.script_type, "rust");
    assert!(meta.imports.is_empty());
    assert!(meta.functions.is_empty());
    assert!(meta.types.is_empty());
    assert!(meta.comments.is_empty());
    assert!(!meta.sketch_truncated);
}

#[test]
fn extract_code_structure_caps_function_list() {
    let mut content = String::new();
    for i in 0..40 {
        content.push_str(&format!("def f{i}():\n    pass\n"));
    }
    let meta = extract_from_temp("many.py", &content);
    assert_eq!(meta.functions.len(), 32);
    assert!(meta.sketch_truncated);
}

#[test]
fn minimal_fallback_code_metadata_has_empty_sketch() {
    let meta = zahirscan::results::create_minimal_fallback::<zahirscan::results::CodeMetadata>(99);
    assert_eq!(meta.byte_count, 99);
    assert!(meta.imports.is_empty());
    assert!(meta.functions.is_empty());
    assert!(meta.types.is_empty());
    assert!(meta.comments.is_empty());
    assert!(!meta.sketch_truncated);
}
