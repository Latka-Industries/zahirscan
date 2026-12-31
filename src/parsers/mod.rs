//! Top-level parser orchestration for all supported file families.
//! Routes each detected file type to the corresponding parser module
//! (text/log, settings, structured data, media, archives, code, models, etc.).

pub mod code;
mod column_stats;
pub mod container;
pub mod media;
mod media_helpers;
pub mod models;
mod office;
pub mod settings;
mod sketch;
pub mod sqlite;
pub mod structured;
pub mod text;
pub mod traits;
pub use media_helpers::{BitrateMode, CompressionMode};

use anyhow::{Context, Result};
use memmap2::Mmap;
use serde_json;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::config::RuntimeConfig;
use crate::results::{CompressionStats, FileMetadata, MiningResult, Output, OutputMode, Template};
use crate::utils;

/// Macro to extract metadata with error handling and fallback
/// Usage: `extract_metadata_with_fallback!(stats.field`, `extract_fn`, stats, `MetadataType`, `type_name_expr`)
#[macro_export]
macro_rules! extract_metadata_with_fallback {
    ($field:expr, $extract_fn:expr, $stats:expr, $metadata_type:path, $type_name:expr) => {
        $field = match $extract_fn {
            Ok(metadata) => Some(metadata),
            Err(e) => {
                // Extract clean error message (just the error code and message, not the full chain)
                let error_msg = if let Some(source) = e.source() {
                    format!("{}: {}", e, source)
                } else {
                    format!("{}", e)
                };
                log::debug!(
                    "{} metadata extraction failed for '{}': {}",
                    $type_name,
                    $stats.file_path,
                    error_msg
                );
                Some($crate::results::create_minimal_fallback::<$metadata_type>(
                    $stats.byte_count,
                ))
            }
        };
    };
}

/// Macro to handle metadata extraction (unless skipped) then run templates extractor.
/// Use from any parser mod: `crate::process_with_metadata!(stats, mmap, config, field_name, extract_meta_call, MetadataType, FileType::X, extract_templates_call)`
#[macro_export]
macro_rules! process_with_metadata {
    ($stats:expr, $mmap:expr, $config:expr, $field:ident, $extract_meta:expr, $metadata_type:path, $file_type:expr, $extract_templates:expr) => {{
        if !$config.flags.skip_media_metadata {
            $crate::extract_metadata_with_fallback!(
                $stats.$field,
                $extract_meta,
                $stats,
                $metadata_type,
                $file_type.as_metadata_name()
            );
        }
        $extract_templates
    }};
}

/// Wrap an infallible value in [`Result::Ok`] with [`anyhow::Error`] as the error type.
/// Use with [`process_with_metadata!`] when metadata extractors return `T` instead of `Result<T, _>`.
#[macro_export]
macro_rules! ok_anyhow {
    ($value:expr) => {
        ::core::result::Result::<_, ::anyhow::Error>::Ok($value)
    };
}

/// Macro to copy all metadata fields from `ParseResult` to Output.
/// Usage: `copy_metadata_fields!(from_stats, to_output)`
/// This ensures all metadata fields are copied without having to manually list them.
#[macro_export]
macro_rules! copy_one_metadata_field {
    ($from:expr, $to:expr, $field:ident, $parse_ty:path, $output_ty:path, $serialized_name:literal) => {
        $to.$field = $from.$field.clone();
    };
}

#[macro_export]
macro_rules! copy_metadata_fields {
    ($from:expr, $to:expr) => {
        $crate::for_each_metadata_field!(copy_one_metadata_field, $from, $to);
    };
}

/// Defines `extract_X_templates` that returns `empty_mining_result(stats)`.
/// Use for parsers that do metadata only and no template mining.
/// Usage: `crate::no_template_mining!(extract_toml_templates, "TOML is config; schema covers structure. No template mining.")`
#[macro_export]
macro_rules! no_template_mining {
    ($name:ident, $doc:expr) => {
        #[doc = $doc]
        #[doc = "# Errors\n\nAlways returns `Ok` (metadata-only stub; no template mining)."]
        pub fn $name(
            _content: &[u8],
            stats: &$crate::parsers::ParseResult,
            _config: &$crate::config::RuntimeConfig,
        ) -> anyhow::Result<$crate::results::MiningResult> {
            Ok($crate::parsers::traits::empty_mining_result(stats))
        }
    };
}

