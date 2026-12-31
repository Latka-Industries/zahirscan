//! Compact, language-aware code structure sketch.
//!
//! Deterministic line scanner (not a full AST). Caps keep JSON small; the full
//! source is never dumped. Empty lists are omitted by [`crate::results::CodeMetadata`].

use std::sync::LazyLock;

use regex::Regex;

use crate::results::{CodeFunction, CodeType};

/// Max import / include rows kept in the sketch.
pub const MAX_IMPORTS: usize = 32;
/// Max function / method rows kept in the sketch.
pub const MAX_FUNCTIONS: usize = 32;
/// Max type / class / struct / enum rows kept in the sketch.
pub const MAX_TYPES: usize = 24;
/// Max comment / doc excerpts kept in the sketch.
pub const MAX_COMMENTS: usize = 6;
/// Max characters stored for a signature, import, or comment excerpt.
const MAX_ITEM_CHARS: usize = 120;
/// Max source bytes scanned for the sketch (rest of the file is ignored for structure).
const MAX_SCAN_BYTES: usize = 512 * 1024;

/// Extracted sketch plus a truncation flag when any cap was hit.
#[derive(Debug, Default)]
pub struct CodeStructure {
    pub imports: Vec<String>,
    pub functions: Vec<CodeFunction>,
    pub types: Vec<CodeType>,
    pub comments: Vec<String>,
    pub truncated: bool,
}

