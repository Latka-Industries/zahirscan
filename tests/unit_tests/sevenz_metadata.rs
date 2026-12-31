//! Unit tests for 7z archive metadata: detection, header-only listing, encryption skip.

use crate::get_test_config;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use zahirscan::parsers::container::sevenz::extract_sevenz_metadata;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::SevenZipMetadata;
use zahirscan::utils::filetypes::detect_file_type;

fn get_test_stats(path: &str, byte_count: usize) -> ParseResult {
    ParseResult {
        file_path: path.to_string(),
        file_type: FileType::SevenZip,
        line_count: 0,
        byte_count,
        token_count: 0,
        duration: Duration::ZERO,
        is_binary: true,
        ..Default::default()
    }
}

fn write_sample_tree(dir: &Path) -> PathBuf {
    let src = dir.join("src");
    fs::create_dir(&src).expect("src dir");
    fs::write(src.join("hello.txt"), b"hello 7z\n").expect("hello");
    fs::write(src.join("data.json"), b"{\"a\":1}\n").expect("json");
    src
}

fn compress_tree(src: &Path, dest: &Path) {
    sevenz_rust2::compress_to_path(src, dest).expect("compress 7z");
}

fn extract_from_path(path: &Path) -> SevenZipMetadata {
    let bytes = fs::read(path).expect("read 7z");
    let stats = get_test_stats(path.to_str().unwrap(), bytes.len());
    extract_sevenz_metadata(&bytes, &stats, &get_test_config()).expect("extract")
}

#[test]
fn detect_7z_extension_even_when_path_missing() {
    assert_eq!(detect_file_type("bundle.7z"), FileType::SevenZip);
    assert_eq!(detect_file_type("BUNDLE.7Z"), FileType::SevenZip);
    assert_ne!(detect_file_type("bundle.7z"), FileType::Archive);
}

#[test]
fn detect_7z_magic_when_extension_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let src = write_sample_tree(dir.path());
    let archive = dir.path().join("payload.bin");
    compress_tree(&src, &archive);
    assert_eq!(
        detect_file_type(archive.to_str().unwrap()),
        FileType::SevenZip
    );
}

#[test]
fn extract_lists_header_entries_and_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let src = write_sample_tree(dir.path());
    let archive = dir.path().join("sample.7z");
    compress_tree(&src, &archive);
    let meta = extract_from_path(&archive);

    assert_eq!(
        meta.file_size,
        Some(fs::metadata(&archive).unwrap().len() as usize)
    );
    assert_eq!(meta.file_count, Some(2));
    assert_eq!(meta.encrypted, Some(false));
    assert!(meta.truncated.is_none());
    let entries = meta.entries.expect("entries");
    let mut paths: Vec<_> = entries.iter().map(|e| e.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["data.json", "hello.txt"]);
    let hello = entries.iter().find(|e| e.path == "hello.txt").unwrap();
    assert_eq!(hello.uncompressed_size, Some(9));
    assert_eq!(hello.detected_type.as_deref(), Some("Text"));
    assert_eq!(meta.total_uncompressed, Some(9 + 8));
    let counts = meta.entry_type_counts.expect("counts");
    assert_eq!(counts.get("Text"), Some(&1));
    assert_eq!(counts.get("JSON"), Some(&1));
}

#[test]
fn encrypted_header_skips_listing_without_hard_fail() {
    let dir = tempfile::tempdir().unwrap();
    let src = write_sample_tree(dir.path());
    let archive = dir.path().join("secret.7z");
    sevenz_rust2::compress_to_path_encrypted(&src, &archive, "secret".into()).expect("encrypt 7z");
    let bytes = fs::read(&archive).unwrap();
    let stats = get_test_stats(archive.to_str().unwrap(), bytes.len());
    let meta = extract_sevenz_metadata(&bytes, &stats, &get_test_config())
        .expect("encrypted archives should not hard-fail");
    assert_eq!(meta.encrypted, Some(true));
    assert!(
        meta.note
            .as_deref()
            .is_some_and(|n| n.contains("encrypted")),
        "note: {:?}",
        meta.note
    );
    if meta.entries.as_ref().is_none_or(Vec::is_empty) {
        assert!(meta.file_count.is_none() || meta.file_count == Some(0));
    }
}

#[test]
fn missing_signature_is_error() {
    let stats = get_test_stats("bad.7z", 4);
    assert!(extract_sevenz_metadata(b"nope", &stats, &get_test_config()).is_err());
}

#[test]
fn sevenz_templates_are_empty() {
    let stats = get_test_stats("sample.7z", 8);
    let mining = zahirscan::parsers::container::sevenz::extract_sevenz_templates(
        b"7z\xbc\xaf'\x1c",
        &stats,
        &get_test_config(),
    )
    .unwrap();
    assert!(mining.templates.is_empty());
}

#[test]
fn minimal_fallback_sevenz_metadata_has_file_size() {
    let meta = zahirscan::results::create_minimal_fallback::<SevenZipMetadata>(42);
    assert_eq!(meta.file_size, Some(42));
    assert!(meta.entries.is_none());
}
