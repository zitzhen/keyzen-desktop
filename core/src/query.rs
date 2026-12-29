//! Query classification, mirroring `classifySearch()` in the Keyzen worker.
//!
//! Doing this on the client keeps the explanation for an empty or refused
//! result identical to the website's: an 8-digit key ID is refused before any
//! request is made, and a pasted, space-grouped fingerprint is normalised
//! instead of being sent as a full-text search.

use crate::json;

const HEX: &[u8] = b"0123456789abcdefABCDEF";

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| HEX.contains(&b))
}

pub fn classify(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "{\"kind\":\"empty\",\"query\":\"\"}".to_string();
    }

    let compressed: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let hex = compressed
        .strip_prefix("0x")
        .or_else(|| compressed.strip_prefix("0X"))
        .unwrap_or(&compressed);

    if is_hex(hex) {
        let upper = hex.to_ascii_uppercase();
        match upper.len() {
            40 | 64 => {
                return format!(
                    "{{\"kind\":\"fpr\",\"query\":{}}}",
                    json::string(&upper)
                );
            }
            16 => {
                return format!(
                    "{{\"kind\":\"keyid\",\"query\":{}}}",
                    json::string(&upper)
                );
            }
            8 => {
                return format!(
                    "{{\"kind\":\"unsupported\",\"query\":{},\"reason\":\"short-key-id\"}}",
                    json::string(&upper)
                );
            }
            32 => {
                return format!(
                    "{{\"kind\":\"unsupported\",\"query\":{},\"reason\":\"v3-fingerprint\"}}",
                    json::string(&upper)
                );
            }
            _ => {}
        }
    }

    if trimmed.contains('@') && !trimmed.contains(' ') {
        return format!(
            "{{\"kind\":\"email\",\"query\":{}}}",
            json::string(&trimmed.to_lowercase())
        );
    }

    format!(
        "{{\"kind\":\"text\",\"query\":{}}}",
        json::string(trimmed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_grouped_fingerprints_and_strips_0x() {
        let r = classify("0x02b2 e111 7c4f 3ea5 a188 8d17 471e 5c36 3f5a 2934");
        assert!(r.contains("\"kind\":\"fpr\""));
        assert!(r.contains("\"query\":\"02B2E1117C4F3EA5A1888D17471E5C363F5A2934\""));
    }

    #[test]
    fn recognises_key_ids_and_refuses_short_ids() {
        assert!(classify("471E5C363F5A2934").contains("\"kind\":\"keyid\""));
        let short = classify("3F5A2934");
        assert!(short.contains("\"kind\":\"unsupported\""));
        assert!(short.contains("\"reason\":\"short-key-id\""));
        assert!(classify("02B2E1117C4F3EA5A1888D17471E5C36").contains("v3-fingerprint"));
    }

    #[test]
    fn recognises_email_and_text() {
        assert_eq!(
            classify("  Alice@KeyZen.Example "),
            "{\"kind\":\"email\",\"query\":\"alice@keyzen.example\"}"
        );
        assert_eq!(
            classify("Alice Example"),
            "{\"kind\":\"text\",\"query\":\"Alice Example\"}"
        );
        assert_eq!(classify("   "), "{\"kind\":\"empty\",\"query\":\"\"}");
    }
}