/// Build a compact structure sketch from UTF-8 source and a Linguist `script_type`.
#[must_use]
pub fn extract_code_structure(source: &str, script_type: &str) -> CodeStructure {
    let scan = if source.len() > MAX_SCAN_BYTES {
        // Stay on a char boundary.
        let mut end = MAX_SCAN_BYTES;
        while end > 0 && !source.is_char_boundary(end) {
            end -= 1;
        }
        &source[..end]
    } else {
        source
    };

    let family = LanguageFamily::from_script_type(script_type);
    let mut sketch = CodeStructure::default();
    if source.len() > MAX_SCAN_BYTES {
        sketch.truncated = true;
    }

    let mut comment_state = CommentState::default();
    let mut seen_code = false;
    let mut pending_use = String::new();
    let mut in_docstring = false;
    let mut docstring_buf = String::new();

    for (idx, raw_line) in scan.lines().enumerate() {
        let line = if idx == 0 {
            raw_line.strip_prefix('\u{feff}').unwrap_or(raw_line)
        } else {
            raw_line
        };

        if idx == 0 && line.trim_start().starts_with("#!") {
            continue;
        }

        if family == LanguageFamily::Python
            && handle_python_docstring(
                line,
                &mut in_docstring,
                &mut docstring_buf,
                &mut sketch,
                seen_code,
            )
        {
            continue;
        }

        let (code, comment) = split_code_and_comment(line, family, &mut comment_state);
        if let Some(text) = comment
            && sketch.comments.len() < MAX_COMMENTS
            && (!seen_code || sketch.comments.is_empty())
        {
            push_unique_capped(
                &mut sketch.comments,
                text,
                MAX_COMMENTS,
                &mut sketch.truncated,
            );
        }

        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        seen_code = true;

        if !pending_use.is_empty() {
            pending_use.push(' ');
            pending_use.push_str(trimmed);
            if trimmed.contains(';') || family != LanguageFamily::Rust {
                record_import(&compact_import(&pending_use, family), &mut sketch);
                pending_use.clear();
            }
            continue;
        }

        if family == LanguageFamily::Rust && is_rust_use_start(trimmed) && !trimmed.contains(';') {
            pending_use.push_str(trimmed);
            continue;
        }

        match_line(trimmed, family, &mut sketch);
    }

    if !pending_use.is_empty() {
        record_import(&compact_import(&pending_use, family), &mut sketch);
    }
    if in_docstring && !docstring_buf.is_empty() {
        push_unique_capped(
            &mut sketch.comments,
            truncate_item(docstring_buf.trim()),
            MAX_COMMENTS,
            &mut sketch.truncated,
        );
    }

    sketch
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LanguageFamily {
    Python,
    Rust,
    JsTs,
    CLike,
    Go,
    Jvm,
    Ruby,
    Php,
    Shell,
    Lua,
    Perl,
    Haskell,
    Pkl,
    Generic,
}

impl LanguageFamily {
    fn from_script_type(script_type: &str) -> Self {
        match script_type {
            "python" | "cython" | "starlark" => Self::Python,
            "rust" => Self::Rust,
            "javascript" | "typescript" | "jsx" | "tsx" | "vue" | "coffeescript" => Self::JsTs,
            "c" | "c++" | "cpp" | "objective-c" | "objective-c++" | "cuda" | "opencl" => {
                Self::CLike
            }
            "go" => Self::Go,
            "java" | "kotlin" | "scala" | "c#" | "csharp" | "swift" | "dart" => Self::Jvm,
            "ruby" => Self::Ruby,
            "php" => Self::Php,
            "shell" | "bash" | "zsh" | "fish" | "powershell" | "batchfile" => Self::Shell,
            "lua" => Self::Lua,
            "perl" | "raku" => Self::Perl,
            "haskell" => Self::Haskell,
            "pkl" => Self::Pkl,
            _ => Self::Generic,
        }
    }
}

#[derive(Default)]
struct CommentState {
    in_block: bool,
    block_end: &'static str,
}

fn handle_python_docstring(
    line: &str,
    in_docstring: &mut bool,
    buf: &mut String,
    sketch: &mut CodeStructure,
    seen_code: bool,
) -> bool {
    let trimmed = line.trim();
    if *in_docstring {
        if let Some(end) = find_triple_end(trimmed) {
            buf.push(' ');
            buf.push_str(trimmed[..end].trim());
            *in_docstring = false;
            if !seen_code {
                push_unique_capped(
                    &mut sketch.comments,
                    truncate_item(buf.trim()),
                    MAX_COMMENTS,
                    &mut sketch.truncated,
                );
            }
            buf.clear();
        } else {
            if !buf.is_empty() {
                buf.push(' ');
            }
            buf.push_str(trimmed);
        }
        return true;
    }
    if !seen_code && (trimmed.starts_with("\"\"\"") || trimmed.starts_with("'''")) {
        let quote = &trimmed[..3];
        let rest = &trimmed[3..];
        if let Some(end) = rest.find(quote) {
            let text = rest[..end].trim();
            if !text.is_empty() {
                push_unique_capped(
                    &mut sketch.comments,
                    truncate_item(text),
                    MAX_COMMENTS,
                    &mut sketch.truncated,
                );
            }
        } else {
            *in_docstring = true;
            buf.clear();
            buf.push_str(rest.trim());
        }
        return true;
    }
    false
}

fn find_triple_end(s: &str) -> Option<usize> {
    s.find("\"\"\"").or_else(|| s.find("'''"))
}

fn split_code_and_comment(
    line: &str,
    family: LanguageFamily,
    state: &mut CommentState,
) -> (String, Option<String>) {
    if state.in_block {
        if let Some(end) = line.find(state.block_end) {
            state.in_block = false;
            let comment = line[..end].trim();
            let rest = &line[end + state.block_end.len()..];
            let (code, _) = split_code_and_comment(rest, family, state);
            let excerpt = if comment.is_empty() {
                None
            } else {
                Some(truncate_item(comment.trim_start_matches('*').trim()))
            };
            return (code, excerpt);
        }
        let excerpt = {
            let t = line.trim().trim_start_matches('*').trim();
            if t.is_empty() {
                None
            } else {
                Some(truncate_item(t))
            }
        };
        return (String::new(), excerpt);
    }

    match family {
        LanguageFamily::Python
        | LanguageFamily::Shell
        | LanguageFamily::Ruby
        | LanguageFamily::Perl
        | LanguageFamily::Pkl => split_hash_comment(line),
        LanguageFamily::Lua | LanguageFamily::Haskell => split_dash_comment(line, family, state),
        _ => split_c_comment(line, state),
    }
}

fn split_hash_comment(line: &str) -> (String, Option<String>) {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && (in_single || in_double) {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if b == b'#' && !in_single && !in_double {
            let code = line[..i].to_string();
            let comment = line[i + 1..].trim();
            return (
                code,
                if comment.is_empty() {
                    None
                } else {
                    Some(truncate_item(comment))
                },
            );
        }
        i += 1;
    }
    (line.to_string(), None)
}

fn split_dash_comment(
    line: &str,
    family: LanguageFamily,
    state: &mut CommentState,
) -> (String, Option<String>) {
    if family == LanguageFamily::Haskell
        && let Some(start) = line.find("{-")
    {
        let before = &line[..start];
        if let Some(end) = line[start + 2..].find("-}") {
            let comment = line[start + 2..start + 2 + end].trim();
            let rest = &line[start + 2 + end + 2..];
            let (code_rest, _) = split_dash_comment(rest, family, state);
            return (
                format!("{before}{code_rest}"),
                if comment.is_empty() {
                    None
                } else {
                    Some(truncate_item(comment))
                },
            );
        }
        state.in_block = true;
        state.block_end = "-}";
        let comment = line[start + 2..].trim();
        return (
            before.to_string(),
            if comment.is_empty() {
                None
            } else {
                Some(truncate_item(comment))
            },
        );
    }
    if let Some(start) = find_unquoted(line, "--") {
        let comment = line[start + 2..].trim();
        return (
            line[..start].to_string(),
            if comment.is_empty() {
                None
            } else {
                Some(truncate_item(comment))
            },
        );
    }
    (line.to_string(), None)
}

fn split_c_comment(line: &str, state: &mut CommentState) -> (String, Option<String>) {
    if let Some(start) = find_unquoted(line, "/*") {
        let before = line[..start].to_string();
        if let Some(end) = line[start + 2..].find("*/") {
            let comment = line[start + 2..start + 2 + end]
                .trim()
                .trim_start_matches('*')
                .trim();
            let rest = &line[start + 2 + end + 2..];
            let (code_rest, later) = split_c_comment(rest, state);
            let excerpt = if comment.is_empty() {
                later
            } else {
                Some(truncate_item(comment))
            };
            return (format!("{before}{code_rest}"), excerpt);
        }
        state.in_block = true;
        state.block_end = "*/";
        let comment = line[start + 2..].trim().trim_start_matches('*').trim();
        return (
            before,
            if comment.is_empty() {
                None
            } else {
                Some(truncate_item(comment))
            },
        );
    }
    if let Some(start) = find_unquoted(line, "//") {
        let mut comment = line[start + 2..].trim();
        comment = comment
            .trim_start_matches('/')
            .trim_start_matches('!')
            .trim();
        return (
            line[..start].to_string(),
            if comment.is_empty() {
                None
            } else {
                Some(truncate_item(comment))
            },
        );
    }
    (line.to_string(), None)
}

fn find_unquoted(line: &str, needle: &str) -> Option<usize> {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let n = needle.as_bytes();
    let mut i = 0;
    while i + n.len() <= bytes.len() {
        let b = bytes[i];
        if b == b'\\' && (in_single || in_double) {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double && bytes[i..].starts_with(n) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn match_line(trimmed: &str, family: LanguageFamily, sketch: &mut CodeStructure) {
    if let Some(import) = match_import(trimmed, family) {
        record_import(&import, sketch);
    }
    if let Some(ty) = match_type(trimmed, family) {
        record_type(ty, sketch);
    }
    if let Some(func) = match_function(trimmed, family) {
        record_function(func, sketch);
    }
}

fn match_import(trimmed: &str, family: LanguageFamily) -> Option<String> {
    match family {
        LanguageFamily::Python => match_python_import(trimmed),
        LanguageFamily::Rust => match_rust_import(trimmed),
        LanguageFamily::JsTs => match_js_import(trimmed),
        LanguageFamily::CLike => match_c_include(trimmed),
        LanguageFamily::Go => match_go_import(trimmed),
        LanguageFamily::Jvm => match_jvm_import(trimmed),
        LanguageFamily::Ruby => match_ruby_import(trimmed),
        LanguageFamily::Php => match_php_import(trimmed),
        LanguageFamily::Lua => match_lua_import(trimmed),
        LanguageFamily::Perl => match_perl_import(trimmed),
        LanguageFamily::Haskell => match_haskell_import(trimmed),
        LanguageFamily::Pkl => match_pkl_import(trimmed),
        LanguageFamily::Shell => None,
        LanguageFamily::Generic => match_generic_import(trimmed),
    }
}

fn match_python_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:from\s+(\S+)\s+import\s+(.+)|import\s+(.+))$").expect("python import re")
    });
    let caps = RE.captures(trimmed)?;
    if let (Some(module), Some(names)) = (caps.get(1), caps.get(2)) {
        Some(truncate_item(&format!(
            "from {} import {}",
            module.as_str(),
            names.as_str().trim_end_matches('\\').trim()
        )))
    } else {
        caps.get(3)
            .map(|m| truncate_item(&format!("import {}", m.as_str().trim())))
    }
}

