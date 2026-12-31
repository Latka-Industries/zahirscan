//! Unit tests for deterministic secret redaction.

use zahirscan::utils::secret_redaction::{REDACTED_MARKER, redact_secrets};

#[test]
fn redact_secrets_replaces_password_assignment() {
    let out = redact_secrets("login password=hunter2 status=ok");
    assert!(!out.contains("hunter2"), "{out}");
    assert!(out.contains(REDACTED_MARKER), "{out}");
}

#[test]
fn redact_secrets_keeps_placeholder_keys() {
    let out = redact_secrets("ERROR POS_02 password=hunter2");
    assert!(out.contains("POS_02"), "{out}");
    assert!(!out.contains("hunter2"), "{out}");
}

#[test]
fn redact_secrets_covers_listed_detectors() {
    let samples = [
        "contact me at alice@example.com please",
        "Authorization: Bearer abcdefghijklmnop",
        "key AKIAIOSFODNN7EXAMPLE rest",
        "token sk-abcdefghijklmnopqrstuv",
        "jwt eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.signaturexx",
        "-----BEGIN PRIVATE KEY-----\nMIIB\n-----END PRIVATE KEY-----",
        "api_key=sekrit-value",
        "secret: hidden-value",
        "passwd=hunter2",
        "pwd=hunter2",
        "token=abc123xyz",
    ];
    for sample in samples {
        let out = redact_secrets(sample);
        assert!(
            out.contains(REDACTED_MARKER),
            "expected redaction for {sample:?}, got {out:?}"
        );
    }
}

#[test]
fn redact_secrets_is_deterministic() {
    let input = "user alice@example.com password=hunter2 POS_02";
    assert_eq!(redact_secrets(input), redact_secrets(input));
}
