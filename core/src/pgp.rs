//! OpenPGP *public* key inspection for the submit flow.
//!
//! This is deliberately not a crypto library. It decodes ASCII armor, walks
//! packets, computes fingerprints, and reads self-signature metadata so the app
//! can show the user exactly what they are about to upload (and refuse a
//! private key block before it can leave the machine). The keyserver performs
//! the real cryptographic verification; the parsing rules here mirror the
//! worker's `parseKey()` so both sides agree on fingerprints and user IDs.

use crate::{base64, json, sha};

const SUBC_CREATED_AT: u8 = 2;
const SUBC_KEY_EXPIRE: u8 = 9;
const SUBC_ISSUER_KEYID: u8 = 16;
const SUBC_ISSUER_FPR: u8 = 33;

const SIGTYPE_UID_REVOKE: u8 = 0x30;
const SIGTYPE_DIRECT: u8 = 0x1f;
const SIGTYPE_KEY_REVOKE: u8 = 0x20;
const SIGTYPE_SUBKEY_REVOKE: u8 = 0x28;

// ---------------------------------------------------------------------------
// ASCII armor
// ---------------------------------------------------------------------------

struct ArmorBlock {
    kind: String,
    data: Vec<u8>,
}

fn looks_like_header(line: &str) -> bool {
    let Some(pos) = line.find(':') else {
        return false;
    };
    if pos == 0 || !line.as_bytes()[0].is_ascii_alphabetic() {
        return false;
    }
    if !line[..pos]
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return false;
    }
    line[pos + 1..].starts_with(' ')
}

fn finish_block(kind: &str, body: &str, crc: Option<&str>) -> Result<ArmorBlock, String> {
    if body.is_empty() {
        return Err("empty armor".to_string());
    }
    let data = base64::decode(body)?;
    if data.is_empty() {
        return Err("empty armor".to_string());
    }
    if let Some(crc_text) = crc {
        let raw = base64::decode(crc_text)?;
        if raw.len() != 3 {
            return Err("invalid armor checksum".to_string());
        }
        let expected = ((raw[0] as u32) << 16) | ((raw[1] as u32) << 8) | raw[2] as u32;
        if base64::crc24(&data) != expected {
            return Err("armor checksum mismatch".to_string());
        }
    }
    Ok(ArmorBlock {
        kind: kind.to_string(),
        data,
    })
}

fn dearmor(text: &str) -> Result<Vec<ArmorBlock>, String> {
    let mut blocks: Vec<ArmorBlock> = Vec::new();
    let mut inside = false;
    let mut saw_begin = false;
    let mut kind = String::new();
    let mut body = String::new();
    let mut crc: Option<String> = None;
    let mut saw_body = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("-----BEGIN ") {
            if inside {
                blocks.push(finish_block(&kind, &body, crc.as_deref())?);
            }
            saw_begin = true;
            inside = true;
            kind = line
                .trim_start_matches("-----BEGIN ")
                .trim_end_matches("-----")
                .trim()
                .to_string();
            body.clear();
            crc = None;
            saw_body = false;
            continue;
        }
        if line.starts_with("-----END ") {
            if inside {
                blocks.push(finish_block(&kind, &body, crc.as_deref())?);
                inside = false;
            }
            continue;
        }
        if !inside || line.is_empty() {
            continue;
        }
        // Armor headers ("Version: ...", "Comment: ...") appear before the
        // base64 body; a blank line separates them from it.
        if !saw_body && looks_like_header(line) {
            continue;
        }
        if let Some(rest) = line.strip_prefix('=') {
            if crc.is_none() {
                crc = Some(rest.trim().to_string());
            }
            continue;
        }
        saw_body = true;
        body.push_str(line);
    }

    if inside {
        blocks.push(finish_block(&kind, &body, crc.as_deref())?);
    }
    if !saw_begin {
        return Err("not armored".to_string());
    }
    if blocks.is_empty() {
        return Err("empty armor".to_string());
    }
    Ok(blocks)
}