fn match_rust_import(trimmed: &str) -> Option<String> {
    if is_rust_use_start(trimmed) {
        Some(compact_import(trimmed, LanguageFamily::Rust))
    } else if let Some(rest) = trimmed.strip_prefix("extern crate ") {
        Some(truncate_item(rest.trim_end_matches(';').trim()))
    } else if let Some(rest) = trimmed.strip_prefix("mod ") {
        let name = rest.trim_end_matches(';').trim_end_matches('{').trim();
        if is_ident(name) {
            Some(format!("mod {name}"))
        } else {
            None
        }
    } else {
        None
    }
}

fn is_rust_use_start(trimmed: &str) -> bool {
    trimmed.starts_with("use ")
        || trimmed.starts_with("pub use ")
        || trimmed.starts_with("pub(crate) use ")
        || trimmed.starts_with("pub(super) use ")
}

fn match_js_import(trimmed: &str) -> Option<String> {
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"^(?:import\s+(?:type\s+)?(?:.+?\s+from\s+)?|export\s+.+\s+from\s+)['"]([^'"]+)['"]"#,
        )
        .expect("js import re")
    });
    static REQUIRE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"require\(\s*['"]([^'"]+)['"]\s*\)"#).expect("js require re")
    });
    if let Some(caps) = IMPORT.captures(trimmed) {
        return caps.get(1).map(|m| truncate_item(m.as_str()));
    }
    REQUIRE
        .captures(trimmed)
        .and_then(|c| c.get(1).map(|m| truncate_item(m.as_str())))
}