/// Parser category: maps to a folder/module and its `process` function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserCategory {
    Media,      // Image | Video | Audio -> media::process
    Office,     // Docx | Xlsx | Pptx -> office::process
    Structured, // Csv | Html | Json | Epub | Pdf | Parquet | … | Zarr | Tetration | Pickle | Jupyter | Pem | Eml -> structured::process
    Models,     // Onnx | Gguf | Tflite | Safetensors | Wasm -> models::process
    Settings,   // Toml | Yaml | Xml | Ini -> settings::process
    Container,  // Zip | Archive | SevenZip -> container::process
    Sqlite,
    Code,
}

impl ParserCategory {
    /// Dispatch to the category's parser module.
    ///
    /// # Errors
    ///
    /// Propagates I/O, UTF-8, or format-specific parser errors from the selected category.
    pub fn process(
        self,
        stats: &mut ParseResult,
        mmap: &Mmap,
        config: &RuntimeConfig,
    ) -> Result<MiningResult> {
        match self {
            ParserCategory::Media => media::process(stats, mmap, config),
            ParserCategory::Office => office::process(stats, mmap, config),
            ParserCategory::Structured => structured::process(stats, mmap, config),
            ParserCategory::Models => models::process(stats, mmap, config),
            ParserCategory::Settings => settings::process(stats, mmap, config),
            ParserCategory::Container => container::process(stats, mmap, config),
            ParserCategory::Sqlite => sqlite::process(stats, mmap, config),
            ParserCategory::Code => code::process(stats, mmap, config),
        }
    }
}

/// Supported file types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum FileType {
    Log = 0,
    Json,
    Text,
    Markdown,
    Image,
    Video,
    Audio,
    Csv,
    Pdf,
    Docx,
    Xlsx,
    Sqlite,
    Toml,
    Zip,
    Xml,
    Html,
    Yaml,
    Ini,
    Pptx,
    Epub,
    Archive,
    Code,
    Parquet,
    ArrowIpc,
    Avro,
    Orc,
    Npy,
    Npz,
    Hdf5,
    NetCdf,
    Mtx,
    Mat,
    Onnx,
    Gguf,
    Tflite,
    Safetensors,
    Zarr,
    Tetration,
    /// Python pickle (`.pickle`, or `.pkl` after byte sniff). Apple Pkl source `.pkl` → [`FileType::Code`].
    Pickle,
    /// Jupyter notebook (`.ipynb`): kernel, cell counts, compact markdown-vs-code sketch.
    Jupyter,
    /// 7z archive (`.7z`): header-only entry list, sizes, and counts.
    SevenZip,
    /// WebAssembly module (`.wasm`): header, sections, imports, and exports. Never executed.
    Wasm,
    /// PEM / certificate (`.pem`, `.crt`, `.cer`): subject, issuer, SANs, expiry. No chain validation.
    Pem,
    /// EML email (`.eml`): MIME headers, attachment names, short body sketch. Bodies are not dumped.
    Eml,
    #[default]
    Unknown,
}

const METADATA_NAMES: [&str; 45] = [
    "Log",
    "JSON",
    "Text",
    "Markdown",
    "Image",
    "Video",
    "Audio",
    "CSV",
    "PDF",
    "DOCX",
    "XLSX",
    "SQLite",
    "TOML",
    "ZIP",
    "XML",
    "HTML",
    "YAML",
    "INI",
    "PPTX",
    "EPUB",
    "Archive",
    "Code",
    "Parquet",
    "Arrow IPC",
    "Avro",
    "ORC",
    "NPY",
    "NPZ",
    "HDF5",
    "NetCDF",
    "Matrix Market",
    "MATLAB MAT",
    "ONNX",
    "GGUF",
    "TFLite",
    "Safetensors",
    "Zarr",
    "Tetration",
    "Pickle",
    "Jupyter",
    "SevenZip",
    "Wasm",
    "Pem",
    "Eml",
    "Unknown",
];

