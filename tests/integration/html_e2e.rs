//! End-to-end integration tests for HTML metadata: file on disk → extract_zahir → Output/JSON.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn html_e2e_fixture_structure_sketch() {
    let path = format!("{}/tests/fixtures/sample.html", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Html"));
    let meta = result.outputs[0]
        .html_metadata
        .as_ref()
        .expect("html_metadata");
    assert_eq!(meta.title.as_deref(), Some("ZahirScan sample page"));
    assert_eq!(meta.heading_count, Some(3));
    assert_eq!(meta.link_count, Some(2));
    assert!(
        meta.headings
            .iter()
            .any(|h| h.level == 1 && h.text == "Welcome to ZahirScan"),
        "headings: {:?}",
        meta.headings
    );
    assert!(
        meta.links.iter().any(|l| {
            l.href.as_deref() == Some("https://ublx.dev/zahirscan/") && l.text == "ZahirScan docs"
        }),
        "links: {:?}",
        meta.links
    );
    assert!(
        result.outputs[0].writing_footprint.is_some() || !result.outputs[0].templates.is_empty(),
        "body text should still feed the prose / template path"
    );
}

#[test]
fn html_e2e_json_contains_sketch_and_keeps_counts() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("page.html");
    fs::write(
        &path,
        "<html><head><title>Hi</title></head><body><h1>One</h1><a href=\"/x\">X</a><p>Body copy.</p></body></html>",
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
    let meta = json.get("html_metadata").expect("html_metadata");
    assert_eq!(meta.get("title").and_then(|v| v.as_str()), Some("Hi"));
    assert_eq!(meta.get("heading_count").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(meta.get("link_count").and_then(|v| v.as_u64()), Some(1));
    assert!(meta.get("headings").is_some());
    assert!(meta.get("links").is_some());
    assert!(meta.get("sketch_truncated").is_none());
}

#[test]
fn html_e2e_templates_mode_still_mines_body_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("article.html");
    fs::write(
        &path,
        "<html><body><h1>Title</h1><p>Repeated body sentence.</p><p>Repeated body sentence.</p></body></html>",
    )
    .expect("write");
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
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Html"));
    assert!(result.outputs[0].html_metadata.is_some());
}