fn match_c_include(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^#\s*include\s*([<"][^>"]+[>"])"#).expect("c include re"));
    RE.captures(trimmed)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn match_go_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^(?:import\s+)?(?:\w+\s+)?"([^"]+)""#).expect("go import"));
    if trimmed == "import (" || trimmed == "import(" {
        return None;
    }
    if trimmed.starts_with("import ") || trimmed.starts_with('"') {
        RE.captures(trimmed)
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
    } else {
        None
    }
}

fn match_jvm_import(trimmed: &str) -> Option<String> {
    if let Some(rest) = trimmed
        .strip_prefix("import ")
        .or_else(|| trimmed.strip_prefix("using "))
        .or_else(|| trimmed.strip_prefix("package "))
    {
        let item = rest.trim_end_matches(';').trim();
        if item.is_empty() || item == "{" {
            None
        } else {
            Some(truncate_item(item))
        }
    } else {
        None
    }
}

fn match_ruby_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^(?:require|require_relative|load)\s+['"]([^'"]+)['"]"#).expect("ruby import")
    });
    RE.captures(trimmed)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn match_php_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"^(?:require|require_once|include|include_once)\s*\(?\s*['"]([^'"]+)['"]|^(?:use)\s+([^;]+);"#,
        )
        .expect("php import")
    });
    let caps = RE.captures(trimmed)?;
    caps.get(1)
        .or_else(|| caps.get(2))
        .map(|m| truncate_item(m.as_str().trim()))
}

