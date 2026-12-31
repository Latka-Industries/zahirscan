//! Jupyter notebook (`.ipynb`) metadata extraction.
//!
//! Parses notebook JSON locally. Does not execute cells or kernels.

use anyhow::{Context, Result};
use serde_json::Value;

use crate::parsers::ParseResult;
use crate::parsers::sketch::truncate_chars_flagged;
use crate::results::{JupyterCellSketch, JupyterMetadata};

/// Max cells kept in the compact sketch.
const MAX_CELLS: usize = 32;
/// Max characters stored for a cell first-line preview.
const MAX_PREVIEW_CHARS: usize = 120;

/// Extract Jupyter notebook metadata from `.ipynb` JSON.
///
/// # Errors
///
/// Returns an error when the content is not valid UTF-8 JSON or the root is not an object.
pub fn extract_jupyter_metadata(content: &[u8], stats: &ParseResult) -> Result<JupyterMetadata> {
    let text = std::str::from_utf8(content)
        .map_err(|e| anyhow::anyhow!("Jupyter notebook must be valid UTF-8: {e}"))?;
    let root: Value = serde_json::from_str(text).context("Jupyter notebook must be valid JSON")?;
    let obj = root
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Jupyter notebook root must be a JSON object"))?;

    let nbformat = obj.get("nbformat").and_then(Value::as_u64);
    let nbformat_minor = obj.get("nbformat_minor").and_then(Value::as_u64);
    let metadata = obj.get("metadata").and_then(Value::as_object);
    let kernelspec = metadata
        .and_then(|m| m.get("kernelspec"))
        .and_then(Value::as_object);
    let language_info = metadata
        .and_then(|m| m.get("language_info"))
        .and_then(Value::as_object);

    let kernel_name = kernelspec
        .and_then(|k| k.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let language = kernelspec
        .and_then(|k| k.get("language"))
        .and_then(Value::as_str)
        .or_else(|| {
            language_info
                .and_then(|l| l.get("name"))
                .and_then(Value::as_str)
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let cells = collect_cells(&root);
    let mut code_cell_count = 0usize;
    let mut markdown_cell_count = 0usize;
    let mut raw_cell_count = 0usize;
    let mut sketch = Vec::new();
    let mut sketch_truncated = false;

    for cell in &cells {
        let cell_type = cell
            .get("cell_type")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        match cell_type {
            "code" => code_cell_count += 1,
            "markdown" => markdown_cell_count += 1,
            "raw" => raw_cell_count += 1,
            _ => {}
        }
        if sketch.len() < MAX_CELLS {
            let (preview, truncated) = cell_preview(cell);
            sketch_truncated |= truncated;
            sketch.push(JupyterCellSketch {
                cell_type: cell_type.to_string(),
                preview,
            });
        } else {
            sketch_truncated = true;
        }
    }

    Ok(JupyterMetadata {
        file_size: Some(stats.byte_count),
        nbformat,
        nbformat_minor,
        kernel_name,
        language,
        cell_count: Some(cells.len()),
        code_cell_count: Some(code_cell_count),
        markdown_cell_count: Some(markdown_cell_count),
        raw_cell_count: Some(raw_cell_count),
        cells: sketch,
        sketch_truncated,
    })
}

crate::no_template_mining!(
    extract_jupyter_templates,
    "Jupyter notebooks are metadata-only; cells are not mined and kernels are not executed."
);

/// Collect nbformat 4 `cells`, or flatten nbformat 3 `worksheets[].cells`.
fn collect_cells(root: &Value) -> Vec<&Value> {
    if let Some(cells) = root.get("cells").and_then(Value::as_array) {
        return cells.iter().collect();
    }
    let Some(worksheets) = root.get("worksheets").and_then(Value::as_array) else {
        return Vec::new();
    };
    worksheets
        .iter()
        .filter_map(|ws| ws.get("cells").and_then(Value::as_array))
        .flatten()
        .collect()
}

/// First non-empty source line, capped. Returns whether the preview was shortened.
fn cell_preview(cell: &Value) -> (Option<String>, bool) {
    match cell.get("source") {
        Some(Value::String(s)) => preview_first_line(s),
        Some(Value::Array(parts)) => {
            let source: String = parts.iter().filter_map(Value::as_str).collect();
            preview_first_line(&source)
        }
        _ => (None, false),
    }
}

fn preview_first_line(source: &str) -> (Option<String>, bool) {
    let Some(line) = source.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return (None, false);
    };
    cap_preview(line)
}

fn cap_preview(text: &str) -> (Option<String>, bool) {
    let (preview, truncated) = truncate_chars_flagged(text, MAX_PREVIEW_CHARS);
    (Some(preview), truncated)
}
