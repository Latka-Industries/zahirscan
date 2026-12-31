//! Unit tests for EML email metadata: detection, headers, attachments, body sketch.

use std::fs;
use std::time::Duration;
use zahirscan::parsers::structured::{extract_eml_metadata, extract_eml_templates};
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::EmlMetadata;
use zahirscan::utils::filetypes::detect_file_type;

const SAMPLE_EML: &str = include_str!("../fixtures/sample.eml");
const ATTACHMENT_PAYLOAD: &str = "Hello attachment";
const LONG_BODY_TAIL: &str = "UNIQUE-LONG-BODY-TAIL-SHOULD-NOT-APPEAR-IN-PREVIEW";

fn get_test_stats(path: &str, byte_count: usize) -> ParseResult {
    ParseResult {
        file_path: path.to_string(),
        file_type: FileType::Eml,
        line_count: 0,
        byte_count,
        token_count: byte_count / 4,
        duration: Duration::ZERO,
        is_binary: false,
        ..Default::default()
    }
}

fn extract_from_bytes(path: &str, bytes: &[u8]) -> EmlMetadata {
    let stats = get_test_stats(path, bytes.len());
    extract_eml_metadata(bytes, &stats).expect("extract")
}

#[test]
fn detect_eml_extension_even_when_path_missing() {
    assert_eq!(detect_file_type("message.eml"), FileType::Eml);
    assert_eq!(detect_file_type("MESSAGE.EML"), FileType::Eml);
    assert_eq!(detect_file_type("missing-mail.eml"), FileType::Eml);
}

#[test]
fn detect_eml_on_disk_is_eml_not_code() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("on_disk.eml");
    std::fs::write(&path, SAMPLE_EML).expect("write");
    assert_eq!(detect_file_type(path.to_str().unwrap()), FileType::Eml);
}

#[test]
fn extract_headers_attachment_and_body_preview() {
    let meta = extract_from_bytes("sample.eml", SAMPLE_EML.as_bytes());
    assert_eq!(meta.file_size, Some(SAMPLE_EML.len()));
    assert_eq!(
        meta.from.as_deref(),
        Some("Alice Example <alice@example.com>")
    );
    assert_eq!(meta.to.as_deref(), Some("Bob Example <bob@example.com>"));
    assert_eq!(
        meta.cc.as_deref(),
        Some("Carol Example <carol@example.com>")
    );
    assert_eq!(meta.subject.as_deref(), Some("ZahirScan test message"));
    assert!(
        meta.date
            .as_deref()
            .is_some_and(|d| d.contains("30 Dec 2026")),
        "{:?}",
        meta.date
    );
    assert_eq!(
        meta.message_id.as_deref(),
        Some("<thi-960-test@example.com>")
    );
    assert_eq!(meta.content_type.as_deref(), Some("multipart/mixed"));
    assert_eq!(meta.attachment_count, Some(1));
    let attachments = meta.attachments.as_ref().expect("attachments");
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].filename.as_deref(), Some("notes.txt"));
    assert_eq!(attachments[0].content_type.as_deref(), Some("text/plain"));
    assert_eq!(attachments[0].size_hint, Some(ATTACHMENT_PAYLOAD.len()));
    let preview = meta.body_preview.as_deref().expect("body_preview");
    assert!(
        preview.contains("Hello from ZahirScan fixture"),
        "{preview}"
    );
    assert!(
        !preview.contains(ATTACHMENT_PAYLOAD),
        "attachment body leaked into preview: {preview}"
    );
}

#[test]
fn metadata_json_omits_attachment_bytes_and_full_long_body() {
    let long_body = format!("{} {LONG_BODY_TAIL}", "word ".repeat(80));
    let eml = format!(
        "From: a@example.com\n\
         To: b@example.com\n\
         Subject: long\n\
         MIME-Version: 1.0\n\
         Content-Type: multipart/mixed; boundary=\"b\"\n\
         \n\
         --b\n\
         Content-Type: text/plain; charset=utf-8\n\
         \n\
         {long_body}\n\
         --b\n\
         Content-Type: application/octet-stream; name=\"blob.bin\"\n\
         Content-Disposition: attachment; filename=\"blob.bin\"\n\
         Content-Transfer-Encoding: base64\n\
         \n\
         SGVsbG8gYXR0YWNobWVudA==\n\
         --b--\n"
    );
    let meta = extract_from_bytes("long.eml", eml.as_bytes());
    let preview = meta.body_preview.as_deref().expect("preview");
    assert!(preview.chars().count() <= 240, "{preview}");
    assert!(
        !preview.contains(LONG_BODY_TAIL),
        "preview dumped the long body tail: {preview}"
    );
    let json = serde_json::to_string(&meta).expect("serialize");
    assert!(
        !json.contains(ATTACHMENT_PAYLOAD),
        "metadata leaked attachment bytes: {json}"
    );
    assert!(
        !json.contains("SGVsbG8gYXR0YWNobWVudA=="),
        "metadata leaked encoded attachment bytes: {json}"
    );
    assert!(
        !json.contains(LONG_BODY_TAIL),
        "metadata dumped the full long body: {json}"
    );
}

#[test]
fn empty_or_invalid_eml_reports_file_size_only() {
    let meta = extract_from_bytes("empty.eml", b"");
    assert_eq!(meta.file_size, Some(0));
    assert!(meta.from.is_none());
    assert!(meta.attachments.is_none());
}

#[test]
fn eml_templates_are_empty() {
    let stats = get_test_stats("sample.eml", SAMPLE_EML.len());
    let mining = extract_eml_templates(SAMPLE_EML.as_bytes(), &stats, &crate::get_test_config())
        .expect("templates");
    assert!(mining.templates.is_empty());
}

#[test]
fn minimal_fallback_eml_metadata_has_file_size() {
    let meta = zahirscan::results::create_minimal_fallback::<EmlMetadata>(42);
    assert_eq!(meta.file_size, Some(42));
    assert!(meta.attachments.is_none());
}

#[test]
fn fixture_file_exists() {
    let path = format!("{}/tests/fixtures/sample.eml", env!("CARGO_MANIFEST_DIR"));
    assert!(fs::metadata(&path).expect("eml fixture").len() > 0);
}
