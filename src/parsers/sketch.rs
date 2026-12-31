//! Shared helpers for compact metadata sketches.
//!
//! Used by the 0.5 structure extractors (code, HTML, Jupyter, EML, PEM) so cap /
//! truncate / skip-empty behavior stays consistent without changing JSON output.

/// Collapse internal whitespace to single spaces (also trims).
pub(crate) fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Truncate `value` to `max_chars` Unicode scalars without splitting UTF-8.
pub(crate) fn truncate_chars(value: &str, max_chars: usize) -> String {
    truncate_chars_flagged(value, max_chars).0
}

/// Truncate `value` and report whether it was shortened.
pub(crate) fn truncate_chars_flagged(value: &str, max_chars: usize) -> (String, bool) {
    if value.chars().count() <= max_chars {
        (value.to_string(), false)
    } else {
        (value.chars().take(max_chars).collect(), true)
    }
}

/// Trim `value` and return [`None`] when the result is empty.
pub(crate) fn nonempty_trimmed(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_chars_keeps_short_strings() {
        assert_eq!(truncate_chars("abc", 8), "abc");
        assert!(!truncate_chars_flagged("abc", 8).1);
    }

    #[test]
    fn truncate_chars_counts_unicode_scalars() {
        let (cut, truncated) = truncate_chars_flagged("αβγδ", 2);
        assert_eq!(cut, "αβ");
        assert!(truncated);
    }

    #[test]
    fn nonempty_trimmed_drops_blank() {
        assert_eq!(nonempty_trimmed("  hi ".to_string()).as_deref(), Some("hi"));
        assert_eq!(nonempty_trimmed("   ".to_string()), None);
    }

    #[test]
    fn collapse_whitespace_joins_runs() {
        assert_eq!(collapse_whitespace("  a\n\tb  c "), "a b c");
    }
}