impl FileType {
    /// Get the string representation of the file type for metadata extraction
    #[must_use]
    pub fn as_metadata_name(&self) -> &'static str {
        METADATA_NAMES[*self as u8 as usize]
    }

    /// Parse a string produced by [`Self::as_metadata_name`].
    ///
    /// Compares `s` for **exact** equality (case-sensitive) against the same internal
    /// name table used by [`Self::as_metadata_name`]. This is the inverse of
    /// `as_metadata_name` for valid outputs: `from_metadata_name(ft.as_metadata_name()) == Some(ft)`.
    ///
    /// Returns `None` if `s` is not one of those strings (e.g. wrong case, typo, or unknown label).
    #[must_use]
    pub fn from_metadata_name(s: &str) -> Option<Self> {
        METADATA_NAMES
            .iter()
            .position(|&name| name == s)
            .map(|i| match i {
                0 => FileType::Log,
                1 => FileType::Json,
                2 => FileType::Text,
                3 => FileType::Markdown,
                4 => FileType::Image,
                5 => FileType::Video,
                6 => FileType::Audio,
                7 => FileType::Csv,
                8 => FileType::Pdf,
                9 => FileType::Docx,
                10 => FileType::Xlsx,
                11 => FileType::Sqlite,
                12 => FileType::Toml,
                13 => FileType::Zip,
                14 => FileType::Xml,
                15 => FileType::Html,
                16 => FileType::Yaml,
                17 => FileType::Ini,
                18 => FileType::Pptx,
                19 => FileType::Epub,
                20 => FileType::Archive,
                21 => FileType::Code,
                22 => FileType::Parquet,
                23 => FileType::ArrowIpc,
                24 => FileType::Avro,
                25 => FileType::Orc,
                26 => FileType::Npy,
                27 => FileType::Npz,
                28 => FileType::Hdf5,
                29 => FileType::NetCdf,
                30 => FileType::Mtx,
                31 => FileType::Mat,
                32 => FileType::Onnx,
                33 => FileType::Gguf,
                34 => FileType::Tflite,
                35 => FileType::Safetensors,
                36 => FileType::Zarr,
                37 => FileType::Tetration,
                38 => FileType::Pickle,
                39 => FileType::Jupyter,
                40 => FileType::SevenZip,
                41 => FileType::Wasm,
                42 => FileType::Pem,
                43 => FileType::Eml,
                44 => FileType::Unknown,
                _ => unreachable!("METADATA_NAMES and match arms must stay in sync"),
            })
    }

    /// Check if this is a binary file type that still needs processing (metadata extraction)
    #[must_use]
    pub fn binary_needs_processing(&self) -> bool {
        self.parser_category().is_some()
    }

    /// Category for dispatch to the right parser module (Media -> `media::process`, etc.).
    #[must_use]
    pub fn parser_category(self) -> Option<ParserCategory> {
        match self {
            FileType::Image | FileType::Video | FileType::Audio => Some(ParserCategory::Media),
            FileType::Docx | FileType::Xlsx | FileType::Pptx => Some(ParserCategory::Office),
            FileType::Csv
            | FileType::Html
            | FileType::Json
            | FileType::Epub
            | FileType::Pdf
            | FileType::Parquet
            | FileType::ArrowIpc
            | FileType::Avro
            | FileType::Orc
            | FileType::Npy
            | FileType::Npz
            | FileType::Hdf5
            | FileType::NetCdf
            | FileType::Mtx
            | FileType::Mat
            | FileType::Zarr
            | FileType::Tetration
            | FileType::Pickle
            | FileType::Jupyter
            | FileType::Pem
            | FileType::Eml => Some(ParserCategory::Structured),
            FileType::Onnx
            | FileType::Gguf
            | FileType::Tflite
            | FileType::Safetensors
            | FileType::Wasm => Some(ParserCategory::Models),
            FileType::Toml | FileType::Yaml | FileType::Xml | FileType::Ini => {
                Some(ParserCategory::Settings)
            }
            FileType::Zip | FileType::Archive | FileType::SevenZip => {
                Some(ParserCategory::Container)
            }
            FileType::Sqlite => Some(ParserCategory::Sqlite),
            FileType::Code => Some(ParserCategory::Code),
            _ => None,
        }
    }
}

