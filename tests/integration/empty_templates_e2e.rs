//! End-to-end: blank lines stay in metadata; templates never carry empty patterns.

use std::fs;
use zahirscan::{OutputMode, OutputSink, extract_zahir};

fn assert_no_blank_patterns(templates: &[zahirscan::results::Template], context: &str) {
    for template in templates {
        assert!(
            !template.pattern.trim().is_empty(),
            "{context}: empty/whitespace pattern with count {}",
            template.count
        );
    }
}

#[test]
fn log_file_blank_lines_stay_in_metadata() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("blank-lines.log");
    let content = "\
2026-01-01 00:00:00 INFO boot
2026-01-01 00:00:01 INFO boot

2026-01-01 00:00:02 INFO boot
   
2026-01-01 00:00:03 INFO boot

2026-01-01 00:00:04 INFO boot
";
    fs::write(&path, content).expect("write");
    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");

    assert_eq!(result.outputs.len(), 1);
    let output = &result.outputs[0];
    assert_no_blank_patterns(&output.templates, "log");
    let meta = output.log_metadata.as_ref().expect("log_metadata");
    assert_eq!(meta.blank_line_count, Some(3));
}

#[test]
fn json_file_blank_lines_stay_in_metadata() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("blank-lines.json");
    let content = "\
{\"level\":\"INFO\",\"msg\":\"boot\"}
{\"level\":\"INFO\",\"msg\":\"boot\"}

{\"level\":\"INFO\",\"msg\":\"boot\"}
   
{\"level\":\"INFO\",\"msg\":\"boot\"}
";
    fs::write(&path, content).expect("write");
    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");

    assert_eq!(result.outputs.len(), 1);
    let output = &result.outputs[0];
    assert_no_blank_patterns(&output.templates, "json");
    let meta = output.json_metadata.as_ref().expect("json_metadata");
    assert_eq!(meta.blank_line_count, Some(2));
}

#[test]
fn extensionless_script_blank_lines_do_not_emit_empty_templates() {
    // Matches the THI-192 repro shape: no extension, shebang, several blank lines.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("detect-libc");
    let content = "\
#!/usr/bin/env node

'use strict';

var spawnSync = require('child_process').spawnSync;

process.exit(0);

";
    fs::write(&path, content).expect("write");
    let path_str = path.to_string_lossy();
    let result = extract_zahir::<&str>(
        path_str.as_ref(),
        OutputMode::Full,
        None,
        None,
        &OutputSink::Collect,
    )
    .expect("extract_zahir");

    assert_eq!(result.outputs.len(), 1);
    assert_no_blank_patterns(&result.outputs[0].templates, "extensionless script");
}