pub fn armor_public_key(data: &[u8]) -> String {
    let encoded = base64::encode(data);
    let crc = base64::crc24(data);
    let crc_b64 = base64::encode(&[(crc >> 16) as u8, (crc >> 8) as u8, crc as u8]);

    let mut out = String::from("-----BEGIN PGP PUBLIC KEY BLOCK-----\n\n");
    for line in encoded.as_bytes().chunks(64) {
        if let Ok(s) = std::str::from_utf8(line) {
            out.push_str(s);
            out.push('\n');
        }
    }
    out.push('=');
    out.push_str(&crc_b64);
    out.push('\n');
    out.push_str("-----END PGP PUBLIC KEY BLOCK-----\n");
    out
}

/// Check that raw bytes are a complete OpenPGP public key before armoring.
pub(crate) fn validate_public_key_bytes(data: &[u8]) -> Result<(), String> {
    parse_keys(data)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Packet framing
// ---------------------------------------------------------------------------

struct Packet {
    tag: u8,
    start: usize,
    body_start: usize,
    body_end: usize,
}

fn u16be(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *b.get(i)?,
        *b.get(i + 1)?,
        *b.get(i + 2)?,
        *b.get(i + 3)?,
    ]))
}

fn read_new_length(buf: &[u8], i: usize) -> Result<(usize, usize), String> {
    let o1 = *buf.get(i).ok_or_else(|| "truncated length".to_string())?;
    if o1 < 192 {
        return Ok((o1 as usize, 1));
    }
    if o1 < 224 {
        let o2 = *buf.get(i + 1).ok_or_else(|| "truncated length".to_string())?;
        return Ok((((o1 as usize) - 192) * 256 + o2 as usize + 192, 2));
    }
    if o1 == 255 {
        let n = u32be(buf, i + 1).ok_or_else(|| "truncated length".to_string())?;
        return Ok((n as usize, 5));
    }
    Err("partial body length not allowed".to_string())
}

fn read_old_length(buf: &[u8], i: usize, len_type: u8) -> Result<(usize, usize), String> {
    match len_type {
        0 => Ok((*buf.get(i).ok_or_else(|| "truncated length".to_string())? as usize, 1)),
        1 => Ok((
            u16be(buf, i).ok_or_else(|| "truncated length".to_string())? as usize,
            2,
        )),
        2 => Ok((
            u32be(buf, i).ok_or_else(|| "truncated length".to_string())? as usize,
            4,
        )),
        _ => Err("indeterminate length not allowed".to_string()),
    }
}

