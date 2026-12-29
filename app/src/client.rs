//! HTTP client for the Keyzen keyserver API.
//!
//! The client is synchronous on purpose: the Qt backend runs each call on a
//! worker thread and delivers the result to the GUI thread with a queued
//! callback. Every protocol decision lives in `keyzen-core`.

use base64::Engine as _;
use serde_json::{json, Value};
use std::io::Read;
use std::time::Duration;
use url::Url;

pub const DEFAULT_SERVER_URL: &str = "https://keyzen.zitzhen.cn";

pub fn default_server_url() -> &'static str {
    DEFAULT_SERVER_URL
}

pub fn user_agent() -> String {
    format!("Keyzen Desktop/{} (core {})", env!("CARGO_PKG_VERSION"), keyzen_core::VERSION)
}

/// Normalize user input (`keyzen.zitzhen.cn` -> `https://keyzen.zitzhen.cn`).
pub fn normalize_server_url(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a keyserver URL.".to_string());
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let mut url = Url::parse(&candidate).map_err(|_| {
        "That is not a valid URL. Example: https://keyzen.zitzhen.cn".to_string()
    })?;
    let scheme = url.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err("Only http:// and https:// servers are supported.".to_string());
    }
    if url.host_str().unwrap_or("").is_empty() {
        return Err("That is not a valid URL. Example: https://keyzen.zitzhen.cn".to_string());
    }
    url.set_scheme(&scheme).ok();
    url.set_query(None);
    url.set_fragment(None);
    let path = url.path().trim_end_matches('/').to_string();
    url.set_path(&path);
    Ok(url.to_string().trim_end_matches('/').to_string())
}

/// `host` or `host:port` for display in the sidebar and in gpg commands.
pub fn host_of(server_url: &str) -> String {
    match Url::parse(server_url) {
        Ok(url) => {
            let host = url.host_str().unwrap_or("").to_string();
            match url.port() {
                Some(port) if port != 80 && port != 443 => format!("{host}:{port}"),
                _ => host,
            }
        }
        Err(_) => server_url.to_string(),
    }
}

pub fn clean_fingerprint(raw: &str) -> String {
    let mut value = raw.trim().to_ascii_uppercase();
    if let Some(rest) = value.strip_prefix("0X") {
        value = rest.to_string();
    }
    value.retain(|c| c != ' ');
    value
}

/// Decode an ASCII-armored OpenPGP block into raw packet bytes.
pub fn dearmor_pgp(text: &[u8]) -> Vec<u8> {
    let source = String::from_utf8_lossy(text);
    let mut base64_text = String::new();
    let mut in_block = false;
    let mut header_done = false;
    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if !in_block {
            if trimmed.starts_with("-----BEGIN PGP") {
                in_block = true;
                header_done = false;
            }
            continue;
        }
        if trimmed.starts_with("-----END PGP") {
            break;
        }
        if !header_done {
            if trimmed.is_empty() {
                header_done = true;
            } else if !trimmed.contains(':') {
                // Some producers omit armor headers and the blank separator.
                header_done = true;
                base64_text.push_str(trimmed);
            }
            continue;
        }
        if trimmed.starts_with('=') {
            break;
        }
        base64_text.push_str(trimmed);
    }
    if base64_text.is_empty() {
        return Vec::new();
    }
    base64::engine::general_purpose::STANDARD
        .decode(base64_text.as_bytes())
        .unwrap_or_default()
}

