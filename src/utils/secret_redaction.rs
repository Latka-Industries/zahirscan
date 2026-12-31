//! Deterministic secret redaction for output emission.
//!
//! Applied only when [`RuntimeFlags::redact_secrets`](crate::config::RuntimeFlags::redact_secrets)
//! is on. Mining is unchanged; default JSON stays byte-identical.

use regex::Regex;

use crate::results::{Output, Template};

/// Stable replacement marker for detected secrets.
pub const REDACTED_MARKER: &str = "[REDACTED]";

fn pem_re() -> &'static Regex {
    cached_static!(PEM: Regex = Regex::new(
        r"(?s)-----BEGIN [A-Z0-9 ]+-----.*?-----END [A-Z0-9 ]+-----"
    )
    .expect("pem regex"))
}

fn jwt_re() -> &'static Regex {
    cached_static!(JWT: Regex = Regex::new(
        r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b"
    )
    .expect("jwt regex"))
}

fn bearer_re() -> &'static Regex {
    cached_static!(BEARER: Regex = Regex::new(
        r"(?i)\b(Bearer)(\s+)([A-Za-z0-9._~+/=-]{8,})"
    )
    .expect("bearer regex"))
}

fn assignment_re() -> &'static Regex {
    cached_static!(ASSIGN: Regex = Regex::new(
        r"(?i)\b(password|passwd|pwd|token|api[_-]?key|secret)(\s*[=:]\s*)(\S+)"
    )
    .expect("assignment regex"))
}

fn aws_key_re() -> &'static Regex {
    cached_static!(AWS: Regex = Regex::new(r"\bAKIA[0-9A-Z]{16}\b").expect("aws regex"))
}

fn sk_key_re() -> &'static Regex {
    cached_static!(SK: Regex = Regex::new(r"\bsk-[A-Za-z0-9_-]{16,}\b").expect("sk regex"))
}

fn email_re() -> &'static Regex {
    cached_static!(EMAIL: Regex = Regex::new(
        r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"
    )
    .expect("email regex"))
}

/// Replace likely secrets in `text` with [`REDACTED_MARKER`].
///
/// Detects PEM blocks, JWTs, Bearer tokens, `password=` / `token=` / `api_key=` /
/// `secret=` assignments, `AKIA` access-key IDs, `sk-` keys, and email addresses.
/// Placeholder tokens such as `POS_02` are left unchanged. The scan is deterministic
/// and does not call a model.
#[must_use]
pub fn redact_secrets(text: &str) -> String {
    let mut out = pem_re().replace_all(text, REDACTED_MARKER).into_owned();
    out = jwt_re().replace_all(&out, REDACTED_MARKER).into_owned();
    out = bearer_re()
        .replace_all(&out, format!("$1$2{REDACTED_MARKER}"))
        .into_owned();
    out = assignment_re()
        .replace_all(&out, format!("$1$2{REDACTED_MARKER}"))
        .into_owned();
    out = aws_key_re().replace_all(&out, REDACTED_MARKER).into_owned();
    out = sk_key_re().replace_all(&out, REDACTED_MARKER).into_owned();
    email_re().replace_all(&out, REDACTED_MARKER).into_owned()
}

fn redact_opt(value: &mut Option<String>) {
    if let Some(s) = value.as_mut() {
        *s = redact_secrets(s);
    }
}

fn redact_template(template: &mut Template) {
    template.pattern = redact_secrets(&template.pattern);
    for examples in template.examples.values_mut() {
        for example in examples {
            *example = redact_secrets(example);
        }
    }
    for examples in template.nested_paths.values_mut() {
        for example in examples {
            *example = redact_secrets(example);
        }
    }
}

/// Redact secrets on an already-built [`Output`].
///
/// Rewrites `templates[].pattern`, `templates[].examples[*]`,
/// `templates[].nested_paths[*]`, and cheap metadata string fields that commonly
/// carry secrets (EML headers, HTML title/links, Jupyter cell previews).
/// Placeholder keys such as `POS_02` are not modified.
/// `source` is left to path redaction (`-r` / `redact_paths`).
pub fn redact_output_secrets(output: &mut Output) {
    for template in &mut output.templates {
        redact_template(template);
    }

    if let Some(eml) = output.eml_metadata.as_mut() {
        redact_opt(&mut eml.from);
        redact_opt(&mut eml.to);
        redact_opt(&mut eml.cc);
        redact_opt(&mut eml.subject);
        redact_opt(&mut eml.body_preview);
        if let Some(attachments) = eml.attachments.as_mut() {
            for attachment in attachments {
                redact_opt(&mut attachment.filename);
            }
        }
    }

    if let Some(html) = output.html_metadata.as_mut() {
        redact_opt(&mut html.title);
        redact_opt(&mut html.meta_description);
        for heading in &mut html.headings {
            heading.text = redact_secrets(&heading.text);
        }
        for link in &mut html.links {
            redact_opt(&mut link.href);
            link.text = redact_secrets(&link.text);
        }
    }

    if let Some(jupyter) = output.jupyter_metadata.as_mut() {
        for cell in &mut jupyter.cells {
            redact_opt(&mut cell.preview);
        }
    }

    if let Some(footprint) = output.writing_footprint.as_mut()
        && let Some(svo) = footprint.svo_analysis.as_mut()
    {
        for pivot in &mut svo.common_pivots {
            *pivot = redact_secrets(pivot);
        }
    }
}