fn match_lua_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"require\s*\(?\s*['"]([^'"]+)['"]"#).expect("lua require"));
    RE.captures(trimmed)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn match_perl_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:use|require)\s+([A-Za-z0-9_:]+)").expect("perl use"));
    RE.captures(trimmed)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn match_haskell_import(trimmed: &str) -> Option<String> {
    trimmed
        .strip_prefix("import ")
        .map(|rest| truncate_item(rest.trim()))
}

fn match_pkl_import(trimmed: &str) -> Option<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^(?:import|amends|extends)\s+"([^"]+)""#).expect("pkl import")
    });
    RE.captures(trimmed)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
}

fn match_generic_import(trimmed: &str) -> Option<String> {
    match_python_import(trimmed)
        .or_else(|| match_rust_import(trimmed))
        .or_else(|| match_js_import(trimmed))
        .or_else(|| match_c_include(trimmed))
        .or_else(|| match_jvm_import(trimmed))
        .or_else(|| match_ruby_import(trimmed))
}

fn match_type(trimmed: &str, family: LanguageFamily) -> Option<CodeType> {
    match family {
        LanguageFamily::Python => match_keyword_type(trimmed, &[("class", "class")]),
        LanguageFamily::Rust => match_keyword_type(
            trimmed,
            &[
                ("struct", "struct"),
                ("enum", "enum"),
                ("trait", "trait"),
                ("union", "union"),
                ("type", "type"),
            ],
        ),
        LanguageFamily::JsTs => match_keyword_type(
            trimmed,
            &[
                ("class", "class"),
                ("interface", "interface"),
                ("type", "type"),
                ("enum", "enum"),
            ],
        ),
        LanguageFamily::CLike => match_keyword_type(
            trimmed,
            &[
                ("struct", "struct"),
                ("class", "class"),
                ("enum", "enum"),
                ("union", "union"),
            ],
        ),
        LanguageFamily::Go => match_go_type(trimmed),
        LanguageFamily::Jvm => match_keyword_type(
            trimmed,
            &[
                ("class", "class"),
                ("interface", "interface"),
                ("enum", "enum"),
                ("struct", "struct"),
                ("record", "record"),
                ("trait", "trait"),
                ("object", "object"),
            ],
        ),
        LanguageFamily::Ruby => {
            match_keyword_type(trimmed, &[("class", "class"), ("module", "module")])
        }
        LanguageFamily::Php => match_keyword_type(
            trimmed,
            &[
                ("class", "class"),
                ("interface", "interface"),
                ("trait", "trait"),
                ("enum", "enum"),
            ],
        ),
        LanguageFamily::Pkl => {
            match_keyword_type(trimmed, &[("class", "class"), ("typealias", "type")])
        }
        LanguageFamily::Haskell => match_keyword_type(
            trimmed,
            &[
                ("data", "data"),
                ("newtype", "newtype"),
                ("type", "type"),
                ("class", "class"),
            ],
        ),
        LanguageFamily::Lua | LanguageFamily::Perl | LanguageFamily::Shell => None,
        LanguageFamily::Generic => match_keyword_type(
            trimmed,
            &[
                ("class", "class"),
                ("struct", "struct"),
                ("enum", "enum"),
                ("interface", "interface"),
                ("trait", "trait"),
                ("type", "type"),
            ],
        ),
    }
}

