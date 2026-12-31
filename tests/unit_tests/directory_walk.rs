//! Directory walk expansion, ignore filters, Zarr store roots, and output stems.

use std::fs;
use std::path::PathBuf;

use zahirscan::RuntimeConfig;
use zahirscan::utils::directory_walk::{expand_directory_inputs, output_stems_for_expanded};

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
fn walk_mixed_dir_emits_regular_files() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    write(&root.join("a.txt"), "alpha\n");
    write(&root.join("sub").join("b.json"), "{}\n");
    let config = RuntimeConfig::default();
    let expanded = expand_directory_inputs(&[path_str(root)], &config);
    let paths: Vec<_> = expanded.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(expanded.len(), 2);
    assert!(paths.iter().any(|p| p.ends_with("a.txt")));
    assert!(paths.iter().any(|p| p.ends_with("b.json")));
    assert!(expanded.iter().all(|e| e.from_walk));
}

#[test]
fn walk_honors_ignore_filters_and_hidden_dirs() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    write(&root.join("keep.txt"), "keep\n");
    write(&root.join(".DS_Store"), "junk");
    write(&root.join(".hidden").join("secret.txt"), "nope\n");
    write(&root.join("skip.swp"), "swap");
    let config = RuntimeConfig::default();
    let expanded = expand_directory_inputs(&[path_str(root)], &config);
    assert_eq!(expanded.len(), 1);
    assert!(expanded[0].path.ends_with("keep.txt"));
}

#[test]
fn zarr_store_root_is_not_walked() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    let store = root.join("cube.zarr");
    write(&store.join(".zgroup"), r#"{"zarr_format":2}"#);
    write(&store.join("field").join("0"), "chunk");
    write(&root.join("notes.txt"), "hi\n");
    let config = RuntimeConfig::default();

    let as_store = expand_directory_inputs(&[path_str(&store)], &config);
    assert_eq!(as_store.len(), 1);
    assert!(as_store[0].path.ends_with("cube.zarr"));
    assert!(!as_store[0].from_walk);

    let walked = expand_directory_inputs(&[path_str(root)], &config);
    let paths: Vec<_> = walked.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(walked.len(), 2);
    assert!(paths.iter().any(|p| p.ends_with("cube.zarr")));
    assert!(paths.iter().any(|p| p.ends_with("notes.txt")));
    assert!(!paths.iter().any(|p| p.contains("field")));
}

#[test]
fn nested_basename_collision_uses_path_derived_stems() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path();
    write(&root.join("c1").join("same.txt"), "one\n");
    write(&root.join("c2").join("same.txt"), "two\n");
    let config = RuntimeConfig::default();
    let expanded = expand_directory_inputs(&[path_str(root)], &config);
    let stems = output_stems_for_expanded(&expanded);
    let values: Vec<_> = stems.values().cloned().collect();
    assert!(values.iter().any(|s| s == "c1__same.txt"));
    assert!(values.iter().any(|s| s == "c2__same.txt"));
}

#[test]
fn explicit_files_keep_basename_stems() {
    let tmp = tempfile::tempdir().expect("temp");
    let a = tmp.path().join("c1").join("same.txt");
    let b = tmp.path().join("c2").join("same.txt");
    write(&a, "one\n");
    write(&b, "two\n");
    let config = RuntimeConfig::default();
    let expanded = expand_directory_inputs(&[path_str(&a), path_str(&b)], &config);
    assert!(expanded.iter().all(|e| !e.from_walk));
    let stems = output_stems_for_expanded(&expanded);
    assert!(stems.values().all(|s| s == "same.txt"));
}

#[test]
fn explicit_file_input_is_unchanged() {
    let tmp = tempfile::tempdir().expect("temp");
    let file = tmp.path().join("solo.txt");
    write(&file, "solo\n");
    let config = RuntimeConfig::default();
    let expanded = expand_directory_inputs(&[path_str(&file)], &config);
    assert_eq!(expanded.len(), 1);
    assert_eq!(expanded[0].path, path_str(&file));
    assert!(!expanded[0].from_walk);
}
