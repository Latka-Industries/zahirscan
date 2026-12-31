//! Regression: empty / whitespace-only patterns must not appear in mining results.

use crate::get_test_config;
use zahirscan::RuntimeConfig;
use zahirscan::parsers::text::log::extract_log_templates;
use zahirscan::parsers::traits::build_mining_result;
use zahirscan::parsers::{FileType, ParseResult};
use zahirscan::results::Template;

fn log_stats(content: &str) -> ParseResult {
    ParseResult {
        file_path: "sample.log".to_string(),
        file_type: FileType::Log,
        line_count: content.lines().count(),
        byte_count: content.len(),
        token_count: content.len() / 4,
        ..Default::default()
    }
}

fn has_blank_pattern(templates: &[Template]) -> bool {
    templates
        .iter()
        .any(|template| template.pattern.trim().is_empty())
}

#[test]
fn log_mining_drops_empty_and_whitespace_only_patterns() {
    // Empty and whitespace-only lines mixed with repeated real log lines.
    let content = "\
INFO worker ready
INFO worker ready

INFO worker ready
   
INFO worker ready

\t
INFO worker ready
INFO worker ready
";
    let stats = log_stats(content);
    let config = get_test_config();
    let result = extract_log_templates(content, &stats, &config).expect("log mining");

    assert!(
        !result.templates.is_empty(),
        "expected at least one real template from repeated log lines"
    );
    assert!(
        !has_blank_pattern(&result.templates),
        "empty/whitespace patterns leaked: {:?}",
        result
            .templates
            .iter()
            .map(|t| (&t.pattern, t.count))
            .collect::<Vec<_>>()
    );
}

#[test]
fn build_mining_result_drops_empty_and_whitespace_patterns() {
    let templates = vec![
        Template {
            pattern: String::new(),
            count: 5,
            examples: Default::default(),
            ..Default::default()
        },
        Template {
            pattern: "   \t  ".to_string(),
            count: 2,
            examples: Default::default(),
            ..Default::default()
        },
        Template {
            pattern: "INFO worker ready".to_string(),
            count: 3,
            examples: Default::default(),
            ..Default::default()
        },
    ];
    let stats = ParseResult {
        token_count: 16,
        ..Default::default()
    };
    let config = RuntimeConfig::default();
    let result = build_mining_result(templates, 10, &stats, &config);

    assert_eq!(result.templates.len(), 1);
    assert_eq!(result.templates[0].pattern, "INFO worker ready");
    assert_eq!(result.templates[0].count, 3);
}
