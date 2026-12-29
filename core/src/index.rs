//! Parser for the HKP machine-readable index (`op=index&options=mr`).
//!
//! The worker only emits `uid:` lines for identities whose address has been
//! confirmed. A `pub:` line without any `uid:` line is therefore an unverified
//! key: it exists and can be fetched by fingerprint, but nothing it claims
//! about its owner has been proven.

use crate::json;

pub struct Uid {
    pub uid: String,
    pub created: Option<u64>,
    pub expires: Option<u64>,
    pub revoked: bool,
    pub expired: bool,
}

pub struct Key {
    pub fpr: String,
    pub algo: Option<u64>,
    pub bits: Option<u64>,
    pub created: Option<u64>,
    pub expires: Option<u64>,
    pub revoked: bool,
    pub expired: bool,
    pub verified: bool,
    pub uids: Vec<Uid>,
}

fn number(field: Option<&&str>) -> Option<u64> {
    let s = field?.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

/// Reverse the percent-escaping the server applies to `uid:` lines.
pub fn unescape_uid(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse(body: &str) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("info:") {
            continue;
        }
        let f: Vec<&str> = line.split(':').collect();
        match f[0] {
            "pub" => {
                let flags = f.get(6).copied().unwrap_or("");
                keys.push(Key {
                    fpr: f.get(1).copied().unwrap_or("").to_ascii_uppercase(),
                    algo: number(f.get(2)),
                    bits: number(f.get(3)),
                    created: number(f.get(4)),
                    expires: number(f.get(5)),
                    revoked: flags.contains('r'),
                    expired: flags.contains('e'),
                    verified: false,
                    uids: Vec::new(),
                });
            }
            "uid" => {
                if let Some(key) = keys.last_mut() {
                    let flags = f.get(4).copied().unwrap_or("");
                    key.uids.push(Uid {
                        uid: unescape_uid(f.get(1).copied().unwrap_or("")),
                        created: number(f.get(2)),
                        expires: number(f.get(3)),
                        revoked: flags.contains('r'),
                        expired: flags.contains('e'),
                    });
                    key.verified = true;
                }
            }
            _ => {}
        }
    }
    keys
}

fn uid_json(u: &Uid) -> String {
    format!(
        "{{\"uid\":{},\"created\":{},\"expires\":{},\"revoked\":{},\"expired\":{}}}",
        json::string(&u.uid),
        json::opt_u64(u.created),
        json::opt_u64(u.expires),
        json::boolean(u.revoked),
        json::boolean(u.expired)
    )
}

fn key_json(k: &Key) -> String {
    let uids: Vec<String> = k.uids.iter().map(uid_json).collect();
    format!(
        "{{\"fpr\":{},\"algo\":{},\"bits\":{},\"created\":{},\"expires\":{},\"revoked\":{},\"expired\":{},\"verified\":{},\"uids\":[{}]}}",
        json::string(&k.fpr),
        json::opt_u64(k.algo),
        json::opt_u64(k.bits),
        json::opt_u64(k.created),
        json::opt_u64(k.expires),
        json::boolean(k.revoked),
        json::boolean(k.expired),
        json::boolean(k.verified),
        uids.join(",")
    )
}

pub fn parse_to_json(body: &str) -> String {
    let keys = parse(body);
    let items: Vec<String> = keys.iter().map(key_json).collect();
    format!("{{\"ok\":true,\"keys\":[{}]}}", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pub_and_uid_lines_with_flags() {
        let body = "info:1:2\n\
pub:02B2E1117C4F3EA5A1888D17471E5C363F5A2934:22:255:1796838604::e\n\
uid:Keyzen%20Test%20%3Ctest@keyzen.example%3E:1796838604::\n\
pub:7A6475BC95AF88AD357FABEEF05ECB6CC6721581:1:2048:1796838604:1859910604:r\n";
        let keys = parse(body);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].fpr, "02B2E1117C4F3EA5A1888D17471E5C363F5A2934");
        assert_eq!(keys[0].algo, Some(22));
        assert_eq!(keys[0].bits, Some(255));
        assert!(keys[0].verified);
        assert!(keys[0].expired);
        assert_eq!(keys[0].uids[0].uid, "Keyzen Test <test@keyzen.example>");
        assert!(keys[1].revoked);
        assert!(!keys[1].verified);
        assert!(keys[1].uids.is_empty());
    }

    #[test]
    fn unescapes_utf8_user_ids() {
        assert_eq!(
            unescape_uid("M%C3%BCller%3A %E4%B8%AD%E6%96%87"),
            "Müller: 中文"
        );
        assert_eq!(unescape_uid("100% sure"), "100% sure");
    }

    #[test]
    fn empty_index_produces_no_keys() {
        let out = parse_to_json("info:1:0\n");
        assert_eq!(out, "{\"ok\":true,\"keys\":[]}");
    }
}