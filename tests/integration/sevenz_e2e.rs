//! End-to-end integration tests for 7z archive metadata.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn sevenz_e2e_lists_entries_and_skips_templates() {
    let dir = tempfile::tempdir().expect("temp dir");
    let src = dir.path().join("src");
    fs::create_dir(&src).expect("src");
    fs::write(src.join("readme.txt"), b"archive body\n").expect("write");
    let archive = dir.path().join("sample.7z");
    sevenz_rust2::compress_to_path(&src, &archive).expect("compress");

    let path_str = archive.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("SevenZip"));
    let meta = result.outputs[0]
        .sevenz_metadata
        .as_ref()
        .expect("sevenz_metadata");
    assert_eq!(meta.file_count, Some(1));
    let entries = meta.entries.as_ref().expect("entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "readme.txt");
    assert_eq!(entries[0].uncompressed_size, Some(13));
    assert!(
        result.outputs[0].templates.is_empty(),
        "7z archives are metadata-only"
    );
    assert!(result.outputs[0].archive_metadata.is_none());
    assert!(result.outputs[0].zip_metadata.is_none());
}