/// Parse result containing file statistics and metadata
#[derive(Debug, Clone, Default)]
pub struct ParseResult {
    pub file_path: String,
    pub file_type: FileType,
    pub line_count: usize,
    pub byte_count: usize,
    /// Estimated token count (bytes / 4), or 0 if binary
    pub token_count: usize,
    pub duration: std::time::Duration,
    /// Whether the file is binary (invalid UTF-8)
    pub is_binary: bool,
    /// Template mining results (if extracted)
    pub mining_result: Option<MiningResult>,
    /// Image metadata (for image files)
    pub image_metadata: Option<crate::results::ImageMetadata>,
    /// Video metadata (for video files)
    pub video_metadata: Option<crate::results::VideoMetadata>,
    /// Audio metadata (for audio files)
    pub audio_metadata: Option<crate::results::AudioMetadata>,
    /// CSV metadata (for CSV files)
    pub csv_metadata: Option<crate::results::CsvMetadata>,
    /// PDF metadata (for PDF files)
    pub pdf_metadata: Option<crate::results::PdfMetadata>,
    /// Document metadata (for DOCX files)
    pub docx_metadata: Option<crate::results::DocumentMetadata>,
    /// `SQLite` metadata (for `SQLite` database files)
    pub sqlite_metadata: Option<crate::results::SqliteMetadata>,
    /// TOML metadata (for TOML config files)
    pub toml_metadata: Option<crate::results::TomlMetadata>,
    /// ZIP metadata (for ZIP archives)
    pub zip_metadata: Option<crate::results::ZipMetadata>,
    /// XML metadata (for XML files)
    pub xml_metadata: Option<crate::results::XmlMetadata>,
    /// HTML metadata (for HTML files)
    pub html_metadata: Option<crate::results::HtmlMetadata>,
    /// YAML metadata (for YAML files)
    pub yaml_metadata: Option<crate::results::YamlMetadata>,
    /// INI metadata (for INI/.cfg config files)
    pub ini_metadata: Option<crate::results::IniMetadata>,
    /// PPTX metadata (for `PowerPoint` files)
    pub pptx_metadata: Option<crate::results::PptxMetadata>,
    /// EPUB metadata (for e-book files)
    pub epub_metadata: Option<crate::results::EpubMetadata>,
    /// Archive metadata (for TAR / tar.gz / tar.bz2 / tar.xz)
    pub archive_metadata: Option<crate::results::ArchiveMetadata>,
    /// Code/script metadata (for source code files)
    pub code_metadata: Option<crate::results::CodeMetadata>,
    /// Log file metadata (for log files)
    pub log_metadata: Option<crate::results::LogMetadata>,
    /// JSON file metadata (for JSON files)
    pub json_metadata: Option<crate::results::JsonMetadata>,
    /// Parquet columnar metadata
    pub parquet_metadata: Option<crate::results::ParquetMetadata>,
    /// Arrow IPC / Feather metadata
    pub arrow_ipc_metadata: Option<crate::results::ArrowIpcMetadata>,
    /// Avro OCF metadata
    pub avro_metadata: Option<crate::results::AvroMetadata>,
    /// ORC metadata
    pub orc_metadata: Option<crate::results::OrcMetadata>,
    /// `NumPy` `.npy` array header / layout metadata
    pub npy_metadata: Option<crate::results::NpyMetadata>,
    /// `NumPy` `.npz` archive (ZIP of `.npy`) metadata
    pub npz_metadata: Option<crate::results::NpzMetadata>,
    /// HDF5 (`.h5`, `.hdf5`) hierarchical metadata
    pub hdf5_metadata: Option<crate::results::Hdf5Metadata>,
    /// `NetCDF` (`.nc`, `.cdf`) metadata
    pub netcdf_metadata: Option<crate::results::NetCdfMetadata>,
    /// Matrix Market (`.mtx`) metadata
    pub mtx_metadata: Option<crate::results::MtxMetadata>,
    /// MATLAB `.mat` metadata
    pub mat_metadata: Option<crate::results::MatMetadata>,
    /// ONNX (`.onnx`) graph summary metadata
    pub onnx_metadata: Option<crate::results::OnnxMetadata>,
    /// GGUF (`.gguf`) key/value and tensor table metadata
    pub gguf_metadata: Option<crate::results::GgufMetadata>,
    /// TensorFlow Lite (`.tflite`) `FlatBuffer` summary metadata
    pub tflite_metadata: Option<crate::results::TfliteMetadata>,
    /// Safetensors (`.safetensors`) index summary metadata
    pub safetensors_metadata: Option<crate::results::SafetensorsMetadata>,
    /// `Zarr` directory store (`.zarr/`) metadata
    pub zarr_metadata: Option<crate::results::ZarrMetadata>,
    /// Tetration `.tet` chunked tensor container metadata
    pub tetration_metadata: Option<crate::results::TetrationMetadata>,
    /// Python pickle (`.pkl`, `.pickle`) opcode-scan metadata (no unpickling).
    pub pickle_metadata: Option<crate::results::PickleMetadata>,
    /// Jupyter notebook (`.ipynb`) kernel, cell counts, and compact cell sketch.
    pub jupyter_metadata: Option<crate::results::JupyterMetadata>,
    /// 7z archive (`.7z`) header-only listing: entries, sizes, and counts.
    pub sevenz_metadata: Option<crate::results::SevenZipMetadata>,
    /// WebAssembly module (`.wasm`) header, sections, imports, and exports. Never executed.
    pub wasm_metadata: Option<crate::results::WasmMetadata>,
    /// PEM / certificate (`.pem`, `.crt`, `.cer`) inventory: subject, issuer, SANs, expiry.
    pub pem_metadata: Option<crate::results::PemMetadata>,
    /// EML email (`.eml`) MIME headers, attachment names, and a short body sketch.
    pub eml_metadata: Option<crate::results::EmlMetadata>,
}