fn json_error_field(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    value
        .get("error")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Turn a non-2xx response body into a single-line sentence for the UI.
pub fn http_error_text(body: &[u8], fallback: &str) -> String {
    if let Some(error) = json_error_field(body) {
        return error;
    }
    let text = String::from_utf8_lossy(body);
    let mut one_line: String = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if one_line.is_empty() {
        return fallback.to_string();
    }
    if one_line.chars().count() > 240 {
        one_line = one_line.chars().take(240).collect::<String>() + "...";
    }
    one_line
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after: Option<String>,
}

#[derive(Debug, Clone)]
pub enum HttpError {
    Timeout,
    Network(String),
}

impl HttpError {
    pub fn message(&self) -> String {
        match self {
            HttpError::Timeout => "timed out".to_string(),
            HttpError::Network(detail) => detail.clone(),
        }
    }
}

fn read_response(response: ureq::Response) -> HttpResponse {
    let status = response.status();
    let retry_after = response.header("retry-after").map(str::to_string);
    let mut body = Vec::new();
    let mut reader = response.into_reader();
    let _ = reader.read_to_end(&mut body);
    HttpResponse {
        status,
        body,
        retry_after,
    }
}

fn map_transport(error: ureq::Transport) -> HttpError {
    let text = error.to_string();
    let lower = text.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("timeout") {
        HttpError::Timeout
    } else {
        HttpError::Network(text)
    }
}

fn timeout_agent(seconds: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(seconds.max(1)))
        .user_agent(&user_agent())
        .build()
}

pub fn http_get(url: &str, timeout_secs: u64, accept: &str) -> Result<HttpResponse, HttpError> {
    let request = timeout_agent(timeout_secs).get(url).set("Accept", accept);
    match request.call() {
        Ok(response) => Ok(read_response(response)),
        Err(ureq::Error::Status(_, response)) => Ok(read_response(response)),
        Err(ureq::Error::Transport(transport)) => Err(map_transport(transport)),
    }
}

pub fn http_post(
    url: &str,
    timeout_secs: u64,
    content_type: &str,
    bearer: Option<&str>,
    body: &[u8],
) -> Result<HttpResponse, HttpError> {
    let mut request = timeout_agent(timeout_secs)
        .post(url)
        .set("Content-Type", content_type)
        .set("Accept", "application/json, text/plain, */*");
    if let Some(token) = bearer.filter(|t| !t.trim().is_empty()) {
        request = request.set("Authorization", &format!("Bearer {}", token.trim()));
    }
    match request.send_bytes(body) {
        Ok(response) => Ok(read_response(response)),
        Err(ureq::Error::Status(_, response)) => Ok(read_response(response)),
        Err(ureq::Error::Transport(transport)) => Err(map_transport(transport)),
    }
}

pub fn probe_server(server_url: &str, timeout_secs: u64) -> (bool, String, String) {
    let normalized = normalize_server_url(server_url).unwrap_or_else(|_| server_url.to_string());
    let host = host_of(&normalized);
    let url = format!("{normalized}/.well-known/openpgpkey/policy");
    match http_get(&url, timeout_secs, "text/plain, */*") {
        Err(HttpError::Timeout) => (false, format!("Timed out after {timeout_secs} seconds"), host),
        Err(HttpError::Network(_)) => (false, "Unreachable".to_string(), host),
        Ok(response) => {
            if response.status != 200 {
                return (false, format!("HTTP {}", response.status), host);
            }
            let body = String::from_utf8_lossy(&response.body).to_ascii_lowercase();
            let wkd = body.contains("protocol-version");
            let label = if wkd { "WKD ready" } else { "reachable" };
            (true, format!("{host} · {label}"), host)
        }
    }
}

#[derive(Debug, Clone)]
pub struct LookupOutcome {
    pub result: Value,
    pub all_unverified: bool,
}

pub fn lookup(server_url: &str, timeout_secs: u64, query: &str) -> Result<LookupOutcome, String> {
    let mut url = Url::parse(&format!("{server_url}/pks/lookup"))
        .map_err(|_| "Invalid keyserver URL.".to_string())?;
    url.query_pairs_mut()
        .append_pair("op", "index")
        .append_pair("options", "mr")
        .append_pair("search", query);
    let response = http_get(url.as_str(), timeout_secs, "application/pgp-keys, application/json, text/plain, */*")
        .map_err(|e| match e {
            HttpError::Timeout => format!("The search timed out after {timeout_secs} seconds."),
            HttpError::Network(detail) => format!("Could not reach the keyserver: {detail}"),
        })?;
    if response.status != 200 {
        return Err(format!("Search failed (HTTP {}).", response.status));
    }
    let body = String::from_utf8_lossy(&response.body).to_string();
    let result: Value = serde_json::from_str(&keyzen_core::parse_mr_index(&body))
        .map_err(|_| "The server returned an index the client could not read.".to_string())?;
    if result.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err("The server returned an index the client could not read.".to_string());
    }
    let keys = result
        .get("keys")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let all_unverified = !keys.is_empty()
        && keys
            .iter()
            .all(|key| key.get("verified").and_then(Value::as_bool) != Some(true));
    Ok(LookupOutcome {
        result,
        all_unverified,
    })
}