fn match_go_type(trimmed: &str) -> Option<CodeType> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^type\s+([A-Za-z_][A-Za-z0-9_]*)\s+(struct|interface|.+)").expect("go type")
    });
    let caps = RE.captures(trimmed)?;
    let name = caps.get(1)?.as_str().to_string();
    let kind_raw = caps.get(2)?.as_str();
    let kind = if kind_raw.starts_with("struct") {
        "struct"
    } else if kind_raw.starts_with("interface") {
        "interface"
    } else {
        "type"
    };
    Some(CodeType {
        name,
        kind: Some(kind.to_string()),
    })
}

fn match_keyword_type(trimmed: &str, keywords: &[(&str, &str)]) -> Option<CodeType> {
    let stripped = strip_modifiers(trimmed);
    for (kw, kind) in keywords {
        if let Some(rest) = stripped.strip_prefix(kw)
            && rest.starts_with(|c: char| c.is_whitespace() || c == '<')
        {
            let name = take_ident(rest.trim_start().trim_start_matches('<').trim_start())?;
            // `type` as a keyword is noisy in generic mode if it is just the English word;
            // require a following identifier, which take_ident already does.
            if *kw == "type" && name == "of" {
                return None;
            }
            return Some(CodeType {
                name,
                kind: Some((*kind).to_string()),
            });
        }
    }
    None
}

fn match_function(trimmed: &str, family: LanguageFamily) -> Option<CodeFunction> {
    match family {
        LanguageFamily::Python => match_python_fn(trimmed),
        LanguageFamily::Rust => match_rust_fn(trimmed),
        LanguageFamily::JsTs => match_js_fn(trimmed),
        LanguageFamily::Go => match_go_fn(trimmed),
        LanguageFamily::Ruby => match_ruby_fn(trimmed),
        LanguageFamily::Php => match_php_fn(trimmed),
        LanguageFamily::Lua => match_lua_fn(trimmed),
        LanguageFamily::Perl => match_perl_fn(trimmed),
        LanguageFamily::Shell => match_shell_fn(trimmed),
        LanguageFamily::Haskell => match_haskell_fn(trimmed),
        LanguageFamily::Pkl => match_pkl_fn(trimmed),
        LanguageFamily::CLike | LanguageFamily::Jvm => match_c_like_fn(trimmed),
        LanguageFamily::Generic => match_python_fn(trimmed)
            .or_else(|| match_rust_fn(trimmed))
            .or_else(|| match_js_fn(trimmed))
            .or_else(|| match_go_fn(trimmed))
            .or_else(|| match_c_like_fn(trimmed)),
    }
}

fn match_python_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:async\s+)?def\s+([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)$").expect("py def")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps
            .get(2)
            .map(|m| truncate_item(m.as_str().trim_end_matches(':').trim())),
    })
}

fn match_rust_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:"[^"]+"\s+)?)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)?$"#,
        )
        .expect("rust fn")
    });
    let stripped = strip_modifiers(trimmed);
    let caps = RE.captures(stripped).or_else(|| RE.captures(trimmed))?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps
            .get(2)
            .map(|m| truncate_item(m.as_str().trim_end_matches('{').trim())),
    })
}

fn match_js_fn(trimmed: &str) -> Option<CodeFunction> {
    static FN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s*\*?\s*([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)?$",
        )
        .expect("js function")
    });
    static ARROW: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_][A-Za-z0-9_]*)\s*=>",
        )
        .expect("js arrow")
    });
    if let Some(caps) = FN.captures(trimmed) {
        return Some(CodeFunction {
            name: caps.get(1)?.as_str().to_string(),
            signature: caps
                .get(2)
                .map(|m| truncate_item(m.as_str().trim_end_matches('{').trim())),
        });
    }
    ARROW
        .captures(trimmed)
        .map(|caps| CodeFunction {
            name: caps
                .get(1)
                .map(|m| m.as_str().to_string())
                .unwrap_or_default(),
            signature: None,
        })
        .filter(|f| !f.name.is_empty())
}