impl ParseResult {
    /// Helper method to set all metadata fields on an Output
    fn set_metadata_fields(&self, output: &mut Output) {
        copy_metadata_fields!(self, output);
    }

    /// Convert parse result to Output object
    #[must_use]
    pub fn to_output(&self, mode: OutputMode, config: &RuntimeConfig) -> Output {
        match mode {
            OutputMode::Templates => self.build_templates_output(config),
            OutputMode::Full => self.build_full_output(config),
        }
    }

    fn check_for_writing_footprint(&self, output: &mut Output) {
        if let Some(ref mining) = self.mining_result {
            output
                .writing_footprint
                .clone_from(&mining.writing_footprint);
        }
    }

    /// Build templates-only output (with writing footprint and metadata)
    fn build_templates_output(&self, config: &RuntimeConfig) -> Output {
        let source_path = if config.flags.redact_paths {
            utils::path_string_helper::redact_path(&self.file_path)
        } else {
            self.file_path.clone()
        };

        let templates = self
            .mining_result
            .as_ref()
            .map(|m| m.templates.clone())
            .unwrap_or_default();

        let mut output = Output::templates_only(
            templates,
            Some(source_path),
            Some(format!("{:?}", self.file_type)),
        );

        // Include writing footprint if available
        self.check_for_writing_footprint(&mut output);

        // Include media metadata if available
        self.set_metadata_fields(&mut output);
        if config.flags.redact_secrets {
            utils::secret_redaction::redact_output_secrets(&mut output);
        }
        output
    }