#[derive(Debug, Clone)]
pub struct DownloadedKey {
    pub payload: Vec<u8>,
    pub fpr: String,
    pub format: String,
    pub suggested_name: String,
}

fn inspected_fingerprint(armored: &str) -> Result<String, String> {
    let info: Value = serde_json::from_str(&keyzen_core::inspect_key(armored))
        .map_err(|_| "The downloaded data is not an OpenPGP public key.".to_string())?;
    if info.get("ok").and_then(Value::as_bool) != Some(true) {
        let detail = info
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("key inspection failed");
        return Err(format!(
            "The downloaded data is not an OpenPGP public key: {detail}."
        ));
    }
    let keys = info
        .get("keys")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if keys.len() != 1 {
        return Err("The server returned an unexpected number of keys.".to_string());
    }
    let fpr = keys[0]
        .get("fpr")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_uppercase();
    if fpr.is_empty() {
        return Err("The downloaded key has no fingerprint.".to_string());
    }
    Ok(fpr)
}

fn finish_download(data: Vec<u8>, requested_fpr: &str, export_format: &str) -> Result<DownloadedKey, String> {
    let requested = requested_fpr.to_ascii_uppercase();
    let armored_input = data
        .windows(b"-----BEGIN PGP PUBLIC KEY BLOCK-----".len())
        .any(|w| w == b"-----BEGIN PGP PUBLIC KEY BLOCK-----");

    let armored_text = if armored_input {
        let mut text = String::from_utf8_lossy(&data).trim().to_string();
        text.push('\n');
        text
    } else {
        let armored_result: Value =
            serde_json::from_str(&keyzen_core::armor_public_key_json(&data))
                .map_err(|_| "The downloaded data is not an OpenPGP public key.".to_string())?;
        if armored_result.get("ok").and_then(Value::as_bool) != Some(true) {
            let detail = armored_result
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("key inspection failed");
            return Err(format!(
                "The downloaded data is not an OpenPGP public key: {detail}."
            ));
        }
        let mut text = armored_result
            .get("armored")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        text.push('\n');
        text
    };

    let inspected = inspected_fingerprint(&armored_text)?;
    if inspected != requested {
        return Err(format!(
            "The server returned key {inspected} instead of the requested fingerprint {requested}."
        ));
    }

    let binary = export_format == "binary";
    let payload: Vec<u8> = if binary {
        if armored_input {
            let raw = dearmor_pgp(armored_text.as_bytes());
            if raw.is_empty() {
                return Err("The server returned an armored key that could not be decoded.".to_string());
            }
            raw
        } else {
            data
        }
    } else {
        armored_text.into_bytes()
    };

    let suffix = if binary { ".gpg" } else { ".asc" };
    Ok(DownloadedKey {
        payload,
        suggested_name: format!("{}{}", inspected, suffix),
        fpr: inspected,
        format: export_format.to_string(),
    })
}

