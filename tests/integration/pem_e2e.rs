//! End-to-end integration tests for PEM / certificate metadata.

use zahirscan::{OutputMode, OutputSink, extract_zahir};

#[test]
fn pem_e2e_reports_certificate_inventory_and_skips_templates() {
    let path = format!("{}/tests/fixtures/sample.pem", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs.len(), 1);
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Pem"));
    let meta = result.outputs[0]
        .pem_metadata
        .as_ref()
        .expect("pem_metadata");
    assert_eq!(meta.block_count, Some(1));
    let cert = &meta.blocks.as_ref().expect("blocks")[0];
    assert_eq!(cert.label, "CERTIFICATE");
    assert!(
        cert.subject
            .as_deref()
            .is_some_and(|s| s.contains("zahirscan-test.example"))
    );
    assert!(
        result.outputs[0].templates.is_empty(),
        "PEM files are metadata-only"
    );
}

#[test]
fn der_cer_e2e_reports_certificate_inventory() {
    let path = format!("{}/tests/fixtures/sample.cer", env!("CARGO_MANIFEST_DIR"));
    let result = extract_zahir::<&str>(
        path.as_str(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");
    assert_eq!(result.outputs[0].file_type.as_deref(), Some("Pem"));
    let meta = result.outputs[0]
        .pem_metadata
        .as_ref()
        .expect("pem_metadata");
    assert_eq!(meta.block_count, Some(1));
    assert!(result.outputs[0].templates.is_empty());
}