    /// Build full output (with all metadata and compression stats)
    fn build_full_output(&self, config: &RuntimeConfig) -> Output {
        let source_path = if config.flags.redact_paths {
            utils::path_string_helper::redact_path(&self.file_path)
        } else {
            self.file_path.clone()
        };

        let metadata = FileMetadata {
            source: source_path,
            file_type: format!("{:?}", self.file_type),
            line_count: self.line_count,
            byte_count: self.byte_count,
            token_count: self.token_count,
            processing_time_ms: self.duration.as_secs_f64() * 1000.0,
            is_binary: self.is_binary,
        };

        let (templates, compression) = if let Some(ref mining) = self.mining_result {
            (
                mining.templates.clone(),
                CompressionStats {
                    original_tokens: mining.original_tokens,
                    compressed_tokens: mining.compressed_tokens,
                    reduction_percent: mining.token_reduction_percent,
                },
            )
        } else {
            (
                vec![],
                CompressionStats {
                    original_tokens: self.token_count,
                    compressed_tokens: 0,
                    reduction_percent: 0.0,
                },
            )
        };

        let mut output = Output::full(templates, metadata, compression);

        // Include writing footprint if available
        self.check_for_writing_footprint(&mut output);

        self.set_metadata_fields(&mut output);
        if config.flags.redact_secrets {
            utils::secret_redaction::redact_output_secrets(&mut output);
        }
        output
    }

    /// Write the parse result to an output file as JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be opened/written or JSON serialization fails.
    pub fn write_to_file(
        &self,
        output_path: &str,
        mode: OutputMode,
        config: &crate::config::RuntimeConfig,
    ) -> Result<()> {
        let mut output_file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(output_path)?;

        // Both modes now use the Output object to include writing_footprint
        let output = self.to_output(mode, config);
        let json = serde_json::to_string_pretty(&output)?;
        writeln!(output_file, "{json}")?;

        Ok(())
    }
}

/// Open and memory-map a file
pub(crate) fn open_mmap(path: &str) -> Result<Mmap> {
    let file = File::open(path)?;
    let mmap = unsafe { Mmap::map(&file)? };
    Ok(mmap)
}

/// Zero-length `mmap` for types that have no single-file payload (e.g. a `Zarr` directory).
fn open_empty_mmap() -> Result<Mmap> {
    let f = tempfile::tempfile()?;
    let mmap = unsafe { Mmap::map(&f)? };
    Ok(mmap)
}

/// Phase 1: Initial file scan (fast pass to gather file metadata).
/// Returns stats only; use [`initial_file_scan_with_mmap`] when the mmap should be reused (e.g. Phase 2).
///
/// # Errors
///
/// Returns an error if the file cannot be opened or memory-mapped.
pub fn initial_file_scan(path: &str) -> Result<ParseResult> {
    let (stats, _) = initial_file_scan_with_mmap(path)?;
    Ok(stats)
}

/// Phase 1 scan that returns the mmap so Phase 2 can reuse it (avoids double open per path).
pub(crate) fn initial_file_scan_with_mmap(path: &str) -> Result<(ParseResult, Mmap)> {
    let p = Path::new(path);
    let file_type = utils::filetypes::detect_file_type(path);

    if file_type == FileType::Zarr {
        if !p.is_dir() {
            anyhow::bail!("Zarr path must be a directory: {path}");
        }
        let byte_count = utils::zarr_paths::total_file_bytes_under(p)
            .with_context(|| format!("read Zarr store directory: {path}"))?;
        let mmap = open_empty_mmap()?;
        let stats = ParseResult {
            file_path: path.to_string(),
            file_type,
            line_count: 0,
            byte_count,
            token_count: 0,
            duration: std::time::Duration::ZERO,
            is_binary: true,
            ..Default::default()
        };
        return Ok((stats, mmap));
    }

    let mmap = open_mmap(path)?;
    let byte_count = mmap.len();

    let (line_count, token_count, is_binary) = match std::str::from_utf8(&mmap) {
        Ok(content) => {
            let line_count = content.lines().count();
            let token_count = byte_count / 4;
            (line_count, token_count, false)
        }
        Err(_) => (0, 0, true),
    };

    let stats = ParseResult {
        file_path: path.to_string(),
        file_type,
        line_count,
        byte_count,
        token_count,
        duration: std::time::Duration::ZERO,
        is_binary,
        ..Default::default()
    };
    Ok((stats, mmap))
}