pub fn download_key(
    server_url: &str,
    timeout_secs: u64,
    raw_fpr: &str,
    export_format: &str,
) -> Result<DownloadedKey, String> {
    let fpr = clean_fingerprint(raw_fpr);
    let vks = format!("{server_url}/vks/v1/by-fingerprint/{fpr}");
    let response = http_get(&vks, timeout_secs, "application/pgp-keys, */*").map_err(|e| match e {
        HttpError::Timeout => format!("The download timed out after {timeout_secs} seconds."),
        HttpError::Network(detail) => format!("Could not reach the keyserver: {detail}"),
    })?;
    if response.status == 200 {
        return finish_download(response.body, &fpr, export_format);
    }
    if response.status == 404 {
        // Not every deployment exposes the VKS endpoint; HKP op=get is the fallback.
        let mut url = Url::parse(&format!("{server_url}/pks/lookup"))
            .map_err(|_| "Invalid keyserver URL.".to_string())?;
        url.query_pairs_mut()
            .append_pair("op", "get")
            .append_pair("options", "mr")
            .append_pair("search", &fpr);
        let hkp = http_get(url.as_str(), timeout_secs, "application/pgp-keys, */*").map_err(|e| match e {
            HttpError::Timeout => format!("The download timed out after {timeout_secs} seconds."),
            HttpError::Network(detail) => format!("Could not reach the keyserver: {detail}"),
        })?;
        if hkp.status == 404 {
            return Err("This server does not hold a key for that fingerprint.".to_string());
        }
        if hkp.status != 200 {
            return Err(format!("Download failed (HTTP {}).", hkp.status));
        }
        if hkp.body.is_empty() {
            return Err("The server returned an empty key.".to_string());
        }
        return finish_download(hkp.body, &fpr, export_format);
    }
    Err(format!("Download failed (HTTP {}).", response.status))
}

#[derive(Debug, Clone)]
pub struct SubmitOutcome {
    pub ok: bool,
    pub info: Value,
    pub message: String,
}

pub fn submit_key(
    server_url: &str,
    timeout_secs: u64,
    keytext: &str,
    turnstile_token: &str,
    bearer_token: &str,
) -> SubmitOutcome {
    let fail = |message: String| SubmitOutcome {
        ok: false,
        info: Value::Null,
        message,
    };
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("keytext", keytext);
    if !turnstile_token.trim().is_empty() {
        form.append_pair("cf-turnstile-response", turnstile_token.trim());
    }
    let body = form.finish();
    let url = format!("{server_url}/vks/v1/upload");
    let bearer = if bearer_token.trim().is_empty() {
        None
    } else {
        Some(bearer_token)
    };
    let operator_token = bearer.is_some();
    let response = match http_post(
        &url,
        timeout_secs,
        "application/x-www-form-urlencoded",
        bearer,
        body.as_bytes(),
    ) {
        Ok(response) => response,
        Err(HttpError::Timeout) => {
            return fail(format!(
                "The submission timed out after {timeout_secs} seconds."
            ))
        }
        Err(HttpError::Network(detail)) => {
            return fail(format!("Could not reach the keyserver: {detail}"))
        }
    };
    let payload: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
    if response.status == 409 {
        let message = payload
            .get("error")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("A different key already exists for this fingerprint.")
            .to_string();
        return SubmitOutcome {
            ok: false,
            info: payload,
            message,
        };
    }
    if !(200..300).contains(&response.status) {
        let mut message = http_error_text(
            &response.body,
            &format!("Submission failed (HTTP {}).", response.status),
        );
        if response.status == 429 {
            if let Some(retry) = response.retry_after.as_deref() {
                message.push_str(&format!(" Try again in {retry} seconds."));
            }
        }
        return SubmitOutcome {
            ok: false,
            info: payload,
            message,
        };
    }
    if payload.is_object() && payload.get("ok").and_then(Value::as_bool) == Some(false) {
        return fail(
            "The server rejected the key. It may conflict with a key already stored.".to_string(),
        );
    }
    let mut info = if payload.is_object() { payload } else { json!({}) };
    if let Some(fpr) = info
        .get("keys")
        .and_then(Value::as_array)
        .and_then(|keys| keys.first())
        .and_then(|key| key.get("fpr"))
        .and_then(Value::as_str)
    {
        info["fpr"] = json!(fpr);
    }
    let message = if operator_token {
        "Submitted. The key is stored; operator uploads do not send address confirmation emails."
    } else {
        "Submitted. Check your inbox to confirm each address."
    };
    SubmitOutcome {
        ok: true,
        info,
        message: message.to_string(),
    }
}

