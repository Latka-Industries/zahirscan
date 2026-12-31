//! EML email (`.eml`) metadata extraction.
//!
//! Parses MIME headers with [`mailparse`]. Reports from, to, subject, date, and
//! attachment names. A short body sketch is enough; full message bodies and
//! attachment bytes are not copied into metadata or templates.

use anyhow::Result;
use mailparse::{DispositionType, MailHeaderMap, ParsedMail, parse_mail};

use crate::parsers::ParseResult;
use crate::results::{EmlAttachment, EmlMetadata};

/// Maximum attachment rows emitted in `eml_metadata.attachments`.
const MAX_ATTACHMENTS: usize = 32;
/// Maximum characters stored in `body_preview`.
const MAX_BODY_PREVIEW_CHARS: usize = 240;
/// Maximum filename characters kept on one attachment row.
const MAX_FILENAME_CHARS: usize = 256;

/// Extract EML MIME header metadata.
///
/// Invalid or empty messages still return [`Ok`] with `file_size` set so a
/// misnamed file is reported instead of a size-only fallback.
///
/// # Errors
///
/// Infallible: always returns `Ok`. Parse failures leave header fields unset.
pub fn extract_eml_metadata(content: &[u8], stats: &ParseResult) -> Result<EmlMetadata> {
    Ok(extract_eml_metadata_from_bytes(content, stats.byte_count))
}

fn extract_eml_metadata_from_bytes(content: &[u8], file_size: usize) -> EmlMetadata {
    let mut meta = EmlMetadata {
        file_size: Some(file_size),
        ..EmlMetadata::default()
    };

    let parsed = match parse_mail(content) {
        Ok(parsed) => parsed,
        Err(e) => {
            log::debug!("eml parse failed: {e}");
            return meta;
        }
    };

    meta.from = header_value(&parsed, "From");
    meta.to = header_value(&parsed, "To");
    meta.cc = header_value(&parsed, "Cc");
    meta.subject = header_value(&parsed, "Subject");
    meta.date = header_value(&parsed, "Date");
    meta.message_id = header_value(&parsed, "Message-ID");
    meta.content_type = nonempty(parsed.ctype.mimetype.clone());

    let mut attachments = Vec::new();
    let mut attachment_count = 0usize;
    collect_attachments(&parsed, true, &mut attachments, &mut attachment_count);
    meta.attachment_count = Some(attachment_count);
    if !attachments.is_empty() {
        meta.attachments = Some(attachments);
    }

    meta.body_preview = find_body_preview(&parsed, true);
    meta
}

fn header_value(parsed: &ParsedMail<'_>, name: &str) -> Option<String> {
    parsed.headers.get_first_value(name).and_then(nonempty)
}

fn collect_attachments(
    part: &ParsedMail<'_>,
    is_root: bool,
    out: &mut Vec<EmlAttachment>,
    count: &mut usize,
) {
    if !is_root && is_attachment_part(part) {
        *count += 1;
        if out.len() < MAX_ATTACHMENTS {
            out.push(attachment_from_part(part));
        }
        return;
    }
    for sub in &part.subparts {
        collect_attachments(sub, false, out, count);
    }
}

fn is_attachment_part(part: &ParsedMail<'_>) -> bool {
    let disposition = part.get_content_disposition();
    if disposition.disposition == DispositionType::Attachment {
        return true;
    }
    if disposition
        .params
        .get("filename")
        .is_some_and(|name| !name.trim().is_empty())
    {
        return true;
    }
    let mimetype = part.ctype.mimetype.to_ascii_lowercase();
    if mimetype.starts_with("multipart/") {
        return false;
    }
    part.ctype
        .params
        .get("name")
        .is_some_and(|name| !name.trim().is_empty())
}

fn attachment_from_part(part: &ParsedMail<'_>) -> EmlAttachment {
    let disposition = part.get_content_disposition();
    let filename = disposition
        .params
        .get("filename")
        .cloned()
        .or_else(|| part.ctype.params.get("name").cloned())
        .and_then(nonempty)
        .map(|name| truncate_chars(&name, MAX_FILENAME_CHARS));
    EmlAttachment {
        filename,
        content_type: nonempty(part.ctype.mimetype.clone()),
        size_hint: part.get_body_raw().ok().map(|body| body.len()),
    }
}

fn find_body_preview(part: &ParsedMail<'_>, is_root: bool) -> Option<String> {
    if let Some(preview) = find_preview_by_type(part, is_root, "text/plain", false) {
        return Some(preview);
    }
    find_preview_by_type(part, is_root, "text/html", true)
}

fn find_preview_by_type(
    part: &ParsedMail<'_>,
    is_root: bool,
    mime: &str,
    strip_html: bool,
) -> Option<String> {
    if !is_root && is_attachment_part(part) {
        return None;
    }
    if part.ctype.mimetype.eq_ignore_ascii_case(mime)
        && let Ok(body) = part.get_body()
    {
        let text = if strip_html {
            strip_html_tags(&body)
        } else {
            body
        };
        if let Some(preview) = sketch_text(&text) {
            return Some(preview);
        }
    }
    for sub in &part.subparts {
        if let Some(preview) = find_preview_by_type(sub, false, mime, strip_html) {
            return Some(preview);
        }
    }
    None
}

fn sketch_text(text: &str) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    nonempty(truncate_chars(&collapsed, MAX_BODY_PREVIEW_CHARS))
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        value.to_string()
    } else {
        value.chars().take(max_chars).collect()
    }
}

fn nonempty(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

crate::no_template_mining!(
    extract_eml_templates,
    "EML messages are metadata-only; MIME bodies are not mined into templates."
);
