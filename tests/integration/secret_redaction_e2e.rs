//! End-to-end opt-in secret redaction: default output keeps secrets; `-s` removes them.

use std::fs;
use std::process::Command;

use zahirscan::{OutputMode, OutputSink, RuntimeConfig, extract_zahir};

fn write_secret_log(path: &std::path::Path) {
    fs::write(
        path,
        "login ok password=hunter2 user=alice\nlogin fail password=hunter2 user=bob\n",
    )
    .expect("write log");
}

fn output_json(outputs: &[zahirscan::Output]) -> String {
    serde_json::to_string(&outputs[0]).expect("serialize")
}

#[test]
fn default_output_keeps_fake_password() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let result = extract_zahir(
        path.to_str().expect("utf-8"),
        OutputMode::Templates,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract");
    let json = output_json(&result.outputs);
    assert!(
        json.contains("password=hunter2"),
        "default output should keep the fake secret: {json}"
    );
}

#[test]
fn redact_secrets_flag_removes_fake_password() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let mut config = RuntimeConfig::new();
    config.flags.redact_secrets = true;
    let result = extract_zahir(
        path.to_str().expect("utf-8"),
        OutputMode::Templates,
        Some(&config),
        None,
        &OutputSink::Collect,
    )
    .expect("extract");
    let json = output_json(&result.outputs);
    assert!(
        !json.contains("hunter2"),
        "redact_secrets should remove hunter2: {json}"
    );
    assert!(
        json.contains("[REDACTED]"),
        "redact_secrets should insert marker: {json}"
    );
}

#[test]
fn redact_secrets_false_matches_default_json() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let path_str = path.to_str().expect("utf-8");
    let default = extract_zahir(
        path_str,
        OutputMode::Templates,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("default");
    let mut config = RuntimeConfig::new();
    config.flags.redact_secrets = false;
    let explicit = extract_zahir(
        path_str,
        OutputMode::Templates,
        Some(&config),
        None,
        &OutputSink::Collect,
    )
    .expect("explicit false");
    assert_eq!(
        output_json(&default.outputs),
        output_json(&explicit.outputs)
    );
}

#[test]
fn path_redact_still_only_rewrites_source() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let mut config = RuntimeConfig::new();
    config.flags.redact_paths = true;
    let result = extract_zahir(
        path.to_str().expect("utf-8"),
        OutputMode::Templates,
        Some(&config),
        None,
        &OutputSink::Collect,
    )
    .expect("extract");
    let out = &result.outputs[0];
    assert_eq!(out.source.as_deref(), Some("***/auth.log"));
    let json = output_json(&result.outputs);
    assert!(
        json.contains("password=hunter2"),
        "-r must not redact template secrets: {json}"
    );
}

#[test]
fn cli_redact_secrets_and_path_redact_combine() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let out = tmp.path().join("out");
    let bin = env!("CARGO_BIN_EXE_zahirscan");
    let status = Command::new(bin)
        .arg("-i")
        .arg(&path)
        .arg("-o")
        .arg(&out)
        .arg("-r")
        .arg("-s")
        .status()
        .expect("run zahirscan");
    assert!(status.success());
    let json = fs::read_to_string(out.join("auth.log.zahirscan.out")).expect("read out");
    assert!(json.contains("***/auth.log"), "{json}");
    assert!(!json.contains("hunter2"), "{json}");
    assert!(json.contains("[REDACTED]"), "{json}");
}

#[test]
fn cli_default_still_contains_fake_password() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("auth.log");
    write_secret_log(&path);
    let out = tmp.path().join("out");
    let bin = env!("CARGO_BIN_EXE_zahirscan");
    let status = Command::new(bin)
        .arg("-i")
        .arg(&path)
        .arg("-o")
        .arg(&out)
        .status()
        .expect("run zahirscan");
    assert!(status.success());
    let json = fs::read_to_string(out.join("auth.log.zahirscan.out")).expect("read out");
    assert!(
        json.contains("password=hunter2"),
        "CLI default should keep fake secret: {json}"
    );
}

#[test]
fn full_mode_redacts_eml_emails_when_opted_in() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("mail.eml");
    fs::write(
        &path,
        "From: Alice <alice@example.com>\nTo: Bob <bob@example.com>\nSubject: hi\n\nbody\n",
    )
    .expect("write eml");
    let path_str = path.to_str().expect("utf-8");

    let default = extract_zahir(path_str, OutputMode::Full, None, None, &OutputSink::Collect)
        .expect("default eml");
    let default_json = output_json(&default.outputs);
    assert!(
        default_json.contains("alice@example.com"),
        "default EML output should keep emails: {default_json}"
    );

    let mut config = RuntimeConfig::new();
    config.flags.redact_secrets = true;
    let redacted = extract_zahir(
        path_str,
        OutputMode::Full,
        Some(&config),
        None,
        &OutputSink::Collect,
    )
    .expect("redacted eml");
    let redacted_json = output_json(&redacted.outputs);
    assert!(
        !redacted_json.contains("alice@example.com"),
        "opt-in should redact EML from: {redacted_json}"
    );
    assert!(
        !redacted_json.contains("bob@example.com"),
        "opt-in should redact EML to: {redacted_json}"
    );
}
