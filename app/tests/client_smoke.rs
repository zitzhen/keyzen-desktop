//! Protocol smoke tests: drive the real synchronous client against a tiny
//! in-process HTTP server, without any external service or Python process.

use keyzen_desktop::client;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

const ED25519_ASC: &str = include_str!("../../core/tests/fixtures/ed25519.asc");
const ED25519_FPR: &str = "02B2E1117C4F3EA5A1888D17471E5C363F5A2934";

struct Request {
    method: String,
    target: String,
    body: String,
}

fn serve_once(
    status: u16,
    content_type: &str,
    response_body: &str,
) -> (u16, impl FnOnce() -> Request) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let port = listener.local_addr().unwrap().port();
    let body = response_body.to_string();
    let content_type = content_type.to_string();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept request");
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        let header_end;
        loop {
            let n = stream.read(&mut buf).expect("read request");
            assert!(n > 0, "connection closed before headers");
            raw.extend_from_slice(&buf[..n]);
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = pos + 4;
                break;
            }
        }
        let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
        let content_length: usize = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        while raw.len() < header_end + content_length {
            let n = stream.read(&mut buf).expect("read body");
            assert!(n > 0, "connection closed before body");
            raw.extend_from_slice(&buf[..n]);
        }
        let body_bytes = &raw[header_end..header_end + content_length];
        let mut first = head.lines().next().unwrap_or("").split_whitespace();
        let method = first.next().unwrap_or("").to_string();
        let target = first.next().unwrap_or("").to_string();
        let response = format!(
            "HTTP/1.1 {status} Test\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nRetry-After: 5\r\n\r\n",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
        stream.write_all(body.as_bytes()).unwrap();
        stream.flush().unwrap();
        Request {
            method,
            target,
            body: String::from_utf8_lossy(body_bytes).to_string(),
        }
    });
    (port, move || handle.join().expect("server thread"))
}

#[test]
fn probes_wkd_policy_endpoint() {
    let (port, join) = serve_once(200, "text/plain", "protocol-version: 1\nsubmission-address: admin@example\n");
    let url = format!("http://127.0.0.1:{port}");
    let (ok, detail, host) = client::probe_server(&url, 5);
    let req = join();
    assert!(ok, "probe should pass: {detail}");
    assert!(detail.contains("WKD ready"), "{detail}");
    assert_eq!(host, format!("127.0.0.1:{port}"));
    assert_eq!(req.target, "/.well-known/openpgpkey/policy");
}

