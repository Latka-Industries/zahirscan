//! JSON nested-path templates: collapse stays in `pattern`; nested detail is additive.

use crate::get_test_config;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use zahirscan::parsers::structured::extract_json_templates;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::Template;
use zahirscan::{OutputMode, OutputSink, RuntimeConfig, extract_zahir};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn json_stats(content: &str) -> ParseResult {
    ParseResult {
        file_path: "sample.json".to_string(),
        file_type: FileType::Json,
        line_count: content.lines().count(),
        byte_count: content.len(),
        token_count: content.len() / 4,
        duration: Duration::ZERO,
        is_binary: false,
        ..Default::default()
    }
}

fn mine(content: &str) -> Vec<Template> {
    let stats = json_stats(content);
    let config = get_test_config();
    extract_json_templates(content, &stats, &config)
        .expect("json templates")
        .templates
}

#[test]
fn nested_json_pattern_still_collapses_objects_and_arrays() {
    let content = fs::read_to_string(fixture_path("nested.json")).expect("nested fixture");
    let templates = mine(&content);
    assert_eq!(templates.len(), 1);
    let pattern = &templates[0].pattern;
    assert!(
        pattern.contains("\"user\": {2 keys}"),
        "nested objects still collapse in pattern: {pattern}"
    );
    assert!(
        pattern.contains("\"tags\": [2 items]"),
        "nested arrays still collapse in pattern: {pattern}"
    );
    assert!(
        pattern.contains("\"orders\": [2 items]"),
        "arrays of objects still collapse in pattern: {pattern}"
    );
}

#[test]
fn nested_json_adds_dotted_paths_with_literal_keys() {
    let content = fs::read_to_string(fixture_path("nested.json")).expect("nested fixture");
    let templates = mine(&content);
    let nested = &templates[0].nested_paths;
    assert_eq!(
        nested.get("user.name").map(Vec::as_slice),
        Some(["Ada".to_string()].as_slice())
    );
    assert_eq!(
        nested.get("user.contact.email").map(Vec::as_slice),
        Some(["ada@example.com".to_string()].as_slice())
    );
    assert_eq!(
        nested.get("user.contact.phone").map(Vec::as_slice),
        Some(["555-0100".to_string()].as_slice())
    );
    let tags = nested.get("tags[]").expect("tags[]");
    assert!(tags.contains(&"alpha".to_string()), "{tags:?}");
    assert!(tags.contains(&"beta".to_string()), "{tags:?}");
    let skus = nested.get("orders[].sku").expect("orders[].sku");
    assert!(skus.contains(&"A1".to_string()), "{skus:?}");
    assert!(skus.contains(&"B2".to_string()), "{skus:?}");
    assert!(
        !nested.contains_key("id"),
        "top-level keys stay on pattern/examples: {nested:?}"
    );
}

#[test]
fn flat_sample_json_keeps_pattern_and_omits_nested_paths() {
    let path = fixture_path("sample.json");
    let content = fs::read_to_string(&path).expect("sample.json");
    let templates = mine(&content);
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].pattern, r#"{"meaning_of_life": 42}"#);
    assert!(templates[0].nested_paths.is_empty());

    let result = extract_zahir(
        path.to_str().expect("utf-8"),
        OutputMode::Templates,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract sample.json");
    let json = serde_json::to_value(&result.outputs[0].templates[0]).expect("serialize template");
    assert!(
        json.get("nested_paths").is_none(),
        "flat JSON cards omit nested_paths: {json}"
    );
    assert_eq!(json["pattern"], r#"{"meaning_of_life": 42}"#);
}

#[test]
fn nested_json_paths_are_redacted_when_opted_in() {
    let tmp = tempfile::tempdir().expect("temp");
    let path = tmp.path().join("nested.json");
    fs::write(
        &path,
        r#"{"id":1,"user":{"email":"ada@example.com","name":"Ada"}}"#,
    )
    .expect("write nested json");
    let path_str = path.to_str().expect("utf-8");

    let default = extract_zahir(
        path_str,
        OutputMode::Templates,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("default nested json");
    let default_json = serde_json::to_string(&default.outputs[0]).expect("serialize");
    assert!(
        default_json.contains("ada@example.com"),
        "default output keeps nested email: {default_json}"
    );

    let mut config = RuntimeConfig::new();
    config.flags.redact_secrets = true;
    let redacted = extract_zahir(
        path_str,
        OutputMode::Templates,
        Some(&config),
        None,
        &OutputSink::Collect,
    )
    .expect("redacted nested json");
    let nested = &redacted.outputs[0].templates[0].nested_paths;
    let emails = nested.get("user.email").expect("user.email");
    assert!(
        emails
            .iter()
            .all(|value| !value.contains("ada@example.com")),
        "nested_paths should redact emails: {emails:?}"
    );
    assert!(
        emails.iter().any(|value| value.contains("[REDACTED]")),
        "nested_paths should insert marker: {emails:?}"
    );
}

#[test]
fn nested_json_depth_cap_collapses_beyond_four() {
    let content = r#"{"a":{"b":{"c":{"d":{"e":"too-deep"}}}}}"#;
    let templates = mine(content);
    assert_eq!(templates[0].pattern, r#"{"a": {1 keys}}"#);
    let nested = &templates[0].nested_paths;
    assert_eq!(
        nested.get("a.b.c.d").map(Vec::as_slice),
        Some(["{1 keys}".to_string()].as_slice()),
        "depth cap records a collapsed object: {nested:?}"
    );
    assert!(
        !nested.contains_key("a.b.c.d.e"),
        "paths beyond depth 4 stay collapsed: {nested:?}"
    );
}
