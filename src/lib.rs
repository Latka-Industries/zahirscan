//! Token-efficient content compression using probabilistic template mining.
//!
//! This crate provides tools for analyzing text files, logs, and media files to extract
//! templates and metadata. It uses probabilistic template mining to compress content
//! while preserving structure, making it efficient for AI consumption.
//!
//! **0.5.0** is additive: default templates-only JSON is unchanged, and new metadata
//! fields are omitted when empty.
//!
//! Empty or whitespace-only template patterns are omitted. Blank lines are counted
//! in format metadata (`blank_line_count`) when the parser tracks them.
//!
//! Code files report language and line facts plus an optional compact structure sketch
//! (`imports`, `functions`, `types`, `comments`) when those can be extracted. Sketch lists
//! are capped and omitted from JSON when empty; the full source is not dumped.
//!
//! HTML files keep existing counts and the body-text / prose path, and may include a compact
//! structure sketch (`headings` with `level` + `text`, `links` with `href` + `text`). Title,
//! heading, and link text join descendant nodes. Sketch lists are capped and omitted when empty.
//!
//! Jupyter notebooks (`.ipynb`) report kernel / language, cell counts by type, and a compact
//! sketch of markdown vs code cells. Notebooks are never executed, and full cell sources are
//! not dumped. Empty sketch fields are omitted.
//!
//! 7z archives (`.7z`) report header-only entry lists, sizes, and counts in `sevenz_metadata`.
//! Encrypted headers skip listing. Declared entry counts and uncompressed totals are capped.
//! Archives are not unpacked into templates.
//!
//! WebAssembly modules (`.wasm`) report header validation, version, and capped section /
//! import / export inventories in `wasm_metadata`. Modules are never executed. `.wat` /
//! `.wast` stay [`FileType::Code`].
//!
//! PEM certificates (`.pem`, `.crt`, `.cer`) report a capped block inventory in
//! `pem_metadata`: subject, issuer, SANs, and expiry. Parsing is text (and optional
//! DER) only — no chain validation or signature checks. Private-key blocks record
//! the label and that a key is present; key bytes are never copied into metadata.
//!
//! EML messages (`.eml`) report MIME headers, attachment names, and a short body
//! sketch in `eml_metadata`. Full message bodies and attachment bytes are not dumped.
//!
//! When an input path is a directory, ZahirScan walks regular files inside it and
//! emits one result per file. `Zarr` store roots (`.zarr`) stay a single store and
//! are not walked as files. Existing `[filter]` ignore rules still apply.
//!
//! Secret redaction is opt-in (`RuntimeFlags::redact_secrets` or CLI `-s` /
//! `--redact-secrets`). When enabled, likely secrets in template patterns, examples,
//! nested JSON paths, and cheap metadata strings are replaced with `[REDACTED]` at
//! output emission. Default JSON is unchanged. Path redaction (`-r`) still only
//! rewrites `source`.
//!
//! JSON templates keep existing one-level `pattern` strings. Nested objects and
//! arrays may add optional `nested_paths` (dotted keys with examples); the field
//! is omitted when empty so flat JSON cards stay unchanged.
//!
//! # Main Workflow
//!
//! 1. **Phase 1**: Initial file scan to collect statistics and prepare for processing
//! 2. **Phase 2**: Template mining and metadata extraction
//!
//! # API Example
//!
//! ```no_run
//! use zahirscan::{extract_zahir, OutputMode};
//!
//! // Process with default config (no overlay)
//! let result = extract_zahir("file.log", OutputMode::Full, None, None, &zahirscan::OutputSink::Collect)?;
//!
//! // Process with explicit config and optional output dir (None = no file write)
//! let config = zahirscan::RuntimeConfig::new();
//! let result = extract_zahir(
//!     vec!["file1.log", "file2.log"],
//!     OutputMode::Templates,
//!     Some(&config),
//!     None,
//!     &zahirscan::OutputSink::Collect,
//! )?;
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! # Stream-only example (no collection, bounded memory)
//!
//! Use [`OutputSink::StreamOnly`] to receive each `(path, Output)` in a callback; the engine does not collect.
//!
//! ```no_run
//! use std::sync::{Arc, Mutex};
//! use zahirscan::{extract_zahir, Output, OutputMode, OutputSink};
//!
//! let collected = Arc::new(Mutex::new(Vec::<(String, zahirscan::Output)>::new()));
//! let collected_clone = Arc::clone(&collected);
//! let sink = OutputSink::StreamOnly(Box::new(move |path, out| {
//!     collected_clone.lock().unwrap().push((path, out));
//! }));
//! let result = extract_zahir(
//!     ["file1.log", "file2.log"],
//!     OutputMode::Full,
//!     None,
//!     None,
//!     &sink,
//! )?;
//! // result.outputs is empty; collected has each (path, Output) as it completed
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! # Streaming input
//!
//! Use [`extract_zahir_from_stream`] when paths come from a channel (e.g. nefaxer's `on_entry`
//! callback). Producer sends path strings; when the sender is dropped, zahirscan drains the
//! receiver and runs the pipeline. Pass [`OutputSink::Collect`] to get all outputs in the result, or [`OutputSink::StreamOnly`] / [`OutputSink::Channel`] to stream out.
//!
//! ```no_run
//! use std::sync::mpsc;
//! use zahirscan::{extract_zahir_from_stream, OutputMode, OutputSink};
//!
//! let (tx, rx) = mpsc::channel();
//! // In another thread: run nefaxer with on_entry: Some(|e| { tx.send(e.path.to_string_lossy().into_owned()).ok(); });
//! // Then drop(tx). This thread:
//! let result = extract_zahir_from_stream(&rx, OutputMode::Full, None, None, &OutputSink::Collect)?;
//! # Ok::<(), anyhow::Error>(())
//! ```