/// Process file types with no parser category (Log, Json, Text, Markdown, Unknown).
fn process_text_or_unknown(
    stats: &mut ParseResult,
    mmap: &Mmap,
    config: &RuntimeConfig,
) -> Result<MiningResult> {
    if stats.is_binary {
        return Ok(traits::empty_mining_result(stats));
    }
    let content = std::str::from_utf8(mmap)?;
    match stats.file_type {
        FileType::Log => {
            stats.log_metadata = Some(text::log::extract_log_metadata(content, stats));
            text::log::extract_log_templates(content, stats, config)
        }
        FileType::Markdown => text::markdown::extract_markdown_templates(content, stats, config),
        FileType::Text => text::plain_text::extract_text_templates(content, stats, config),
        FileType::Unknown => extract_unknown_templates(content, stats, config),
        file_type if file_type.binary_needs_processing() => unreachable!(),
        _ => unreachable!(),
    }
}

/// Extract templates from a file using probabilistic template mining.
/// If `mmap` is `Some`, it is reused (avoids double open when called from Phase 2); otherwise the file is opened.
///
/// # Errors
///
/// Returns an error if the file cannot be opened/mapped when `mmap` is `None`, or if the file-type parser fails (I/O, UTF-8, format-specific).
pub fn extract_templates(
    stats: &mut ParseResult,
    config: &RuntimeConfig,
    mmap: Option<&Mmap>,
) -> Result<MiningResult> {
    let owned_mmap;
    let mmap_ref: &Mmap = if let Some(m) = mmap {
        m
    } else {
        owned_mmap = open_mmap(&stats.file_path)?;
        &owned_mmap
    };
    match stats.file_type.parser_category() {
        Some(cat) => cat.process(stats, mmap_ref, config),
        None => process_text_or_unknown(stats, mmap_ref, config),
    }
}

/// Estimate compressed token count (shared utility)
pub(crate) fn estimate_compressed_tokens_with_footprint(
    templates: &[Template],
    _total_lines: usize,
    config: &RuntimeConfig,
    writing_footprint: Option<&crate::results::WritingFootprint>,
) -> usize {
    // Rough estimate: template patterns + examples
    let template_tokens: usize = templates
        .iter()
        .map(|t| t.pattern.split_whitespace().count())
        .sum();
    // Use max_examples_per_placeholder for estimation (but cap at 5 for estimation purposes)
    let example_limit = config.max_examples_per_placeholder.min(5);
    let example_tokens: usize = templates
        .iter()
        .flat_map(|t| t.examples.values())
        .map(|v| v.len().min(example_limit))
        .sum();

    // Estimate writing footprint tokens if present
    let footprint_tokens = if let Some(footprint) = writing_footprint {
        // Rough estimate: count significant fields in writing footprint
        // Vocabulary richness, sentence length, punctuation metrics, template diversity, entropy
        // SVO analysis: structure percent, subject/object lengths, common pivots
        let mut tokens = config.footprint_base_overhead_tokens; // Base overhead for structure
        if let Some(ref svo) = footprint.svo_analysis {
            tokens += config.footprint_svo_metrics_tokens; // SVO metrics
            tokens += svo.common_pivots.len().min(config.max_common_pivots); // Common pivots
        }
        tokens
    } else {
        0
    };

    template_tokens + example_tokens + footprint_tokens + config.json_overhead_tokens
}

fn extract_unknown_templates(
    content: &str,
    stats: &mut ParseResult,
    config: &RuntimeConfig,
) -> Result<MiningResult> {
    // Try JSON first (most structured), then log, then text
    serde_json::from_str::<serde_json::Value>(content.lines().next().unwrap_or("")).map_or_else(
        |_| text::log::extract_log_templates(content, stats, config),
        |_| structured::extract_json_templates(content, stats, config),
    )
}
