//! End-to-end integration tests for EML email metadata.

use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn eml_e2e_reports_headers_attachments_and_skips_templates() {
    let path = format!("{}/tests/fixtures/sample.eml", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Eml"));
    let meta = result.outputs[0]
        .eml_metadata
        .as_ref()
        .expect("eml_metadata");
    assert_eq!(meta.subject.as_deref(), Some("ZahirScan test message"));
    assert_eq!(meta.attachment_count, Some(1));
    assert_eq!(
        meta.attachments.as_ref().expect("attachments")[0]
            .filename
            .as_deref(),
        Some("notes.txt")
    );
    assert!(
        result.outputs[0].templates.is_empty(),
        "EML files are metadata-only"
    );
}
