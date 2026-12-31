# ZahirScan

[![Crates.io](https://img.shields.io/crates/v/zahirscan.svg)](https://crates.io/crates/zahirscan)
[![docs.rs](https://img.shields.io/docsrs/zahirscan)](https://docs.rs/zahirscan)
![CI](https://github.com/Latka-Industries/zahirscan/workflows/CI/badge.svg)
![Rust](https://img.shields.io/badge/rust-1.95-orange.svg)

> _"Others will dream that I am mad, while I dream of the Zahir."_ — [JL Borges, Labyrinths](https://bookshop.org/p/books/labyrinths-jorge-luis-borges/f14b472a366ed106?ean=9780811216999&next=t&)

**Template mining and metadata extraction** across logs, documents, tabular/columnar data, media, archives, models, and more. CLI and library; streamable output for large path lists.

**0.5.0** adds compact structure sketches, first-class Jupyter / 7z / WASM / PEM / EML cards, directory walk, and opt-in secret redaction. Default templates-only JSON stays the same; new fields are omitted when empty.

**0.4.2** drops empty or whitespace-only template patterns (blank lines). Blank-line counts stay in metadata (`blank_line_count`) when the format tracks them.

Code files keep those file facts and may also include a compact structure sketch in `code_metadata`: capped `imports`, `functions`, `types`, and `comments`. Empty sketch fields are omitted.

HTML files keep existing counts and the body-text path, and may also include a compact structure sketch in `html_metadata`: capped `headings` (`level`, `text`) and `links` (`href`, `text`). Title text joins nested nodes. Empty sketch fields are omitted.

Jupyter notebooks (`.ipynb`) are a first-class type. `jupyter_metadata` records kernelspec / language, cell counts by type, and a compact capped sketch of markdown vs code cells. Notebooks are not executed, and full cell sources are not dumped.

7z archives (`.7z`) are a first-class container type. `sevenz_metadata` lists header-only entries, sizes, and counts. Encrypted headers skip listing; declared totals are capped. Archives are not unpacked into templates.

WebAssembly modules (`.wasm`) are a first-class type. `wasm_metadata` validates the `\0asm` header and reports version plus capped sections, imports, and exports. Modules are not executed. `.wat` / `.wast` stay source (`Code`).

PEM certificates (`.pem`, `.crt`, `.cer`) are a first-class type. `pem_metadata` inventories blocks and reports subject, issuer, SANs, and expiry. Parsing is text (and optional DER) only — no chain validation. Private-key blocks record the label and that a key is present; key bytes are not copied into metadata or templates.

EML messages (`.eml`) are a first-class type. `eml_metadata` parses MIME headers and reports from, to, subject, date, attachment names, and a short body sketch. Full message bodies and attachment bytes are not dumped. Detection is by extension so `.eml` is not treated as source (`Code`).

If `-i` is a directory, ZahirScan walks files inside it and writes one card per file. `Zarr` `.zarr` store roots stay a single store. `[filter]` ignore rules still apply. Nested walked files with `-o` use path-derived names (`c1/same.txt` → `c1__same.txt.zahirscan.out`) so basenames do not collide; explicit file arguments keep basename output names.

`-s` / `--redact-secrets` is opt-in. When set, likely secrets in template patterns, examples, nested JSON paths, and cheap metadata strings are replaced with `[REDACTED]`. Default JSON is unchanged. `-r` still only redacts paths.

JSON `pattern` strings stay one level deep. Nested objects and arrays may add optional `nested_paths` with dotted keys; empty `nested_paths` is omitted.

## Quick start

```bash
cargo install zahirscan
zahirscan init   # optional: write ~/.config/zahirscan/zahirscan.toml
zahirscan -i application.log -o ./out
zahirscan -i mixed/ -o ./out
```

Without NetCDF: `cargo install zahirscan --no-default-features` (also the recommended library pin when linking from servers without `libnetcdf`). Optional **`ffprobe`** for rich A/V metadata. `.tet` metadata uses [tetration](https://crates.io/crates/tetration) **0.9.x**.

## Documentation

|                                                                                                                     |                                     |
| ------------------------------------------------------------------------------------------------------------------- | ----------------------------------- |
| **[Overview](https://ublx.dev/zahirscan/)**                                                                         | Features, supported formats summary |
| [Install](https://ublx.dev/zahirscan/install)                                                                       | Cargo, features, `init`             |
| [CLI](https://ublx.dev/zahirscan/cli)                                                                               | Flags, output modes, examples       |
| [Supported formats](https://ublx.dev/zahirscan/formats)                                                             | Per-format metadata detail          |
| [Configuration](https://ublx.dev/zahirscan/configuration) · [Architecture](https://ublx.dev/zahirscan/architecture) | Tuning, phases, batching            |
| [Library](https://ublx.dev/zahirscan/library)                                                                       | `extract_zahir`, sinks, streaming   |
| **[API (docs.rs)](https://docs.rs/zahirscan)**                                                                      | Rust types and functions            |
| [CHANGELOG](CHANGELOG.md)                                                                                           | Released versions                   |
| [config.toml](config.toml)                                                                                          | Full config schema (repo)           |

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