// Binary name
pub const PKG_NAME: &str = env!("CARGO_PKG_NAME");

pub use config::DEFAULT_CONFIG_TOML;

pub mod analysis;
pub mod config;
pub mod engine;
mod metadata_fields;
pub mod parsers;
pub mod results;
pub mod setup;
pub mod utils;

// Re-export all public types and functions
pub use config::{RuntimeConfig, RuntimeFlags};
pub use engine::chunking::{ProcessingTask, calculate_adaptive_chunking};
pub use engine::orchestrator::run_pipeline;
pub use engine::phases::{mining::phase2_mining, scanning::phase1_scan};
pub use parsers::{FileType, ParseResult, extract_templates, initial_file_scan};
pub use results::*;
pub use setup::OutputSink;
pub use utils::*;

// Single entry-point API
use anyhow::Result;
use log::debug;
use std::sync::mpsc::Receiver;
use utils::path_string_helper::ToPathIter;

/// Single entry point: extract templates and metadata from one or more files.
///
/// * `paths` - A single path or multiple paths (see [`ToPathIter`]). Directories are walked recursively; `Zarr` store roots stay one path.
/// * `mode` - Output mode (Templates or Full).
/// * `config` - If `None`, uses embedded default config only (no overlay). Overlay is for CLI via `setup::load_config()`.
/// * `output_dir` - If `Some(dir)`, writes per-file output under that directory; if `None`, skips file write (library usage) or uses temp (CLI).
/// * `output_sink` - Where results go: [`OutputSink::Collect`] (default), [`OutputSink::StreamOnly`] (callback, no collection), or [`OutputSink::Channel`] (send on channel, no collection). Pass by reference (e.g. `&OutputSink::Collect`). Errors are always in the returned [`ZahirScanResult::phase1_failed`] and [`phase2_failed`](ZahirScanResult::phase2_failed).
///
/// Returns [`ZahirScanResult`]; `outputs` is empty when using `StreamOnly` or `Channel`.
///
/// # Errors
///
/// Returns [`anyhow::Error`] when no paths are given, [`RuntimeConfig`] validation fails, or the processing pipeline fails (I/O, mmap, parsing, etc.).
///
/// # Example
///
/// See crate-level docs for examples (i.e. Collect, or `StreamOnly` / Channel).
#[allow(private_bounds)]
pub fn extract_zahir<P: ToPathIter>(
    paths: P,
    mode: OutputMode,
    config: Option<&RuntimeConfig>,
    output_dir: Option<&str>,
    output_sink: &OutputSink,
) -> Result<ZahirScanResult> {
    let config = match config {
        Some(c) => c.clone(),
        None => {
            RuntimeConfig::load_config_with_overlay(DEFAULT_CONFIG_TOML, None::<&std::path::Path>)
                .unwrap_or_default()
        }
    };
    config.validate_external()?;
    let config_str = format!("{} CONFIG: {:#?}", PKG_NAME.to_uppercase(), config);
    debug!("{config_str}");

    let path_strings = paths.to_path_iter();
    if path_strings.is_empty() {
        return Err(anyhow::anyhow!("No file paths provided"));
    }

    let mut config_with_mode = config;
    config_with_mode.output_mode = mode;
    let (phase1_failed, phase2) =
        run_pipeline(&path_strings, output_dir, &config_with_mode, output_sink)?;

    Ok(ZahirScanResult {
        outputs: phase2.outputs,
        phase1_failed,
        phase2_failed: phase2.failed,
    })
}

/// Extract templates and metadata from paths received over a channel (streaming input).
///
/// Drains `paths_rx` until the sender is dropped (channel closed), then runs the same pipeline
/// as [`extract_zahir`]. Use this when paths are produced by another component (e.g. [nefaxer]'s
/// `on_entry` callback): spawn a thread that sends paths into the channel; when the producer is
/// done, drop the sender; this function then processes all received paths and streams results
/// via `on_output`.
///
/// * `paths_rx` - Reference to the channel receiver; block until closed, collecting all path strings.
/// * `mode`, `config`, `output_dir`, `output_sink` - Same as [`extract_zahir`].
///
/// # Errors
///
/// Same as [`extract_zahir`] (delegates after collecting paths from the channel).
#[allow(clippy::module_name_repetitions)]
pub fn extract_zahir_from_stream(
    paths_rx: &Receiver<String>,
    mode: OutputMode,
    config: Option<&RuntimeConfig>,
    output_dir: Option<&str>,
    output_sink: &OutputSink,
) -> Result<ZahirScanResult> {
    let path_strings: Vec<String> = paths_rx.iter().collect();
    extract_zahir(&path_strings, mode, config, output_dir, output_sink)
}
