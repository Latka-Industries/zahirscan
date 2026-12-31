//! End-to-end directory walk: mixed tree, ignore filters, Zarr store, output-name collisions.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use zahirscan::{OutputMode, OutputSink, extract_zahir};

fn write(path: &PathBuf, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir");
    }
    fs::write(path, contents).expect("write");
}

fn path_str(p: &std::path::Path) -> String {
    p.to_str().expect("utf-8").to_string()
}

#[test]
fn extract_zahir_walks_mixed_directory() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    write(&root.join("notes.txt"), "hello world\n");
    write(&root.join("data.json"), "{\"a\":1}\n");
    let result = extract_zahir(
        path_str(root),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("walk mixed dir");
    assert_eq!(result.outputs.len(), 2);
}

#[test]
fn extract_zahir_walk_skips_ignored_files() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    write(&root.join("keep.txt"), "keep me\n");
    write(&root.join(".DS_Store"), "junk");
    write(&root.join(".secret").join("hidden.txt"), "no\n");
    let result = extract_zahir(
        path_str(root),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("walk with ignores");
    assert_eq!(result.outputs.len(), 1);
}

#[test]
fn extract_zahir_zarr_inside_walk_is_one_store() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    let store = root.join("cube.zarr");
    write(&store.join(".zgroup"), r#"{"zarr_format":2}"#);
    write(&store.join("0"), "chunk-bytes");
    write(&root.join("readme.txt"), "beside the store\n");
    let result = extract_zahir(
        path_str(root),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("walk with zarr");
    assert_eq!(result.outputs.len(), 2);
    let types: Vec<_> = result
        .outputs
        .iter()
        .filter_map(|o| o.file_type.as_deref())
        .collect();
    assert!(types.contains(&"Zarr"), "types: {types:?}");
    assert!(types.contains(&"Text"), "types: {types:?}");
}

#[test]
fn cli_walk_collision_writes_path_derived_output_names() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path().join("tree");
    write(&root.join("c1").join("same.txt"), "one\n");
    write(&root.join("c2").join("same.txt"), "two\n");
    let out = tmp.path().join("out");
    let bin = env!("CARGO_BIN_EXE_zahirscan");
    let status = Command::new(bin)
        .arg("-i")
        .arg(&root)
        .arg("-o")
        .arg(&out)
        .status()
        .expect("run zahirscan");
    assert!(status.success(), "directory walk should succeed");
    assert!(out.join("c1__same.txt.zahirscan.out").is_file());
    assert!(out.join("c2__same.txt.zahirscan.out").is_file());
    assert!(!out.join("same.txt.zahirscan.out").is_file());
}

#[test]
fn cli_explicit_files_keep_basename_output_names() {
    let tmp = tempfile::tempdir().expect("temp");
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    write(&a, "a\n");
    write(&b, "b\n");
    let out = tmp.path().join("out");
    let bin = env!("CARGO_BIN_EXE_zahirscan");
    let status = Command::new(bin)
        .arg("-i")
        .arg(&a)
        .arg("-i")
        .arg(&b)
        .arg("-o")
        .arg(&out)
        .status()
        .expect("run zahirscan");
    assert!(status.success());
    assert!(out.join("a.txt.zahirscan.out").is_file());
    assert!(out.join("b.txt.zahirscan.out").is_file());
}