fn parse_packets(buf: &[u8]) -> Result<Vec<Packet>, String> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < buf.len() {
        let hdr = buf[i];
        if hdr & 0x80 == 0 {
            return Err(format!("bad packet header at {}", i));
        }
        let (tag, len, hlen) = if hdr & 0x40 != 0 {
            let tag = hdr & 0x3f;
            let (len, n) = read_new_length(buf, i + 1)?;
            (tag, len, 1 + n)
        } else {
            let tag = (hdr >> 2) & 0x0f;
            let (len, n) = read_old_length(buf, i + 1, hdr & 0x03)?;
            (tag, len, 1 + n)
        };
        let body_start = i + hlen;
        let body_end = body_start
            .checked_add(len)
            .ok_or_else(|| "packet length overflow".to_string())?;
        if body_end > buf.len() {
            return Err(format!("truncated packet tag={} at {}", tag, i));
        }
        out.push(Packet {
            tag,
            start: i,
            body_start,
            body_end,
        });
        i = body_end;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Public key packet
// ---------------------------------------------------------------------------

struct Primary {
    version: u8,
    created: u64,
    algo: u8,
    algo_name: String,
    bits: u32,
}

fn algo_name(algo: u8) -> String {
    match algo {
        1 | 2 | 3 => "RSA".to_string(),
        16 | 20 => "Elgamal".to_string(),
        17 => "DSA".to_string(),
        18 => "ECDH".to_string(),
        19 => "ECDSA".to_string(),
        21 => "DH".to_string(),
        22 => "EdDSA".to_string(),
        23 => "AEDH".to_string(),
        24 => "AEDSA".to_string(),
        25 => "X25519".to_string(),
        26 => "X448".to_string(),
        27 => "Ed25519".to_string(),
        28 => "Ed448".to_string(),
        other => format!("algo{}", other),
    }
}

// OID to nominal bit size. Two dialects circulate for the same curves: RFC 8410
// registers 1.3.101.110-113, while GnuPG/libgcrypt emits the older
// 1.3.6.1.4.1.11591.15.1 form for Ed25519. Real keys use the libgcrypt form.
fn curve_bits(oid_hex: &str) -> u32 {
    match oid_hex {
        // NIST
        "2a8648ce3d030107" => 256, // P-256
        "2b81040022" => 384,       // P-384
        "2b81040023" => 521,       // P-521
        // RFC 8410 names
        "2b060104019755010501" => 255, // Ed25519
        "2b060104019755010502" => 448, // Ed448
        "2b060104019755010506" => 255, // X25519
        "2b060104019755010507" => 448, // X448
        // libgcrypt aliases
        "2b06010401da470f01" => 255, // Ed25519
        "2b060104019755010508" => 255, // X25519 legacy
        // Brainpool
        "2b2403030208010107" => 256,
        "2b240303020801010b" => 384,
        "2b240303020801010d" => 512,
        _ => 0,
    }
}

fn parse_public_key(body: &[u8]) -> Result<Primary, String> {
    let version = *body.first().ok_or_else(|| "truncated public key packet".to_string())?;
    if version != 4 && version != 5 && version != 6 {
        return Err(format!("unsupported key version {}", version));
    }
    let created = u32be(body, 1).ok_or_else(|| "truncated public key packet".to_string())?;
    let algo = *body.get(5).ok_or_else(|| "truncated public key packet".to_string())?;

    let bits = match algo {
        1 | 2 | 3 | 16 | 17 | 20 | 21 => u16be(body, 6).unwrap_or(0) as u32,
        18 | 19 | 22 => {
            let oid_len = *body.get(6).unwrap_or(&0) as usize;
            let oid = body.get(7..7 + oid_len).unwrap_or(&[]);
            curve_bits(&sha::hex_lower(oid))
        }
        25 => 255,
        26 => 448,
        27 => 255,
        28 => 448,
        _ => 0,
    };

    Ok(Primary {
        version,
        created: created as u64,
        algo,
        algo_name: algo_name(algo),
        bits,
    })
}

/// RFC 4880 §12.2 for v4 (SHA-1), RFC 9580 §5.5.4 for v5/v6 (SHA-256).
fn fingerprint(key_body: &[u8], version: u8) -> String {
    if version >= 5 {
        let prefix: u8 = if version == 5 { 0x9a } else { 0x9b };
        let mut framed = Vec::with_capacity(5 + key_body.len());
        framed.push(prefix);
        framed.extend_from_slice(&(key_body.len() as u32).to_be_bytes());
        framed.extend_from_slice(key_body);
        sha::hex_upper(&sha::sha256(&framed))
    } else {
        let mut framed = Vec::with_capacity(3 + key_body.len());
        framed.push(0x99);
        framed.extend_from_slice(&(key_body.len() as u16).to_be_bytes());
        framed.extend_from_slice(key_body);
        sha::hex_upper(&sha::sha1(&framed))
    }
}

// ---------------------------------------------------------------------------
// Signature packets
// ---------------------------------------------------------------------------

struct Signature {
    sig_type: u8,
    created: u32,
    key_expire: u32,
    issuer_fpr: Option<String>,
    issuer_key_id: Option<String>,
}

fn read_subpackets(body: &[u8], start: usize, len: usize, out: &mut Signature) {
    let end = start.saturating_add(len).min(body.len());
    let mut i = start;
    while i < end {
        let o1 = body[i];
        let (size, hlen) = if o1 < 192 {
            (o1 as usize, 1usize)
        } else if o1 < 255 {
            let Some(&o2) = body.get(i + 1) else {
                return;
            };
            (((o1 as usize) - 192) * 256 + o2 as usize + 192, 2usize)
        } else {
            if i + 5 > end {
                return;
            }
            let Some(n) = u32be(body, i + 1) else {
                return;
            };
            (n as usize, 5usize)
        };
        let type_at = i + hlen;
        if size < 1 || type_at >= end {
            return;
        }
        let stype = body[type_at];
        let data_start = type_at + 1;
        let data_len = size - 1;
        let data_end = data_start + data_len;
        if data_end > end || data_end > body.len() {
            return;
        }
        let data = &body[data_start..data_end];
        match stype & 0x7f {
            SUBC_CREATED_AT => {
                if let Some(v) = u32be(data, 0) {
                    out.created = v;
                }
            }
            SUBC_KEY_EXPIRE => {
                if let Some(v) = u32be(data, 0) {
                    out.key_expire = v;
                }
            }
            SUBC_ISSUER_KEYID => out.issuer_key_id = Some(sha::hex_upper(data)),
            SUBC_ISSUER_FPR => {
                if data.len() > 1 {
                    out.issuer_fpr = Some(sha::hex_upper(&data[1..]));
                }
            }
            _ => {}
        }
        i = data_end;
    }
}

fn parse_signature(body: &[u8]) -> Option<Signature> {
    let version = *body.first()?;
    let sig_type: u8;
    let mut created: u32 = 0;
    let hashed_start: usize;
    let hashed_len: usize;
    let unhashed_start: usize;
    let unhashed_len: usize;

    match version {
        3 => {
            sig_type = *body.get(2)?;
            created = u32be(body, 3)?;
            hashed_start = 0;
            hashed_len = 0;
            unhashed_start = 21;
            unhashed_len = u16be(body, 19)? as usize;
        }
        4 => {
            sig_type = *body.get(1)?;
            hashed_len = u16be(body, 4)? as usize;
            hashed_start = 6;
            let us = hashed_start.checked_add(hashed_len)?;
            unhashed_len = u16be(body, us)? as usize;
            unhashed_start = us + 2;
        }
        5 | 6 => {
            sig_type = *body.get(1)?;
            hashed_len = u32be(body, 4)? as usize;
            hashed_start = 8;
            let us = hashed_start.checked_add(hashed_len)?;
            unhashed_len = u32be(body, us)? as usize;
            unhashed_start = us + 4;
        }
        _ => return None,
    }

    let mut sig = Signature {
        sig_type,
        created,
        key_expire: 0,
        issuer_fpr: None,
        issuer_key_id: None,
    };

    if version != 3 {
        read_subpackets(body, hashed_start, hashed_len, &mut sig);
        // Unhashed subpackets are attacker-controlled. Use them only to fill
        // gaps in the issuer, never to override hashed metadata.
        let saved_created = sig.created;
        let saved_expire = sig.key_expire;
        read_subpackets(body, unhashed_start, unhashed_len, &mut sig);
        sig.created = saved_created;
        sig.key_expire = saved_expire;
    }

    Some(sig)
}

// ---------------------------------------------------------------------------
// Transferable public keys
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Uid {
    uid: String,
    created: u64,
    expires: u64,
    revoked: bool,
}

#[derive(Debug)]
struct Key {
    version: u8,
    fpr: String,
    keyid: String,
    algo: u8,
    algo_name: String,
    bits: u32,
    created: u64,
    expires: u64,
    revoked: bool,
    uids: Vec<Uid>,
    subkeys: usize,
    packets: usize,
    bytes: usize,
}

fn parse_key(buf: &[u8]) -> Result<Key, String> {
    let pkts = parse_packets(buf)?;
    let first = pkts
        .first()
        .ok_or_else(|| "first packet is not a public key".to_string())?;
    if first.tag != 6 {
        return Err("first packet is not a public key".to_string());
    }
    let primary_body = &buf[first.body_start..first.body_end];
    let primary = parse_public_key(primary_body)?;
    let fpr = fingerprint(primary_body, primary.version);
    let keyid = fpr[fpr.len().saturating_sub(16)..].to_string();

    let mut key = Key {
        version: primary.version,
        fpr,
        keyid,
        algo: primary.algo,
        algo_name: primary.algo_name,
        bits: primary.bits,
        created: primary.created,
        expires: 0,
        revoked: false,
        uids: Vec::new(),
        subkeys: 0,
        packets: pkts.len(),
        bytes: buf.len(),
    };

    let mut current_uid: Option<usize> = None;
    let mut key_signed = false;

    for p in &pkts[1..] {
        let body = &buf[p.body_start..p.body_end];
        match p.tag {
            13 => {
                key.uids.push(Uid {
                    uid: String::from_utf8_lossy(body).into_owned(),
                    created: 0,
                    expires: 0,
                    revoked: false,
                });
                current_uid = Some(key.uids.len() - 1);
            }
            14 => {
                key.subkeys += 1;
                current_uid = None;
            }
            2 => {
                let Some(sig) = parse_signature(body) else {
                    continue;
                };
                let is_self_sig = matches!(
                    sig.sig_type,
                    SIGTYPE_DIRECT
                        | 0x10..=0x13
                        | SIGTYPE_KEY_REVOKE
                        | SIGTYPE_SUBKEY_REVOKE
                        | SIGTYPE_UID_REVOKE
                );
                if !is_self_sig {
                    continue;
                }
                // Only trust signatures issued by the primary key itself.
                let issuer = match &sig.issuer_fpr {
                    Some(f) => {
                        let up = f.to_ascii_uppercase();
                        if up.len() >= 16 {
                            up[up.len() - 16..].to_string()
                        } else {
                            up
                        }
                    }
                    None => sig.issuer_key_id.clone().unwrap_or_default(),
                };
                if !issuer.is_empty() && issuer.to_ascii_uppercase() != key.keyid {
                    continue;
                }

                match sig.sig_type {
                    SIGTYPE_KEY_REVOKE => key.revoked = true,
                    SIGTYPE_UID_REVOKE => {
                        if let Some(i) = current_uid {
                            key.uids[i].revoked = true;
                        }
                    }
                    SIGTYPE_DIRECT => {
                        if sig.key_expire > 0 {
                            key.expires = sig.created as u64 + sig.key_expire as u64;
                        }
                    }
                    0x10..=0x13 => {
                        if let Some(i) = current_uid {
                            key.uids[i].created = sig.created as u64;
                            if sig.key_expire > 0 {
                                key.expires = sig.created as u64 + sig.key_expire as u64;
                            }
                            key_signed = true;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if !key_signed {
        return Err("no self-signature found".to_string());
    }
    Ok(key)
}

fn parse_keys(buf: &[u8]) -> Result<Vec<Key>, String> {
    let pkts = parse_packets(buf)?;
    if pkts.is_empty() {
        return Err("empty key data".to_string());
    }
    if pkts[0].tag != 6 {
        return Err("first packet is not a public key".to_string());
    }
    let starts: Vec<usize> = pkts
        .iter()
        .filter(|p| p.tag == 6)
        .map(|p| p.start)
        .collect();
    let mut keys = Vec::with_capacity(starts.len());
    for (i, &start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(buf.len());
        keys.push(parse_key(&buf[start..end])?);
    }
    Ok(keys)
}

fn uid_json(u: &Uid) -> String {
    format!(
        "{{\"uid\":{},\"created\":{},\"expires\":{},\"revoked\":{}}}",
        json::string(&u.uid),
        u.created,
        u.expires,
        json::boolean(u.revoked)
    )
}

fn key_json(k: &Key) -> String {
    let uids: Vec<String> = k.uids.iter().map(uid_json).collect();
    format!(
        "{{\"version\":{},\"fpr\":{},\"keyid\":{},\"algo\":{},\"algoName\":{},\"bits\":{},\"created\":{},\"expires\":{},\"revoked\":{},\"uids\":[{}],\"subkeys\":{},\"packets\":{},\"bytes\":{}}}",
        k.version,
        json::string(&k.fpr),
        json::string(&k.keyid),
        k.algo,
        json::string(&k.algo_name),
        k.bits,
        k.created,
        k.expires,
        json::boolean(k.revoked),
        uids.join(","),
        k.subkeys,
        k.packets,
        k.bytes
    )
}

pub fn inspect_to_json(text: &str) -> String {
    match inspect(text) {
        Ok(keys) => {
            let items: Vec<String> = keys.iter().map(key_json).collect();
            format!(
                "{{\"ok\":true,\"crcOk\":true,\"keys\":[{}]}}",
                items.join(",")
            )
        }
        Err(message) => json::error(&message),
    }
}

fn inspect(text: &str) -> Result<Vec<Key>, String> {
    let blocks = dearmor(text)?;
    for b in &blocks {
        if b.kind.to_ascii_uppercase().contains("PRIVATE") {
            return Err("this is a private key block; never upload a private key".to_string());
        }
        if !b.kind.to_ascii_uppercase().contains("PUBLIC KEY") {
            return Err("not a public key block".to_string());
        }
    }
    let mut data = Vec::new();
    for b in &blocks {
        data.extend_from_slice(&b.data);
    }
    parse_keys(&data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ED25519_ASC: &str = include_str!("../tests/fixtures/ed25519.asc");
    const RSA2UIDS_ASC: &str = include_str!("../tests/fixtures/rsa2uids.asc");

    #[test]
    fn inspects_ed25519_fixture() {
        let keys = inspect(ED25519_ASC).unwrap();
        assert_eq!(keys.len(), 1);
        let k = &keys[0];
        assert_eq!(k.version, 4);
        assert_eq!(k.fpr, "02B2E1117C4F3EA5A1888D17471E5C363F5A2934");
        assert_eq!(k.keyid, "471E5C363F5A2934");
        assert_eq!(k.algo, 22);
        assert_eq!(k.algo_name, "EdDSA");
        assert_eq!(k.bits, 255);
        assert_eq!(k.created, 1796838604);
        assert_eq!(k.expires, 0);
        assert!(!k.revoked);
        assert_eq!(k.uids.len(), 1);
        assert_eq!(k.uids[0].uid, "Keyzen Test <test@keyzen.example>");
        assert_eq!(k.subkeys, 0);
        assert_eq!(k.packets, 3);
        assert_eq!(k.bytes, 234);
    }

    #[test]
    fn inspects_rsa_fixture_with_two_uids_and_expiry() {
        let keys = inspect(RSA2UIDS_ASC).unwrap();
        assert_eq!(keys.len(), 1);
        let k = &keys[0];
        assert_eq!(k.fpr, "7A6475BC95AF88AD357FABEEF05ECB6CC6721581");
        assert_eq!(k.algo_name, "RSA");
        assert_eq!(k.bits, 2048);
        assert_eq!(k.created, 1796838604);
        assert_eq!(k.expires, 1859910604);
        assert_eq!(k.uids.len(), 2);
        assert_eq!(k.uids[0].uid, "Keyzen RSA <rsa@keyzen.example>");
        assert_eq!(k.uids[1].uid, "Keyzen RSA Secondary <rsa2@keyzen.example>");
        assert!(!k.revoked);
        assert_eq!(k.packets, 5);
    }

    #[test]
    fn armor_roundtrips_through_inspect() {
        let keys = inspect(ED25519_ASC).unwrap();
        let binary = dearmor(ED25519_ASC).unwrap();
        let armored = armor_public_key(&binary[0].data);
        assert!(armored.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----\n\n"));
        assert!(armored.contains("\n=BquJ\n"));
        let again = inspect(&armored).unwrap();
        assert_eq!(again[0].fpr, keys[0].fpr);
    }

    #[test]
    fn rejects_private_key_blocks_and_bad_checksums() {
        let private = ED25519_ASC.replace("PUBLIC KEY BLOCK", "PRIVATE KEY BLOCK");
        let err = inspect(&private).unwrap_err();
        assert!(err.contains("private key"));

        let mut tampered = ED25519_ASC.to_string();
        let idx = tampered.find("\n=").unwrap();
        tampered.replace_range(idx + 1..idx + 6, "=AAAA");
        let err = inspect(&tampered).unwrap_err();
        assert!(err.contains("checksum"));
    }

    #[test]
    fn rejects_plain_text() {
        assert_eq!(inspect("hello").unwrap_err(), "not armored");
    }

    #[test]
    fn inspects_concatenated_blocks() {
        let both = format!("{}\n{}", ED25519_ASC.trim(), RSA2UIDS_ASC.trim());
        let keys = inspect(&both).unwrap();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].fpr, "02B2E1117C4F3EA5A1888D17471E5C363F5A2934");
        assert_eq!(keys[1].fpr, "7A6475BC95AF88AD357FABEEF05ECB6CC6721581");
    }
}