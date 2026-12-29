//! Keyzen Desktop protocol core.
//!
//! The Qt front-end owns the window, network transport and settings; this crate
//! owns the protocol knowledge that must stay byte-for-byte compatible with the
//! Keyzen keyserver: query classification, HKP machine-readable index parsing,
//! ASCII armor and OpenPGP key inspection, and the WKD lookup hash.
//!
//! Everything is exposed as a safe Rust API returning JSON documents. The crate
//! has no dependencies, so it builds with a stock Rust toolchain on every
//! platform the desktop app targets.

mod base64;
mod index;
mod json;
mod pgp;
mod query;
mod sha;
mod wkd;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Safe Rust entry points used by the desktop binary. Each one returns a JSON
/// document consumed by the QML backend.
pub fn classify_query(raw: &str) -> String {
    query::classify(raw)
}

pub fn parse_mr_index(body: &str) -> String {
    index::parse_to_json(body)
}

pub fn inspect_key(armored: &str) -> String {
    pgp::inspect_to_json(armored)
}

pub fn armor_public_key_json(data: &[u8]) -> String {
    if let Err(error) = pgp::validate_public_key_bytes(data) {
        return json::error(&format!("not an OpenPGP public key: {error}"));
    }
    let armored = pgp::armor_public_key(data);
    format!("{{\"ok\":true,\"armored\":{}}}", json::string(&armored))
}

pub fn wkd_hash(email: &str) -> String {
    match wkd::wkd_info(email) {
        Ok(info) => format!(
            "{{\"ok\":true,\"hash\":{},\"local\":{},\"domain\":{}}}",
            json::string(&info.hash),
            json::string(&info.local),
            json::string(&info.domain)
        ),
        Err(e) => json::error(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_constant_matches_package() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn wkd_hash_returns_json() {
        let out = wkd_hash("alice@keyzen.example");
        assert!(out.contains("\"ok\":true"));
        assert!(out.contains("\"hash\":\""));
    }

    #[test]
    fn invalid_wkd_email_returns_error() {
        let out = wkd_hash("not-an-email");
        assert!(out.contains("\"ok\":false"));
    }

    #[test]
    fn armor_rejects_arbitrary_bytes() {
        let out = armor_public_key_json(b"not an openpgp public key");
        assert!(out.contains("\"ok\":false"));
        assert!(!out.contains("BEGIN PGP PUBLIC KEY BLOCK"));
    }
}