#[test]
fn searches_machine_readable_index() {
    let index = "\
info:1:1
pub:7A6475BC95AF88AD357FABEEF05ECB6CC6721581:1:2048:1796838604:1859910604::
uid:Keyzen RSA <rsa@keyzen.example>:1796838604:1859910604::
";
    let (port, join) = serve_once(200, "application/pgp-keys", index);
    let url = format!("http://127.0.0.1:{port}");
    let outcome = client::lookup(&url, 5, "keyzen").expect("lookup");
    let req = join();
    assert_eq!(req.method, "GET");
    assert!(req.target.contains("/pks/lookup?"));
    assert!(req.target.contains("op=index"));
    assert!(req.target.contains("options=mr"));
    assert!(req.target.contains("search=keyzen"));
    let keys = outcome.result["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0]["fpr"], "7A6475BC95AF88AD357FABEEF05ECB6CC6721581");
    assert_eq!(keys[0]["verified"], true);
    assert!(!outcome.all_unverified);
}

#[test]
fn downloads_armored_and_binary_keys() {
    let (port, join) = serve_once(200, "application/pgp-keys", ED25519_ASC);
    let url = format!("http://127.0.0.1:{port}");
    let armored = client::download_key(&url, 5, ED25519_FPR, "armored").expect("armored download");
    let req = join();
    assert_eq!(req.target, format!("/vks/v1/by-fingerprint/{ED25519_FPR}"));
    assert_eq!(armored.fpr, ED25519_FPR);
    assert_eq!(armored.format, "armored");
    assert!(String::from_utf8_lossy(&armored.payload).contains("BEGIN PGP PUBLIC KEY BLOCK"));
    assert!(armored.suggested_name.ends_with(".asc"));

    let (port, join) = serve_once(200, "application/pgp-keys", ED25519_ASC);
    let url = format!("http://127.0.0.1:{port}");
    let binary = client::download_key(&url, 5, ED25519_FPR, "binary").expect("binary download");
    let req = join();
    assert_eq!(req.target, format!("/vks/v1/by-fingerprint/{ED25519_FPR}"));
    assert_eq!(binary.format, "binary");
    assert_eq!(binary.payload.first().copied(), Some(0x98), "binary OpenPGP public-key packet expected");
    assert!(binary.suggested_name.ends_with(".gpg"));
}

#[test]
fn submits_armored_key_as_form() {
    let (port, join) = serve_once(
        200,
        "application/json",
        &format!("{{\"ok\":true,\"fpr\":\"{ED25519_FPR}\"}}"),
    );
    let url = format!("http://127.0.0.1:{port}");
    let outcome = client::submit_key(&url, 5, ED25519_ASC, "turnstile-token", "secret");
    let req = join();
    assert_eq!(req.method, "POST");
    assert_eq!(req.target, "/vks/v1/upload");
    assert!(req.body.contains("keytext="));
    assert!(req.body.contains("cf-turnstile-response=turnstile-token"));
    assert!(outcome.ok, "{}", outcome.message);
    assert_eq!(outcome.info["fpr"], ED25519_FPR);
}

#[test]
fn reports_conflict_and_rate_limit_readably() {
    let (port, join) = serve_once(409, "application/json", "{\"error\":\"A different key already exists.\"}");
    let url = format!("http://127.0.0.1:{port}");
    let outcome = client::submit_key(&url, 5, ED25519_ASC, "", "");
    let _ = join();
    assert!(!outcome.ok);
    assert!(outcome.message.contains("already exists"), "{}", outcome.message);

    let (port, join) = serve_once(429, "application/json", "{\"error\":\"slow down\"}");
    let url = format!("http://127.0.0.1:{port}");
    let outcome = client::submit_key(&url, 5, ED25519_ASC, "", "");
    let _ = join();
    assert!(!outcome.ok);
    assert!(outcome.message.contains("Try again in 5 seconds"), "{}", outcome.message);
}

#[test]
fn requests_verification_email() {
    let (port, join) = serve_once(202, "application/json", "{\"ok\":true}");
    let url = format!("http://127.0.0.1:{port}");
    let message = client::request_verify(&url, 5, ED25519_FPR, "test@keyzen.example").expect("request verify");
    let req = join();
    assert_eq!(req.method, "POST");
    assert_eq!(req.target, "/vks/v1/request-verify");
    assert!(req.body.contains(ED25519_FPR));
    assert!(req.body.contains("test@keyzen.example"));
    assert!(message.contains("confirmation"), "{message}");

    let (port, join) = serve_once(404, "application/json", "{\"error\":\"no such uid\"}");
    let url = format!("http://127.0.0.1:{port}");
    let error = client::request_verify(&url, 5, ED25519_FPR, "missing@keyzen.example").unwrap_err();
    let _ = join();
    assert!(error.starts_with("Nothing was sent:"), "{error}");
}

#[test]
fn surfaces_timeout_and_unreachable_errors() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{port}");
    // Accept the first connection but never answer, so the request times out.
    let handle = thread::spawn(move || {
        let _first = listener.accept();
        thread::sleep(std::time::Duration::from_millis(2500));
    });
    let error = client::lookup(&url, 1, "keyzen").unwrap_err();
    assert!(error.contains("timed out"), "{error}");
    handle.join().unwrap();

    let unused = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_url = format!("http://127.0.0.1:{}", unused.local_addr().unwrap().port());
    drop(unused);
    let error = client::lookup(&closed_url, 1, "keyzen").unwrap_err();
    assert!(error.contains("Could not reach the keyserver"), "{error}");
}
