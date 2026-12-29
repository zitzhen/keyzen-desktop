//! WKD lookup hash (draft-koch-openpgp-webkey-service).
//!
//! Only the local part of the address is hashed, lowercased, then encoded with
//! RFC 6189 z-base-32. The published reference vector `joe.doe` produces
//! `iy9q119eutrkn8s1mk4r39qejnbu3n5q`.

use crate::sha;

const ZB32: &[u8; 32] = b"ybndrfg8ejkmcpqxot1uwisza345h769";

pub fn zbase32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ZB32[((acc >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ZB32[((acc << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub struct WkdInfo {
    pub hash: String,
    pub local: String,
    pub domain: String,
}

pub fn wkd_info(email: &str) -> Result<WkdInfo, String> {
    let trimmed = email.trim();
    let at = trimmed
        .rfind('@')
        .ok_or_else(|| "that does not look like an email address".to_string())?;
    let local = trimmed[..at].trim();
    let domain = trimmed[at + 1..].trim();
    if local.is_empty() || domain.is_empty() || local.chars().any(char::is_whitespace) {
        return Err("that does not look like an email address".to_string());
    }
    let local = local.to_lowercase();
    let domain = domain.to_lowercase();
    let digest = sha::sha1(local.as_bytes());
    Ok(WkdInfo {
        hash: zbase32(&digest),
        local,
        domain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wkd_reference_vector() {
        let info = wkd_info("Joe.Doe@example.org").unwrap();
        assert_eq!(info.local, "joe.doe");
        assert_eq!(info.domain, "example.org");
        assert_eq!(info.hash, "iy9q119eutrkn8s1mk4r39qejnbu3n5q");
        assert_eq!(info.hash.len(), 32);
    }

    #[test]
    fn zbase32_pads_the_last_group() {
        assert_eq!(zbase32(b"f"), "ca");
        assert_eq!(zbase32(b"fo"), "c3zo");
        assert_eq!(zbase32(b"foo"), "c3zs6");
    }

    #[test]
    fn rejects_non_addresses() {
        assert!(wkd_info("not-an-address").is_err());
        assert!(wkd_info("@example.org").is_err());
        assert!(wkd_info("joe@").is_err());
    }
}