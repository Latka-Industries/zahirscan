//! Unit tests for PEM / certificate metadata: detection, inventory, private-key omission.

use std::fs;
use std::time::Duration;
use zahirscan::parsers::structured::{extract_pem_metadata, extract_pem_templates};
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::PemMetadata;
use zahirscan::utils::filetypes::detect_file_type;

const SAMPLE_PEM: &str = include_str!("../fixtures/sample.pem");
const SAMPLE_DER: &[u8] = include_bytes!("../fixtures/sample.cer");

/// Fake PEM envelope: label only, no real key material.
const FAKE_PRIVATE_KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
NOT-A-REAL-KEY
-----END PRIVATE KEY-----
";

const FAKE_RSA_PRIVATE_KEY_PEM: &str = "\
-----BEGIN RSA PRIVATE KEY-----
FAKE-RSA-BYTES
-----END RSA PRIVATE KEY-----
";

const FAKE_OPENSSH_PRIVATE_KEY_PEM: &str = "\
-----BEGIN OPENSSH PRIVATE KEY-----
FAKE-OPENSSH-BYTES
-----END OPENSSH PRIVATE KEY-----
";

fn get_test_stats(path: &str, byte_count: usize, is_binary: bool) -> ParseResult {
    ParseResult {
        file_path: path.to_string(),
        file_type: FileType::Pem,
        line_count: 0,
        byte_count,
        token_count: if is_binary { 0 } else { byte_count / 4 },
        duration: Duration::ZERO,
        is_binary,
        ..Default::default()
    }
}

fn extract_from_bytes(path: &str, bytes: &[u8]) -> PemMetadata {
    let stats = get_test_stats(path, bytes.len(), std::str::from_utf8(bytes).is_err());
    extract_pem_metadata(bytes, &stats).expect("extract")
}

#[test]
fn detect_pem_extensions_even_when_path_missing() {
    assert_eq!(detect_file_type("cert.pem"), FileType::Pem);
    assert_eq!(detect_file_type("CERT.PEM"), FileType::Pem);
    assert_eq!(detect_file_type("cert.crt"), FileType::Pem);
    assert_eq!(detect_file_type("cert.cer"), FileType::Pem);
}

#[test]
fn extract_certificate_inventory() {
    let meta = extract_from_bytes("sample.pem", SAMPLE_PEM.as_bytes());
    assert_eq!(meta.file_size, Some(SAMPLE_PEM.len()));
    assert_eq!(meta.block_count, Some(1));
    let blocks = meta.blocks.expect("blocks");
    assert_eq!(blocks.len(), 1);
    let cert = &blocks[0];
    assert_eq!(cert.label, "CERTIFICATE");
    assert!(!cert.private_key);
    let subject = cert.subject.as_deref().expect("subject");
    assert!(subject.contains("zahirscan-test.example"), "{subject}");
    let issuer = cert.issuer.as_deref().expect("issuer");
    assert!(issuer.contains("zahirscan-test.example"), "{issuer}");
    assert!(cert.not_before.as_deref().is_some_and(|s| s.contains('T')));
    assert!(cert.not_after.as_deref().is_some_and(|s| s.contains('T')));
    let sans = cert.sans.as_deref().expect("sans");
    assert!(
        sans.iter().any(|s| s == "zahirscan-test.example"),
        "{sans:?}"
    );
    assert!(
        sans.iter().any(|s| s == "www.zahirscan-test.example"),
        "{sans:?}"
    );
}

#[test]
fn extract_der_certificate() {
    let meta = extract_from_bytes("sample.cer", SAMPLE_DER);
    assert_eq!(meta.block_count, Some(1));
    let cert = &meta.blocks.expect("blocks")[0];
    assert_eq!(cert.label, "CERTIFICATE");
    assert!(
        cert.subject
            .as_deref()
            .is_some_and(|s| s.contains("zahirscan-test.example"))
    );
}

#[test]
fn private_key_blocks_omit_key_material() {
    for (pem, label, secret) in [
        (FAKE_PRIVATE_KEY_PEM, "PRIVATE KEY", "NOT-A-REAL-KEY"),
        (
            FAKE_RSA_PRIVATE_KEY_PEM,
            "RSA PRIVATE KEY",
            "FAKE-RSA-BYTES",
        ),
        (
            FAKE_OPENSSH_PRIVATE_KEY_PEM,
            "OPENSSH PRIVATE KEY",
            "FAKE-OPENSSH-BYTES",
        ),
    ] {
        let meta = extract_from_bytes("key.pem", pem.as_bytes());
        assert_eq!(meta.block_count, Some(1), "{label}");
        let block = &meta.blocks.as_ref().expect("blocks")[0];
        assert_eq!(block.label, label);
        assert!(block.private_key, "{label}");
        assert!(block.subject.is_none());
        assert!(block.issuer.is_none());
        let json = serde_json::to_string(&meta).expect("serialize");
        assert!(
            !json.contains(secret),
            "{label} metadata leaked key material: {json}"
        );
    }
}

#[test]
fn mixed_bundle_records_cert_and_private_key_flag() {
    let bundle = format!("{SAMPLE_PEM}\n{FAKE_PRIVATE_KEY_PEM}");
    let meta = extract_from_bytes("bundle.pem", bundle.as_bytes());
    assert_eq!(meta.block_count, Some(2));
    let blocks = meta.blocks.as_ref().expect("blocks");
    assert_eq!(blocks[0].label, "CERTIFICATE");
    assert!(!blocks[0].private_key);
    assert_eq!(blocks[1].label, "PRIVATE KEY");
    assert!(blocks[1].private_key);
    let json = serde_json::to_string(&meta).expect("serialize");
    assert!(!json.contains("NOT-A-REAL-KEY"), "{json}");
}

#[test]
fn empty_or_invalid_pem_reports_zero_blocks() {
    let meta = extract_from_bytes("empty.pem", b"not a certificate");
    assert_eq!(meta.file_size, Some(17));
    assert_eq!(meta.block_count, Some(0));
    assert!(meta.blocks.is_none());
}

#[test]
fn pem_templates_are_empty() {
    let stats = get_test_stats("sample.pem", SAMPLE_PEM.len(), false);
    let mining = extract_pem_templates(SAMPLE_PEM.as_bytes(), &stats, &crate::get_test_config())
        .expect("templates");
    assert!(mining.templates.is_empty());
}

#[test]
fn pem_templates_do_not_mine_private_key_bodies() {
    let stats = get_test_stats("key.pem", FAKE_PRIVATE_KEY_PEM.len(), false);
    let mining = extract_pem_templates(
        FAKE_PRIVATE_KEY_PEM.as_bytes(),
        &stats,
        &crate::get_test_config(),
    )
    .expect("templates");
    assert!(mining.templates.is_empty());
}

#[test]
fn minimal_fallback_pem_metadata_has_file_size() {
    let meta = zahirscan::results::create_minimal_fallback::<PemMetadata>(42);
    assert_eq!(meta.file_size, Some(42));
    assert!(meta.blocks.is_none());
}

#[test]
fn fixture_files_exist() {
    let pem = format!("{}/tests/fixtures/sample.pem", env!("CARGO_MANIFEST_DIR"));
    let der = format!("{}/tests/fixtures/sample.cer", env!("CARGO_MANIFEST_DIR"));
    assert!(fs::metadata(&pem).expect("pem fixture").len() > 0);
    assert!(fs::metadata(&der).expect("cer fixture").len() > 0);
}
