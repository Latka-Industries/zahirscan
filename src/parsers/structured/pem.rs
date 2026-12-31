//! PEM / certificate (`.pem`, `.crt`, `.cer`) metadata extraction.
//!
//! Parses PEM text with [`pem`] and X.509 certificates with [`x509_parser`].
//! DER `.cer` / `.crt` is accepted when the file is not UTF-8 PEM.
//! No chain validation, trust store, or signature checks. Private-key blocks
//! record the label and that a key is present; decoded key bytes are dropped.

use anyhow::Result;
use chrono::{SecondsFormat, TimeZone, Utc};
use x509_parser::prelude::{ASN1Time, FromDer, GeneralName, X509Certificate};

use crate::parsers::ParseResult;
use crate::results::{PemBlock, PemMetadata};

/// Maximum block rows emitted in `pem_metadata.blocks`.
const MAX_BLOCKS: usize = 32;
/// Maximum SAN strings kept on one certificate block.
const MAX_SANS: usize = 32;

/// Extract PEM / certificate inventory metadata.
///
/// Invalid or empty PEM still returns [`Ok`] with `block_count: 0` so a misnamed
/// file is reported instead of a size-only fallback.
///
/// # Errors
///
/// Infallible: always returns `Ok`. Parse failures leave certificate fields unset.
pub fn extract_pem_metadata(content: &[u8], stats: &ParseResult) -> Result<PemMetadata> {
    Ok(extract_pem_metadata_from_bytes(content, stats.byte_count))
}

fn extract_pem_metadata_from_bytes(content: &[u8], file_size: usize) -> PemMetadata {
    let mut meta = PemMetadata {
        file_size: Some(file_size),
        ..PemMetadata::default()
    };

    let blocks = if let Ok(text) = std::str::from_utf8(content) {
        parse_pem_text(text)
    } else {
        parse_der_certificate(content)
            .into_iter()
            .collect::<Vec<_>>()
    };

    meta.block_count = Some(blocks.len());
    if !blocks.is_empty() {
        let capped: Vec<PemBlock> = blocks.into_iter().take(MAX_BLOCKS).collect();
        meta.blocks = Some(capped);
    }
    meta
}

fn parse_pem_text(text: &str) -> Vec<PemBlock> {
    match ::pem::parse_many(text.as_bytes()) {
        Ok(pems) if !pems.is_empty() => pems.iter().map(block_from_pem).collect(),
        Ok(_) => scan_pem_labels(text),
        Err(e) => {
            log::debug!("pem parse failed: {e}");
            // Fake or malformed envelopes may not be valid base64; still inventory labels.
            scan_pem_labels(text)
        }
    }
}

fn scan_pem_labels(text: &str) -> Vec<PemBlock> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(label) = pem_boundary_label(trimmed, "-----BEGIN ", "-----") {
            open = Some(label.to_string());
        } else if let Some(label) = pem_boundary_label(trimmed, "-----END ", "-----")
            && open.as_deref() == Some(label)
        {
            blocks.push(block_from_label(label, None));
            open = None;
        }
    }
    blocks
}

fn pem_boundary_label<'a>(line: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    line.strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(suffix))
        .map(str::trim)
        .filter(|label| !label.is_empty())
}

fn block_from_pem(pem: &::pem::Pem) -> PemBlock {
    block_from_label(pem.tag(), Some(pem.contents()))
}

fn block_from_label(label: &str, contents: Option<&[u8]>) -> PemBlock {
    if is_private_key_label(label) {
        return PemBlock {
            label: label.to_string(),
            private_key: true,
            ..PemBlock::default()
        };
    }
    if is_certificate_label(label)
        && let Some(der) = contents
        && let Some(mut block) = parse_der_certificate(der)
    {
        label.clone_into(&mut block.label);
        return block;
    }
    PemBlock {
        label: label.to_string(),
        ..PemBlock::default()
    }
}

fn is_certificate_label(label: &str) -> bool {
    matches!(
        label.to_ascii_uppercase().as_str(),
        "CERTIFICATE" | "TRUSTED CERTIFICATE" | "X509 CERTIFICATE"
    )
}

fn is_private_key_label(label: &str) -> bool {
    label.to_ascii_uppercase().contains("PRIVATE KEY")
}

fn parse_der_certificate(der: &[u8]) -> Option<PemBlock> {
    let (_, cert) = match X509Certificate::from_der(der) {
        Ok(parsed) => parsed,
        Err(e) => {
            log::debug!("x509 DER parse failed: {e}");
            return None;
        }
    };

    let sans = certificate_sans(&cert);
    Some(PemBlock {
        label: "CERTIFICATE".to_string(),
        subject: nonempty(cert.subject().to_string()),
        issuer: nonempty(cert.issuer().to_string()),
        not_before: Some(format_asn1_time(&cert.validity().not_before)),
        not_after: Some(format_asn1_time(&cert.validity().not_after)),
        sans: if sans.is_empty() { None } else { Some(sans) },
        private_key: false,
    })
}

fn certificate_sans(cert: &X509Certificate<'_>) -> Vec<String> {
    let Ok(Some(ext)) = cert.subject_alternative_name() else {
        return Vec::new();
    };
    let mut sans = Vec::new();
    for name in &ext.value.general_names {
        if sans.len() >= MAX_SANS {
            break;
        }
        if let Some(formatted) = format_general_name(name) {
            sans.push(formatted);
        }
    }
    sans
}

fn format_general_name(name: &GeneralName<'_>) -> Option<String> {
    match name {
        GeneralName::DNSName(dns) => Some((*dns).to_string()),
        GeneralName::RFC822Name(email) => Some((*email).to_string()),
        GeneralName::URI(uri) => Some((*uri).to_string()),
        GeneralName::IPAddress(bytes) => format_ip(bytes),
        GeneralName::DirectoryName(dn) => nonempty(dn.to_string()),
        GeneralName::RegisteredID(oid) => Some(oid.to_string()),
        _ => None,
    }
}

fn format_ip(bytes: &[u8]) -> Option<String> {
    match bytes.len() {
        4 => Some(std::net::Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]).to_string()),
        16 => {
            let octets: [u8; 16] = bytes.try_into().ok()?;
            Some(std::net::Ipv6Addr::from(octets).to_string())
        }
        _ => None,
    }
}

fn format_asn1_time(time: &ASN1Time) -> String {
    Utc.timestamp_opt(time.timestamp(), 0).single().map_or_else(
        || time.to_string(),
        |dt| dt.to_rfc3339_opts(SecondsFormat::Secs, true),
    )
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
    extract_pem_templates,
    "PEM and certificate files are metadata-only; bodies are not mined into templates."
);