pub fn request_verify(
    server_url: &str,
    timeout_secs: u64,
    raw_fpr: &str,
    email: &str,
) -> Result<String, String> {
    let fpr = clean_fingerprint(raw_fpr);
    let address = email.trim().to_ascii_lowercase();
    let body = json!({ "fpr": fpr, "email": address }).to_string();
    let url = format!("{server_url}/vks/v1/request-verify");
    let response = http_post(&url, timeout_secs, "application/json", None, body.as_bytes())
        .map_err(|e| match e {
            HttpError::Timeout => format!("The request timed out after {timeout_secs} seconds."),
            HttpError::Network(detail) => format!("Could not reach the keyserver: {detail}"),
        })?;
    match response.status {
        202 => Ok("A confirmation email is on its way. Open the link in that message to make this address searchable.".to_string()),
        404 => {
            let message = http_error_text(&response.body, "That address is not a user ID on this key.");
            Err(format!("Nothing was sent: {message}."))
        }
        429 => {
            let message = match response.retry_after.as_deref() {
                Some(retry) if !retry.is_empty() => format!("Too many requests. Try again in {retry} seconds."),
                _ => "Too many requests. Try again later.".to_string(),
            };
            Err(message)
        }
        status if (200..300).contains(&status) => Ok("Request accepted.".to_string()),
        status => Err(http_error_text(
            &response.body,
            &format!("Request failed (HTTP {status})."),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_urls_like_the_website() {
        assert_eq!(
            normalize_server_url("keyzen.zitzhen.cn/").unwrap(),
            "https://keyzen.zitzhen.cn"
        );
        assert_eq!(
            normalize_server_url(" http://127.0.0.1:8765/path/?x=1#f ").unwrap(),
            "http://127.0.0.1:8765/path"
        );
        assert!(normalize_server_url("   ").is_err());
        assert!(normalize_server_url("ftp://example.com").is_err());
    }

    #[test]
    fn strips_spaces_and_prefix_from_fingerprints() {
        assert_eq!(clean_fingerprint("0x02b2 e111"), "02B2E111");
    }

    #[test]
    fn extracts_single_line_error_messages() {
        assert_eq!(http_error_text(br#"{"error":"bad token"}"#, "x"), "bad token");
        assert_eq!(
            http_error_text(b"challenge\n  required  \n", "x"),
            "challenge required"
        );
        assert_eq!(http_error_text(b"", "fallback"), "fallback");
    }

    #[test]
    fn dearmors_armored_keys() {
        let armored = include_str!("../../core/tests/fixtures/ed25519.asc");
        let raw = dearmor_pgp(armored.as_bytes());
        assert!(raw.len() > 50);
        let rearmored: Value =
            serde_json::from_str(&keyzen_core::armor_public_key_json(&raw)).unwrap();
        assert_eq!(rearmored["ok"], true);
        assert!(rearmored["armored"]
            .as_str()
            .unwrap()
            .contains("BEGIN PGP PUBLIC KEY BLOCK"));
        let garbage: Value =
            serde_json::from_str(&keyzen_core::armor_public_key_json(b"not a key")).unwrap();
        assert_eq!(garbage["ok"], false);
        assert!(garbage["armored"].is_null());
    }

    #[test]
    fn finish_download_validates_and_matches_fingerprint() {
        const FPR: &str = "02B2E1117C4F3EA5A1888D17471E5C363F5A2934";
        let armored = include_str!("../../core/tests/fixtures/ed25519.asc");
        let raw = dearmor_pgp(armored.as_bytes());

        assert!(finish_download(b"not a key".to_vec(), FPR, "armored").is_err());
        assert!(finish_download(b"not a key".to_vec(), FPR, "binary").is_err());
        let fake_armor = b"-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nAAAA\n-----END PGP PUBLIC KEY BLOCK-----\n";
        assert!(finish_download(fake_armor.to_vec(), FPR, "armored").is_err());

        let mismatch = finish_download(
            armored.as_bytes().to_vec(),
            "0000000000000000000000000000000000000000",
            "armored",
        )
        .unwrap_err();
        assert!(mismatch.contains("instead of the requested fingerprint"));

        let ok = finish_download(armored.as_bytes().to_vec(), FPR, "armored").unwrap();
        assert_eq!(ok.fpr, FPR);
        assert!(String::from_utf8_lossy(&ok.payload).contains("BEGIN PGP PUBLIC KEY BLOCK"));

        let binary = finish_download(raw.clone(), FPR, "binary").unwrap();
        assert_eq!(binary.fpr, FPR);
        assert_eq!(binary.payload, raw);
    }
}
