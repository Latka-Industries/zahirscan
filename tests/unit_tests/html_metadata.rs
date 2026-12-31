//! Unit tests for HTML metadata: counts, joined title/heading/link text, and sketch caps.

use crate::get_test_config;
use std::time::Duration;
use zahirscan::parsers::structured::extract_html_metadata;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::HtmlMetadata;

fn get_test_stats(byte_count: usize) -> ParseResult {
    ParseResult {
        file_path: "page.html".to_string(),
        file_type: FileType::Html,
        line_count: 0,
        byte_count,
        token_count: byte_count / 4,
        duration: Duration::ZERO,
        is_binary: false,
        ..Default::default()
    }
}

fn extract(html: &str) -> HtmlMetadata {
    let stats = get_test_stats(html.len());
    let config = get_test_config();
    extract_html_metadata(html.as_bytes(), &stats, &config).unwrap()
}

#[test]
fn extract_html_title_joins_text_and_collapses_whitespace() {
    let meta = extract("<html><head><title>  ZahirScan   sample\npage  </title></head></html>");
    assert_eq!(meta.title.as_deref(), Some("ZahirScan sample page"));
}

#[test]
fn extract_html_headings_and_links_keep_counts_and_add_sketch() {
    let html = "\
<html lang=\"en\">
<head><title>Doc</title></head>
<body>
  <h1>Welcome to <strong>ZahirScan</strong></h1>
  <h2>Links</h2>
  <p>See <a href=\"https://ublx.dev/zahirscan/\">ZahirScan <em>docs</em></a> and <a href=\"/local\">local page</a>.</p>
</body>
</html>";
    let meta = extract(html);
    assert_eq!(meta.title.as_deref(), Some("Doc"));
    assert_eq!(meta.heading_count, Some(2));
    assert_eq!(meta.h1_count, Some(1));
    assert_eq!(meta.h2_count, Some(1));
    assert_eq!(meta.link_count, Some(2));
    assert_eq!(
        meta.headings,
        vec![
            zahirscan::results::HtmlHeading {
                level: 1,
                text: "Welcome to ZahirScan".to_string(),
            },
            zahirscan::results::HtmlHeading {
                level: 2,
                text: "Links".to_string(),
            },
        ]
    );
    assert_eq!(meta.links.len(), 2);
    assert_eq!(
        meta.links[0].href.as_deref(),
        Some("https://ublx.dev/zahirscan/")
    );
    assert_eq!(meta.links[0].text, "ZahirScan docs");
    assert_eq!(meta.links[1].href.as_deref(), Some("/local"));
    assert_eq!(meta.links[1].text, "local page");
    assert!(!meta.sketch_truncated);
}

#[test]
fn html_metadata_omits_empty_sketch_fields_in_json() {
    let meta = extract("<html><body><p>No headings or links.</p></body></html>");
    let json = serde_json::to_value(&meta).unwrap();
    assert!(json.get("headings").is_none());
    assert!(json.get("links").is_none());
    assert!(json.get("sketch_truncated").is_none());
    assert_eq!(json.get("heading_count").and_then(|v| v.as_u64()), Some(0));
    assert_eq!(json.get("link_count").and_then(|v| v.as_u64()), Some(0));
}

#[test]
fn html_metadata_deserializes_legacy_json_without_sketch_fields() {
    let json = r#"{
        "file_size": 12,
        "title": "Old",
        "meta_description": null,
        "link_count": 1,
        "script_count": 0,
        "style_count": 0,
        "heading_count": 1
    }"#;
    let meta: HtmlMetadata = serde_json::from_str(json).unwrap();
    assert_eq!(meta.title.as_deref(), Some("Old"));
    assert!(meta.headings.is_empty());
    assert!(meta.links.is_empty());
    assert!(!meta.sketch_truncated);
}

#[test]
fn extract_html_structure_caps_heading_and_link_lists() {
    let mut html = String::from("<html><body>");
    for i in 0..40 {
        html.push_str(&format!("<h2>Heading {i}</h2>"));
    }
    for i in 0..80 {
        html.push_str(&format!("<a href=\"/p{i}\">Link {i}</a>"));
    }
    html.push_str("</body></html>");
    let meta = extract(&html);
    assert_eq!(meta.heading_count, Some(40));
    assert_eq!(meta.link_count, Some(80));
    assert_eq!(meta.headings.len(), 32);
    assert_eq!(meta.links.len(), 64);
    assert!(meta.sketch_truncated);
    let json = serde_json::to_value(&meta).unwrap();
    assert_eq!(
        json.get("sketch_truncated").and_then(|v| v.as_bool()),
        Some(true)
    );
}

#[test]
fn minimal_fallback_html_metadata_has_empty_sketch() {
    let meta = zahirscan::results::create_minimal_fallback::<HtmlMetadata>(99);
    assert_eq!(meta.file_size, Some(99));
    assert!(meta.headings.is_empty());
    assert!(meta.links.is_empty());
    assert!(!meta.sketch_truncated);
}