fn match_go_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^func\s+(?:\([^)]+\)\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)?$")
            .expect("go func")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps
            .get(2)
            .map(|m| truncate_item(m.as_str().trim_end_matches('{').trim())),
    })
}

fn match_ruby_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^def\s+(?:self\.)?([A-Za-z_][A-Za-z0-9_]*[?!]?)\s*(\(.*)?$").expect("ruby def")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps.get(2).map(|m| truncate_item(m.as_str())),
    })
}

fn match_php_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:(?:public|protected|private|static|final|abstract)\s+)*function\s+&?([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)?$",
        )
        .expect("php function")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps
            .get(2)
            .map(|m| truncate_item(m.as_str().trim_end_matches('{').trim())),
    })
}

fn match_lua_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:local\s+)?function\s+([A-Za-z_][A-Za-z0-9_.:]*)\s*(\(.*)?$")
            .expect("lua fn")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps.get(2).map(|m| truncate_item(m.as_str())),
    })
}

fn match_perl_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^sub\s+([A-Za-z_][A-Za-z0-9_]*)").expect("perl sub"));
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: None,
    })
}

fn match_shell_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:function\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*\(\s*\)\s*\{?").expect("shell fn")
    });
    let caps = RE.captures(trimmed)?;
    let name = caps.get(1)?.as_str();
    if is_control_keyword(name) {
        return None;
    }
    Some(CodeFunction {
        name: name.to_string(),
        signature: Some("()".to_string()),
    })
}

fn match_haskell_fn(trimmed: &str) -> Option<CodeFunction> {
    // Top-level binding: `name ::` or `name args =`
    static SIG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([a-z_][A-Za-z0-9_']*)\s*::\s*(.+)$").expect("hs sig"));
    let caps = SIG.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps.get(2).map(|m| truncate_item(m.as_str())),
    })
}

fn match_pkl_fn(trimmed: &str) -> Option<CodeFunction> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:function|local function)\s+([A-Za-z_][A-Za-z0-9_]*)\s*(\(.*)?$")
            .expect("pkl fn")
    });
    let caps = RE.captures(trimmed)?;
    Some(CodeFunction {
        name: caps.get(1)?.as_str().to_string(),
        signature: caps.get(2).map(|m| truncate_item(m.as_str())),
    })
}

fn match_c_like_fn(trimmed: &str) -> Option<CodeFunction> {
    // Skip declarations that are clearly control flow or preprocessor.
    if trimmed.starts_with('#') {
        return None;
    }
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:[\w:<>,\*&\[\]\s]+)\s+([A-Za-z_~][A-Za-z0-9_]*)\s*(\([^;]*\))\s*(?:const)?\s*\{?\s*$",
        )
        .expect("c fn")
    });
    let caps = RE.captures(trimmed)?;
    let name = caps.get(1)?.as_str();
    if is_control_keyword(name) || name == "operator" {
        return None;
    }
    // Require at least one type-like token before the name (avoid `foo()` calls as statements... still possible).
    let before = trimmed[..caps.get(1)?.start()].trim();
    if before.is_empty() || is_control_keyword(before) {
        return None;
    }
    Some(CodeFunction {
        name: name.to_string(),
        signature: caps.get(2).map(|m| truncate_item(m.as_str())),
    })
}

