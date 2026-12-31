# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-12-31

Minor release: additive structure sketches, new first-class types, directory walk, and opt-in secret redaction. Default templates-only JSON stays the same. New fields are omitted when empty so older readers stay compatible.

### Added

- **Code structure sketch** ([THI-949](https://linear.app/thicclatka/issue/THI-949)): `code_metadata` may include capped `imports`, `functions`, `types`, and `comments` next to the existing file facts (`script_type`, sizes, BOM, line endings, blank lines, indentation). Empty sketch fields are omitted so older readers stay compatible. Scan is local and deterministic (language-aware line matching; not a full AST).
- **HTML structure sketch** ([THI-953](https://linear.app/thicclatka/issue/THI-953)): `html_metadata` keeps existing counts and the body-text / prose path, and may include capped `headings` (`level`, `text`) and `links` (`href`, `text`). Title, heading, and link text join descendant text nodes. Empty sketch fields are omitted; `sketch_truncated` is set when a cap is hit.
- **Jupyter notebook metadata** ([THI-952](https://linear.app/thicclatka/issue/THI-952)): `.ipynb` is a first-class type (`FileType::Jupyter`). `jupyter_metadata` reports kernelspec / language, cell counts by type, and a compact capped sketch of markdown vs code cells. Notebooks are never executed, and full cell sources are not dumped. Empty sketch fields are omitted.
- **7z archive metadata** ([THI-957](https://linear.app/thicclatka/issue/THI-957)): `.7z` is a first-class container type. `sevenz_metadata` lists header-only entries, sizes, and counts (same lane as ZIP/TAR). Encrypted headers skip listing; declared entry counts and uncompressed totals are capped. Archives are not unpacked into templates.
- **WASM module metadata** ([THI-958](https://linear.app/thicclatka/issue/THI-958)): `.wasm` is a first-class type (`FileType::Wasm`). `wasm_metadata` validates the `\0asm` header and reports version, capped sections, and import/export names. Modules are never executed. `.wat` / `.wast` stay `Code`.
- **PEM certificate metadata** ([THI-959](https://linear.app/thicclatka/issue/THI-959)): `.pem`, `.crt`, and `.cer` are a first-class type (`FileType::Pem`). `pem_metadata` inventories PEM blocks and reports certificate subject, issuer, SANs, and expiry. DER `.cer` / `.crt` is parsed when the file is not UTF-8 PEM. There is no chain validation or signature check. Private-key blocks record the label and that a key is present; key bytes are never copied into metadata or templates.
- **EML email metadata** ([THI-960](https://linear.app/thicclatka/issue/THI-960)): `.eml` is a first-class type (`FileType::Eml`). `eml_metadata` parses MIME headers and reports from, to, subject, date, attachment names, and a short body sketch. Full message bodies and attachment bytes are not dumped. Detection is by extension so linguist cannot steal `.eml` as `Code`.
- **CLI directory walk** ([THI-956](https://linear.app/thicclatka/issue/THI-956)): `zahirscan -i some/dir` walks regular files and emits one card per file. `Zarr` `.zarr` store roots stay one store. Existing `[filter]` ignore rules apply, including skipped hidden directories. Nested walked files written with `-o` use path-derived names (`c1/same.txt` → `c1__same.txt.zahirscan.out`); explicit file arguments keep basename output names.
- **Opt-in secret redaction** ([THI-955](https://linear.app/thicclatka/issue/THI-955)): `-s` / `--redact-secrets` (and `[filter] redact_secrets = true`) replace likely secrets in `templates[].pattern`, `templates[].examples[*]`, and cheap metadata strings (EML headers, HTML title/links, Jupyter cell previews) with `[REDACTED]`. Detection is deterministic (emails, password/token assignments, Bearer tokens, `sk-` / `AKIA` keys, JWTs, PEM blocks). Default output is unchanged. Path redaction (`-r`) still only rewrites `source` and combines independently.
- **JSON nested path detail** ([THI-954](https://linear.app/thicclatka/issue/THI-954)): JSON `pattern` strings still collapse nested objects and arrays to `{N keys}` / `[N items]`. Templates may now include optional `nested_paths` (dotted keys such as `user.name`, `tags[]`, `orders[].sku`) with example values. Empty `nested_paths` is omitted so flat JSON cards stay unchanged. Nested walk is capped at depth 4. `--redact-secrets` also redacts nested-path examples.

### Changed

- **Post-0.5 cleanup**: shared sketch helpers for whitespace collapse, char-safe truncation, and empty-string omission; one magic-byte sniff for extensionless 7z/WASM; metadata-only Jupyter/code template stubs use `no_template_mining!`. JSON schema, CLI flags, default output, and file-type detection are unchanged.
- **Cargo update**: refresh `Cargo.lock` to latest compatible crates. Move off yanked `serde` 1.0.229, `oxionnx-*` 0.1.7, and `pin-project-lite` 0.2.17.
- **tetration** dependency: `0.8.3` → **`0.9.0`**. The 0.8.x crates.io line is yanked, so `cargo update` cannot keep the old pin. `.tet` catalog / query / verify APIs used here stay the same.

## [0.4.2] - 2026-12-30

Patch release: drop useless empty-pattern templates. No JSON schema field changes.

### Fixed

- **Empty-pattern templates** ([THI-192](https://linear.app/thicclatka/issue/THI-192), [THI-997](https://linear.app/thicclatka/issue/THI-997)): template mining no longer emits rows whose `pattern` is empty or whitespace-only (blank lines, e.g. extensionless scripts mined as logs). Blank-line counts stay in existing metadata (`code_metadata.blank_line_count`, `log_metadata.blank_line_count`, `json_metadata.blank_line_count`).

### Changed

- **CI**: cancel in-progress PR runs; run `fmt` + `clippy` once on Ubuntu for both feature sets instead of on every OS matrix job; share rust-cache keys by OS + features; keep OS tests, Ubuntu NetCDF default-features, no-default-features coverage, and MSRV. Removed unused `.github/scripts/configure-netcdf-env.sh` (Windows NetCDF is no longer in the matrix).

## [0.4.1] - 2026-11-15

### Changed

- **Cargo update** — refresh `Cargo.lock` to latest compatible crates
- **Arrow / Parquet / ORC**: `arrow-*` + `parquet` **58 → 59.3**, `orc-rust` **0.8 → 0.9** (orc-rust 0.9 requires Arrow 59)

### Notes

- Patch release; no intentional JSON schema changes. Rebuild dependents that pin Arrow types transitively via zahirscan.

## [0.4.0] - 2026-11-15

Semver **minor**: dependents must move off yanked tetration `0.1.x`, and `tetration_metadata` gains new optional JSON fields (additive for readers that ignore unknown keys).

### Added

- **`.tet` / tetration 0.8 metadata** ([#19](https://github.com/Latka-Industries/zahirscan/pull/19), [THI-693](https://linear.app/thicclatka/issue/THI-693)):
  - File footer: `file.tool`, `file.library_version`, `file.created_at`
  - Per-dataset `declare`: `dim_names`, string `attrs` (incl. semantics profile when stamped), coord axis summaries (`label_count` + first/last label; full label lists are not dumped)
  - History: capped event rows (`op` / `source` / `at` + PROV `agent` / `activity` / `entity`) plus `history_truncated` when more events exist; `history_event_count` remains the full count
  - `file_execution` when chunk-index prefs are non-default (`memory_budget_percent_bps`, `memory_budget_bytes`)
  - Shallow verify block: `verify.ok`, `finding_count`, `failed_finding_count` (no deep decode)
- **CI matrix** ([#18](https://github.com/Latka-Industries/zahirscan/pull/18), [THI-695](https://linear.app/thicclatka/issue/THI-695)):
  - Workflow renamed to **CI** with `paths` allowlist (docs-only PRs skip)
  - Ubuntu: default features (NetCDF + HDF5) **and** `--no-default-features`
  - macOS / Windows: `--no-default-features` + ffmpeg (Tesscriptor / Hostinger path)
  - MSRV checks both feature sets; `Swatinem/rust-cache@v2` keyed per OS/label; cargo `--locked`
- CHANGELOG, README / rustdoc notes for the 0.4 cut; release workflow installs `libhdf5-dev` and publishes a non-draft GH release on tag ([#20](https://github.com/Latka-Industries/zahirscan/pull/20), [THI-696](https://linear.app/thicclatka/issue/THI-696))

### Changed

- **tetration** dependency: `0.1.5` → **`0.8.3`** with `default-features = false` ([#19](https://github.com/Latka-Industries/zahirscan/pull/19)). Published **0.3.6** required yanked tetration `0.1.5`–`0.1.12`, so a fresh `cargo add zahirscan` could not resolve.
- Existing query-driven reductions (mean/min/max/std, columnar / tensor3d caps) kept; they now run against the 0.8 catalog/query API.
- NetCDF CI is **Ubuntu-only**: Homebrew’s `hdf5` is 2.x and `hdf5-metno-sys` (via `netcdf-sys`) rejects `H5_VERSION` 2.x.

### Fixed

- Pedantic doc hygiene (non-`cast-*`): NetCDF stub docs, pickle/`CPython` markdown, Apple Pkl link ([#20](https://github.com/Latka-Industries/zahirscan/pull/20))

### Notes

- Library / server installs without `libnetcdf`:

  ```toml
  zahirscan = { version = "0.4", default-features = false }
  ```

- Epic: [THI-694](https://linear.app/thicclatka/issue/THI-694). After this tag, pin UBLX and Tesscriptor; yank older zahirscan (then UBLX) once dependents are on 0.4.
- Tag `v0.4.0` triggers the release workflow (GH release + crates.io publish).

## [0.3.6] - 2026-07-21

### Fixed

- Parse SVG width/height (and viewBox fallback); omit unknown size from JSON instead of writing `0`×`0` ([#17](https://github.com/Latka-Industries/zahirscan/pull/17), [THI-163](https://linear.app/thicclatka/issue/THI-163))

### Notes

- Last 0.3 line on crates.io. **Do not use for new dependents** — tetration `0.1.x` is yanked; use **0.4.0+**.

## [0.3.5] - 2026-06-05

### Added

- `FileType::Pickle` with read-only opcode metadata (no unpickling) ([#15](https://github.com/Latka-Industries/zahirscan/pull/15))

### Changed

- CI: drop redundant build job; use `rust-cache`

## [0.3.4] - 2026-06-03

### Changed

- User docs live on [ublx.dev/zahirscan](https://ublx.dev/zahirscan/); crates.io README slimmed
- Repository / homepage metadata points at Latka-Industries + ublx.dev
- `tract-tflite` → `0.23.0`

## [0.3.3] - 2026-05-27

### Added

- `.tet` parser with query-driven column and tensor stats (tetration)
- Concurrent reduction queries with adaptive memory hints
- Crates.io publish on tag; Actions majors for Node 24

## [0.3.2] - 2026-05-08

### Changed

- Arrow stack → `58.2`; Cargo.lock refresh
- Docs: NetCDF `--no-default-features` install guidance
- CI: dedupe Windows NetCDF setup; simplify release workflow

## [0.3.1] - 2026-04-27

### Added

- Optional NetCDF feature (default on); docs.rs builds with NetCDF off

### Fixed

- CI: Rust **1.95**, rustfmt + clippy in the test suite

## [0.3.0] - 2026-04-26

### Added

- Model metadata parsers (ONNX, GGUF, SafeTensors, TFLite) and centralized metadata wiring
- Zarr metadata parsing; modularized MATLAB parser
- Richer 3D tensor stats; Mat metadata improvements
- SQLite affinity / stats alignment

### Fixed

- Windows CI NetCDF package name (`libnetcdf`)

## [0.2.18] - 2026-04-14

### Changed

- PDF metadata: replace `pdf-rs` with `lopdf`

### Added

- Cap ZIP decompressed reads for Office/EPUB (`zip_read` helper)

## [0.2.17] - 2026-04-13

### Changed

- Bump `lofty` (prior version yanked)

## [0.2.16] - 2026-04-07

### Added

- AIFF / AIFC audio extensions (`aif`, `aiff`, `aifc`)

## [0.2.15] - 2026-03-29

### Changed

- Drop unused deps; refresh CI checkout; clippy-driven parser/setup tweaks

## [0.2.14] - 2026-03-20

### Added

- Delimiter-aware CSV / TSV / PSV parsing
- `FileType` metadata name helpers; `ok_anyhow` macro

### Changed

- Config / engine API cleanup; public CSV helpers

## [0.2.13] - 2026-03-01

### Added

- Broader log timestamp detection (formats + embedded Unix ts)
- Log / JSON metadata improvements

### Changed

- Deps: `lofty` 0.23, `serde_norway`, `toml` 1.0, `zip` 8

## [0.2.12] - 2026-02-07

### Added

- `OutputSink` (stream-only vs collect); fd-limit batching via `rlimit`
- Lib / CLI wired through engine phases

## [0.2.11] - 2026-02-04

### Added

- Single entry point `extract_zahir`; streaming I/O; `output_dir` naming

### Changed

- EPUB: OPF/manifest/spine parsing; DRM skip

## [0.2.10] - 2026-02-03

### Added

- Reuse Phase 1 mmap in Phase 2 (single open per path)
- `metadata_macro_sync` test + `mise run meta`

### Changed

- Rust toolchain **1.92 → 1.93**
- Unify `extract_schema` return type with `extract_schema_with_config`

## [0.2.9] - 2026-01-30

### Added

- `extract_schema_with_config` for config reuse
- Integration tests for schema extraction with config

### Changed

- README examples consolidated around config reuse

## [0.2.8] - 2026-01-30

### Fixed

- Remove `build.rs` so docs.rs can build

### Changed

- Extract analysis module; move EPUB/PDF/JSON under structured
- Canonicalize output dir; extend fixtures / CLI tests

## [0.2.6] - 2026-01-29

### Added

- Archive, EPUB, INI, PPTX metadata
- HTML and YAML parsers
- Linguist-based code language detection
- Integration tests (SQLite e2e, fixtures, multi-file, error paths)

### Fixed

- Filter TAR `._*`, PaxHeader, and directory entries

### Changed

- Category dispatch / `process_with_metadata` macro; scan machinery in `engine/`

## [0.2.3] - 2026-01-28

### Changed

- Installation docs: remove git-clone path from README

[Unreleased]: https://github.com/Latka-Industries/zahirscan/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/Latka-Industries/zahirscan/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/Latka-Industries/zahirscan/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/Latka-Industries/zahirscan/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.6...v0.4.0
[0.3.6]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/Latka-Industries/zahirscan/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.18...v0.3.0
[0.2.18]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.17...v0.2.18
[0.2.17]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.16...v0.2.17
[0.2.16]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.15...v0.2.16
[0.2.15]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.14...v0.2.15
[0.2.14]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.13...v0.2.14
[0.2.13]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.12...v0.2.13
[0.2.12]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.11...v0.2.12
[0.2.11]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.10...v0.2.11
[0.2.10]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.9...v0.2.10
[0.2.9]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.6...v0.2.8
[0.2.6]: https://github.com/Latka-Industries/zahirscan/compare/v0.2.3...v0.2.6
[0.2.3]: https://github.com/Latka-Industries/zahirscan/releases/tag/v0.2.3