fn strip_modifiers(trimmed: &str) -> &str {
    let mut s = trimmed;
    loop {
        let next = s
            .strip_prefix("pub(crate) ")
            .or_else(|| s.strip_prefix("pub(super) "))
            .or_else(|| s.strip_prefix("pub "))
            .or_else(|| s.strip_prefix("export "))
            .or_else(|| s.strip_prefix("default "))
            .or_else(|| s.strip_prefix("public "))
            .or_else(|| s.strip_prefix("private "))
            .or_else(|| s.strip_prefix("protected "))
            .or_else(|| s.strip_prefix("internal "))
            .or_else(|| s.strip_prefix("static "))
            .or_else(|| s.strip_prefix("abstract "))
            .or_else(|| s.strip_prefix("final "))
            .or_else(|| s.strip_prefix("sealed "))
            .or_else(|| s.strip_prefix("open "))
            .or_else(|| s.strip_prefix("async "))
            .or_else(|| s.strip_prefix("unsafe "))
            .or_else(|| s.strip_prefix("partial "))
            .or_else(|| s.strip_prefix("readonly "));
        match next {
            Some(rest) => s = rest,
            None => return s,
        }
    }
}

fn take_ident(s: &str) -> Option<String> {
    let mut chars = s.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let mut name = String::new();
    name.push(first);
    for c in chars {
        if c.is_ascii_alphanumeric() || c == '_' {
            name.push(c);
        } else {
            break;
        }
    }
    Some(name)
}

fn is_ident(s: &str) -> bool {
    take_ident(s).as_deref() == Some(s)
}

fn is_control_keyword(s: &str) -> bool {
    matches!(
        s,
        "if" | "for"
            | "while"
            | "switch"
            | "catch"
            | "return"
            | "sizeof"
            | "typeof"
            | "new"
            | "delete"
            | "elif"
            | "else"
            | "match"
            | "when"
            | "foreach"
            | "using"
            | "lock"
            | "fixed"
    )
}

fn compact_import(raw: &str, family: LanguageFamily) -> String {
    let mut s = raw.trim().trim_end_matches(';').trim().to_string();
    if family == LanguageFamily::Rust {
        s = s
            .strip_prefix("pub(crate) ")
            .or_else(|| s.strip_prefix("pub(super) "))
            .or_else(|| s.strip_prefix("pub "))
            .unwrap_or(&s)
            .to_string();
        s = s.strip_prefix("use ").unwrap_or(&s).to_string();
    }
    truncate_item(&collapse_ws(&s))
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_item(s: &str) -> String {
    let collapsed = collapse_ws(s);
    if collapsed.chars().count() <= MAX_ITEM_CHARS {
        collapsed
    } else {
        collapsed.chars().take(MAX_ITEM_CHARS).collect()
    }
}

fn record_import(item: &str, sketch: &mut CodeStructure) {
    if item.is_empty() {
        return;
    }
    push_unique_capped(
        &mut sketch.imports,
        item.to_string(),
        MAX_IMPORTS,
        &mut sketch.truncated,
    );
}

fn record_function(func: CodeFunction, sketch: &mut CodeStructure) {
    if func.name.is_empty() {
        return;
    }
    if sketch.functions.iter().any(|f| f.name == func.name) {
        return;
    }
    if sketch.functions.len() >= MAX_FUNCTIONS {
        sketch.truncated = true;
        return;
    }
    sketch.functions.push(func);
}

fn record_type(ty: CodeType, sketch: &mut CodeStructure) {
    if ty.name.is_empty() {
        return;
    }
    if sketch.types.iter().any(|t| t.name == ty.name) {
        return;
    }
    if sketch.types.len() >= MAX_TYPES {
        sketch.truncated = true;
        return;
    }
    sketch.types.push(ty);
}

fn push_unique_capped(list: &mut Vec<String>, item: String, cap: usize, truncated: &mut bool) {
    if item.is_empty() {
        return;
    }
    if list.iter().any(|existing| existing == &item) {
        return;
    }
    if list.len() >= cap {
        *truncated = true;
        return;
    }
    list.push(item);
}
