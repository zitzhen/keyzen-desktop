//! QML-facing application backend.
//!
//! `Backend` is a `QObject` exposed as the `backend` context property. It owns
//! the settings, drives the synchronous network client on worker threads and
//! updates its properties on the Qt main thread through `queued_callback`.

use qmetaobject::prelude::*;
use qmetaobject::queued_callback;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

use crate::client::{self, DownloadedKey, SubmitOutcome};
use crate::settings::{
    self, isolated_settings_file, SettingsData, DEFAULT_TIMEOUT, MAX_TIMEOUT, MIN_TIMEOUT,
};

#[derive(Debug, Clone, Default)]
pub struct StartupConfig {
    pub server_override: Option<String>,
    pub page: Option<String>,
    pub query: Option<String>,
    pub theme_override: Option<String>,
    pub verify_email: Option<String>,
    pub submit_key: Option<String>,
    pub screenshot_path: Option<String>,
    pub screenshot_delay_ms: i32,
    pub isolated_settings: bool,
    pub window_width: Option<i32>,
    pub window_height: Option<i32>,
}

#[derive(Debug, Clone)]
struct PendingDownload {
    payload: Vec<u8>,
    suggested_name: String,
}

fn json_string<T: serde::Serialize>(value: &T) -> QString {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "null".to_string())
        .into()
}

fn classify_value(input: &str) -> Value {
    serde_json::from_str(&keyzen_core::classify_query(input)).unwrap_or_else(|_| json!({}))
}

fn error_sentence(mut error: String) -> String {
    error = error.trim().to_string();
    if let Some(first) = error.chars().next() {
        let upper: String = first.to_uppercase().collect();
        error.replace_range(0..first.len_utf8(), &upper);
    }
    if !error.ends_with('.') && !error.ends_with('!') {
        error.push('.');
    }
    error
}

fn path_from_qml(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed.starts_with("file://") {
        if let Ok(url) = url::Url::parse(trimmed) {
            if let Ok(path) = url.to_file_path() {
                return path;
            }
        }
    }
    PathBuf::from(trimmed)
}

#[derive(QObject, Default)]
pub struct Backend {
    base: qt_base_class!(trait QObject),

    // --- Window and startup options -------------------------------------
    window_width: qt_property!(i32; CONST),
    window_height: qt_property!(i32; CONST),
    startup_query: qt_property!(QString; CONST),
    startup_verify_email: qt_property!(QString; CONST),
    submit_text: qt_property!(QString; NOTIFY submit_text_changed),
    submit_text_changed: qt_signal!(),
    screenshot_path: qt_property!(QString; CONST),
    screenshot_delay_ms: qt_property!(i32; CONST),

    // --- Shell ----------------------------------------------------------
    page: qt_property!(QString; NOTIFY page_changed),
    page_changed: qt_signal!(),
    theme_mode: qt_property!(QString; NOTIFY settings_changed),
    dark: qt_property!(bool; NOTIFY theme_changed),
    theme_changed: qt_signal!(),
    server_url: qt_property!(QString; NOTIFY server_changed),
    server_host: qt_property!(QString; NOTIFY server_changed),
    server_changed: qt_signal!(),
    server_state: qt_property!(QString; NOTIFY server_state_changed),
    server_detail: qt_property!(QString; NOTIFY server_state_changed),
    server_state_changed: qt_signal!(),
    timeout_seconds: qt_property!(i32; NOTIFY settings_changed),
    export_format: qt_property!(QString; NOTIFY settings_changed),
    settings_changed: qt_signal!(),
    history_json: qt_property!(QString; NOTIFY history_changed),
    history_changed: qt_signal!(),
    status_text: qt_property!(QString; NOTIFY status_changed),
    status_changed: qt_signal!(),

    // --- Search ---------------------------------------------------------
    search_state: qt_property!(QString; NOTIFY search_changed),
    search_busy: qt_property!(bool; NOTIFY search_changed),
    search_summary: qt_property!(QString; NOTIFY search_changed),
    search_message: qt_property!(QString; NOTIFY search_changed),
    search_warning: qt_property!(QString; NOTIFY search_changed),
    search_results_json: qt_property!(QString; NOTIFY search_changed),
    search_all_unverified: qt_property!(bool; NOTIFY search_changed),
    search_empty_title: qt_property!(QString; NOTIFY search_changed),
    search_empty_body: qt_property!(QString; NOTIFY search_changed),
    search_changed: qt_signal!(),

    // --- Verify ---------------------------------------------------------
    verify_state: qt_property!(QString; NOTIFY verify_changed),
    verify_busy: qt_property!(bool; NOTIFY verify_changed),
    verify_summary: qt_property!(QString; NOTIFY verify_changed),
    verify_message: qt_property!(QString; NOTIFY verify_changed),
    verify_results_json: qt_property!(QString; NOTIFY verify_changed),
    verify_changed: qt_signal!(),
    resend_state: qt_property!(QString; NOTIFY resend_changed),
    resend_message: qt_property!(QString; NOTIFY resend_changed),
    resend_kind: qt_property!(QString; NOTIFY resend_changed),
    resend_changed: qt_signal!(),

    // --- Submit ---------------------------------------------------------
    submit_preview_json: qt_property!(QString; NOTIFY submit_changed),
    submit_notice: qt_property!(QString; NOTIFY submit_changed),
    submit_notice_kind: qt_property!(QString; NOTIFY submit_changed),
    submit_valid: qt_property!(bool; NOTIFY submit_changed),
    submit_busy: qt_property!(bool; NOTIFY submit_changed),
    submit_result_message: qt_property!(QString; NOTIFY submit_changed),
    submit_result_ok: qt_property!(bool; NOTIFY submit_changed),
    submit_success_json: qt_property!(QString; NOTIFY submit_changed),
    submit_changed: qt_signal!(),

    // --- Settings -------------------------------------------------------
    settings_notice: qt_property!(QString; NOTIFY settings_notice_changed),
    settings_notice_kind: qt_property!(QString; NOTIFY settings_notice_changed),
    settings_notice_changed: qt_signal!(),
    connection_state: qt_property!(QString; NOTIFY connection_changed),
    connection_message: qt_property!(QString; NOTIFY connection_changed),
    connection_changed: qt_signal!(),

    // --- Downloads ------------------------------------------------------
    download_state: qt_property!(QString; NOTIFY download_changed),
    download_message: qt_property!(QString; NOTIFY download_changed),
    download_kind: qt_property!(QString; NOTIFY download_changed),
    download_suggested: qt_property!(QString; NOTIFY download_changed),
    download_fpr: qt_property!(QString; NOTIFY download_changed),
    download_changed: qt_signal!(),

    // --- Methods exposed to QML ----------------------------------------
    select_page: qt_method!(fn select_page(&mut self, page: String) {
        self.set_page(&page);
    }),
    classify: qt_method!(fn classify(&self, input: String) -> QString {
        keyzen_core::classify_query(&input).into()
    }),
    search: qt_method!(fn search(&mut self, query: String) {
        self.run_search(&query);
    }),
    probe_server: qt_method!(fn probe_server(&mut self) {
        self.start_probe();
    }),
    check_address: qt_method!(fn check_address(&mut self, email: String) {
        self.run_check_address(&email);
    }),
    resend_verify: qt_method!(fn resend_verify(&mut self, fpr: String, email: String) {
        self.run_resend(&fpr, &email);
    }),
    load_submit_file: qt_method!(fn load_submit_file(&mut self, path: String) -> QString {
        self.load_submit_file_internal(&path)
    }),
    inspect_submit: qt_method!(fn inspect_submit(&mut self, text: String) {
        self.run_inspection(&text);
    }),
    clear_submit: qt_method!(fn clear_submit(&mut self) {
        self.clear_submit_internal();
    }),
    submit_key: qt_method!(fn submit_key(&mut self, text: String, turnstile: String, bearer: String) {
        self.run_submit(&text, &turnstile, &bearer);
    }),
    download_key: qt_method!(fn download_key(&mut self, fpr: String) {
        self.run_download(&fpr);
    }),
    save_downloaded: qt_method!(fn save_downloaded(&mut self, path: String) {
        self.save_downloaded_internal(&path);
    }),
    cancel_download: qt_method!(fn cancel_download(&mut self) {
        self.download_seq = self.download_seq.wrapping_add(1);
        self.pending_download = None;
        self.download_state = "idle".into();
        self.download_message = QString::default();
        self.download_kind = "ok".into();
        self.download_suggested = QString::default();
        self.download_fpr = QString::default();
        self.download_changed();
        self.set_status("Download cancelled.");
    }),
    test_connection: qt_method!(fn test_connection(&mut self, url: String) {
        self.run_connection_test(&url);
    }),
    save_settings: qt_method!(fn save_settings(&mut self, url: String, theme: String, format: String, timeout: i32) -> bool {
        self.save_settings_internal(&url, &theme, &format, timeout)
    }),
    reset_settings: qt_method!(fn reset_settings(&mut self) {
        self.reset_settings_internal();
    }),
    note_copied: qt_method!(fn note_copied(&mut self) {
        self.set_status("Copied gpg command to clipboard.");
    }),

    // --- Internal state -------------------------------------------------
    settings_path: PathBuf,
    settings: SettingsData,
    last_query: String,
    lookup_seq: u64,
    probe_seq: u64,
    check_seq: u64,
    resend_seq: u64,
    submit_seq: u64,
    download_seq: u64,
    connection_seq: u64,
    pending_download: Option<PendingDownload>,
}

impl Backend {
    pub fn new(cfg: StartupConfig) -> Self {
        let settings_path = if cfg.isolated_settings {
            isolated_settings_file()
        } else {
            settings::settings_file()
        };
        let mut data = settings::load_from(&settings_path);
        let theme_mode = match cfg.theme_override.as_deref() {
            Some(value) if matches!(value, "system" | "light" | "dark") => value.to_string(),
            _ => data.theme.clone(),
        };
        if let Some(server) = cfg.server_override.as_deref() {
            if let Ok(normalized) = client::normalize_server_url(server) {
                data.server_url = normalized;
            }
        }
        let dark = theme_mode == "dark";
        let host = client::host_of(&data.server_url);
        let history = json_string(&data.history);
        let width = cfg.window_width.unwrap_or(1180);
        let height = cfg.window_height.unwrap_or(800);
        let mut backend = Backend {
            base: Default::default(),
            window_width: width,
            window_height: height,
            startup_query: cfg.query.clone().unwrap_or_default().into(),
            startup_verify_email: cfg.verify_email.clone().unwrap_or_default().into(),
            submit_text: QString::default(),
            submit_text_changed: Default::default(),
            screenshot_path: cfg.screenshot_path.clone().unwrap_or_default().into(),
            screenshot_delay_ms: cfg.screenshot_delay_ms.max(200),
            page: "search".into(),
            page_changed: Default::default(),
            theme_mode: theme_mode.clone().into(),
            dark,
            theme_changed: Default::default(),
            server_url: data.server_url.clone().into(),
            server_host: host.into(),
            server_changed: Default::default(),
            server_state: "checking".into(),
            server_detail: "Checking…".into(),
            server_state_changed: Default::default(),
            timeout_seconds: data.timeout_seconds,
            export_format: data.export_format.clone().into(),
            settings_changed: Default::default(),
            history_json: history,
            history_changed: Default::default(),
            status_text: "Ready.".into(),
            status_changed: Default::default(),
            search_state: "idle".into(),
            search_busy: false,
            search_summary: QString::default(),
            search_message: QString::default(),
            search_warning: QString::default(),
            search_results_json: "[]".into(),
            search_all_unverified: false,
            search_empty_title: QString::default(),
            search_empty_body: QString::default(),
            search_changed: Default::default(),
            verify_state: "idle".into(),
            verify_busy: false,
            verify_summary: QString::default(),
            verify_message: QString::default(),
            verify_results_json: "[]".into(),
            verify_changed: Default::default(),
            resend_state: "idle".into(),
            resend_message: QString::default(),
            resend_kind: "ok".into(),
            resend_changed: Default::default(),
            submit_preview_json: "[]".into(),
            submit_notice: QString::default(),
            submit_notice_kind: "bad".into(),
            submit_valid: false,
            submit_busy: false,
            submit_result_message: QString::default(),
            submit_result_ok: false,
            submit_success_json: "{}".into(),
            submit_changed: Default::default(),
            settings_notice: QString::default(),
            settings_notice_kind: "ok".into(),
            settings_notice_changed: Default::default(),
            connection_state: "idle".into(),
            connection_message: QString::default(),
            connection_changed: Default::default(),
            download_state: "idle".into(),
            download_message: QString::default(),
            download_kind: "ok".into(),
            download_suggested: QString::default(),
            download_fpr: QString::default(),
            download_changed: Default::default(),
            settings_path,
            settings: data,
            last_query: String::new(),
            lookup_seq: 0,
            probe_seq: 0,
            check_seq: 0,
            resend_seq: 0,
            submit_seq: 0,
            download_seq: 0,
            connection_seq: 0,
            pending_download: None,
            ..Default::default()
        };
        let page = if let Some(page) = cfg.page.as_deref() {
            if matches!(page, "search" | "verify" | "submit" | "settings") {
                page.to_string()
            } else {
                "search".to_string()
            }
        } else if cfg.verify_email.is_some() {
            "verify".into()
        } else if cfg.submit_key.is_some() {
            "submit".into()
        } else {
            "search".into()
        };
        backend.page = page.into();
        if let Some(path) = cfg.submit_key.as_deref() {
            backend.load_submit_file_internal(path);
        }
        backend
    }

    fn set_status(&mut self, text: &str) {
        self.status_text = text.to_string().into();
        self.status_changed();
    }

    fn set_page(&mut self, page: &str) {
        let page = if matches!(page, "search" | "verify" | "submit" | "settings") {
            page
        } else {
            "search"
        };
        if self.page.to_string() != page {
            self.page = page.to_string().into();
            self.page_changed();
        }
    }

    fn start_probe(&mut self) {
        self.probe_seq += 1;
        let seq = self.probe_seq;
        self.server_state = "checking".into();
        self.server_detail = "Checking…".into();
        self.server_state_changed();
        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let deliver = queued_callback(move |(ok, detail): (bool, String)| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.probe_seq != seq {
                    return;
                }
                b.server_state = if ok { "online" } else { "offline" }.into();
                b.server_detail = detail.into();
                b.server_state_changed();
            }
        });
        std::thread::spawn(move || {
            let (ok, detail, _host) = client::probe_server(&server, timeout);
            deliver((ok, detail));
        });
    }

    fn run_search(&mut self, query: &str) {
        let raw = query.trim();
        let classified = classify_value(raw);
        let kind = classified
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("empty");
        match kind {
            "empty" => {
                self.search_state = "idle".into();
                self.search_busy = false;
                self.search_summary = QString::default();
                self.search_message = QString::default();
                self.search_warning = QString::default();
                self.search_results_json = "[]".into();
                self.search_changed();
                return;
            }
            "unsupported" => {
                let reason = classified
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let warning = if reason == "short-key-id" {
                    "Short key IDs (8 hex digits) are not answered because they collide. Use the full fingerprint or the 16-digit key ID."
                } else {
                    "32-digit fingerprints belong to obsolete v3 keys, which are not supported."
                };
                self.search_state = "unsupported".into();
                self.search_busy = false;
                self.search_summary = QString::default();
                self.search_message = QString::default();
                self.search_results_json = "[]".into();
                self.search_warning = warning.into();
                self.search_changed();
                self.set_status("Query not sent: unsupported key identifier.");
                return;
            }
            _ => {}
        }
        let normalized = classified
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or(raw)
            .to_string();
        self.last_query = normalized.clone();
        self.settings.record_search(&normalized);
        let _ = settings::save_to(&self.settings_path, &self.settings);
        self.history_json = json_string(&self.settings.history);
        self.history_changed();

        self.lookup_seq += 1;
        let seq = self.lookup_seq;
        self.search_state = "loading".into();
        self.search_busy = true;
        self.search_summary = "Searching…".into();
        self.search_message = QString::default();
        self.search_warning = QString::default();
        self.search_results_json = "[]".into();
        self.search_changed();
        self.set_status(&format!("Searching for {normalized}…"));

        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let active_kind = kind.to_string();
        let deliver = queued_callback(move |outcome: Result<client::LookupOutcome, String>| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.lookup_seq != seq {
                    return;
                }
                b.search_busy = false;
                match outcome {
                    Ok(outcome) => {
                        let keys = outcome
                            .result
                            .get("keys")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default();
                        if keys.is_empty() {
                            b.search_state = "empty".into();
                            b.search_summary = QString::default();
                            b.search_results_json = "[]".into();
                            if active_kind == "fpr" {
                                b.search_empty_title = "No key found".into();
                                b.search_empty_body = "No key with that fingerprint is stored here.".into();
                            } else if active_kind == "keyid" {
                                b.search_empty_title = "No key found".into();
                                b.search_empty_body = "No key with that key ID is stored here.".into();
                            } else {
                                b.search_empty_title = "No verified key matches".into();
                                b.search_empty_body = "Keys appear in name and address search only after their owner confirms the address. If you know the fingerprint, search for that instead.".into();
                            }
                            b.search_changed();
                            b.set_status("No keys found.");
                        } else {
                            let mut seen = std::collections::HashSet::new();
                            let mut shown = Vec::new();
                            for key in &keys {
                                let fpr = key
                                    .get("fpr")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_ascii_uppercase();
                                if seen.insert(fpr) {
                                    shown.push(key.clone());
                                }
                            }
                            let n = shown.len();
                            b.search_state = "results".into();
                            b.search_all_unverified = outcome.all_unverified;
                            b.search_summary = if keys.len() >= 21 {
                                "Showing the first 21 keys. Narrow the search to see others.".into()
                            } else if n == 1 {
                                "1 key found.".into()
                            } else {
                                format!("{n} keys found.").into()
                            };
                            b.search_results_json = json_string(&shown);
                            b.search_changed();
                            b.set_status(&format!(
                                "Search finished: {}.",
                                if n == 1 {
                                    "1 key".to_string()
                                } else {
                                    format!("{n} keys")
                                }
                            ));
                        }
                    }
                    Err(message) => {
                        b.search_state = "error".into();
                        b.search_summary = QString::default();
                        b.search_results_json = "[]".into();
                        b.search_message = message.clone().into();
                        b.search_changed();
                        b.set_status(&message);
                    }
                }
            }
        });
        std::thread::spawn(move || {
            let outcome = client::lookup(&server, timeout, &normalized);
            deliver(outcome);
        });
    }

    fn run_check_address(&mut self, email: &str) {
        let classified = classify_value(email);
        if classified.get("kind").and_then(Value::as_str) != Some("email") {
            self.verify_state = "error".into();
            self.verify_busy = false;
            self.verify_results_json = "[]".into();
            self.verify_summary = QString::default();
            self.verify_message = "Enter a full email address, for example name@example.com.".into();
            self.verify_changed();
            return;
        }
        let normalized = classified
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.check_seq += 1;
        let seq = self.check_seq;
        self.verify_state = "loading".into();
        self.verify_busy = true;
        self.verify_summary = "Checking…".into();
        self.verify_message = QString::default();
        self.verify_results_json = "[]".into();
        self.verify_changed();
        self.set_status(&format!("Checking {normalized}…"));

        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let deliver = queued_callback(move |outcome: Result<client::LookupOutcome, String>| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.check_seq != seq {
                    return;
                }
                b.verify_busy = false;
                match outcome {
                    Ok(outcome) => {
                        let keys = outcome
                            .result
                            .get("keys")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default();
                        if keys.is_empty() {
                            b.verify_state = "empty".into();
                            b.verify_summary = QString::default();
                            b.verify_results_json = "[]".into();
                            b.verify_changed();
                            b.set_status("No published key for that address.");
                        } else {
                            let n = keys.len();
                            b.verify_state = "results".into();
                            b.verify_summary = format!(
                                "A key is published for this address. {} found.",
                                if n == 1 {
                                    "1 key".to_string()
                                } else {
                                    format!("{n} keys")
                                }
                            )
                            .into();
                            b.verify_results_json = json_string(&keys);
                            b.verify_changed();
                            b.set_status(&format!(
                                "Found {} for this address.",
                                if n == 1 {
                                    "1 key".to_string()
                                } else {
                                    format!("{n} keys")
                                }
                            ));
                        }
                    }
                    Err(message) => {
                        b.verify_state = "error".into();
                        b.verify_summary = QString::default();
                        b.verify_results_json = "[]".into();
                        b.verify_message = message.clone().into();
                        b.verify_changed();
                        b.set_status(&message);
                    }
                }
            }
        });
        std::thread::spawn(move || {
            let outcome = client::lookup(&server, timeout, &normalized);
            deliver(outcome);
        });
    }

    fn run_resend(&mut self, fpr: &str, email: &str) {
        let fpr_kind = classify_value(fpr);
        let email_kind = classify_value(email);
        if fpr_kind.get("kind").and_then(Value::as_str) != Some("fpr")
            || email_kind.get("kind").and_then(Value::as_str) != Some("email")
        {
            return;
        }
        let clean_fpr = fpr_kind
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let clean_email = email_kind
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.resend_seq += 1;
        let seq = self.resend_seq;
        self.resend_state = "sending".into();
        self.resend_message = QString::default();
        self.resend_changed();
        self.set_status("Requesting a new confirmation email…");

        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let deliver = queued_callback(move |outcome: Result<String, String>| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.resend_seq != seq {
                    return;
                }
                match outcome {
                    Ok(message) => {
                        b.resend_state = "done".into();
                        b.resend_kind = "ok".into();
                        b.resend_message = message.clone().into();
                        b.resend_changed();
                        b.set_status(&message);
                    }
                    Err(message) => {
                        b.resend_state = "done".into();
                        b.resend_kind = "bad".into();
                        b.resend_message = message.clone().into();
                        b.resend_changed();
                        b.set_status(&message);
                    }
                }
            }
        });
        std::thread::spawn(move || {
            let outcome = client::request_verify(&server, timeout, &clean_fpr, &clean_email);
            deliver(outcome);
        });
    }

    fn run_inspection(&mut self, text: &str) {
        let trimmed = text.trim();
        self.submit_preview_json = "[]".into();
        self.submit_result_ok = false;
        self.submit_success_json = "{}".into();
        if trimmed.is_empty() {
            self.submit_valid = false;
            self.submit_notice = QString::default();
            self.submit_changed();
            return;
        }
        let result: Value =
            serde_json::from_str(&keyzen_core::inspect_key(trimmed)).unwrap_or_else(|_| json!({}));
        if result.get("ok").and_then(Value::as_bool) != Some(true) {
            self.submit_valid = false;
            let error = result
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("could not read the key")
                .to_string();
            let lower = error.to_ascii_lowercase();
            let message = if lower.contains("private") {
                "This is a private key block. Never upload a private key — only public keys can be published. Generate a new key if this one was ever pasted somewhere unsafe.".to_string()
            } else if lower.contains("checksum") {
                "Local check failed: the armor checksum does not match, so the block was probably cut off or edited. Copy it again from the original source.".to_string()
            } else {
                format!("Local check failed: {}", error_sentence(error))
            };
            self.submit_notice = message.into();
            self.submit_notice_kind = "bad".into();
            self.submit_changed();
            self.set_status("Local key check failed.");
            return;
        }
        let keys = result
            .get("keys")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if keys.is_empty() {
            self.submit_valid = false;
            self.submit_notice = "Local check failed: no public key was found in that block.".into();
            self.submit_notice_kind = "bad".into();
            self.submit_changed();
            self.set_status("Local key check failed.");
            return;
        }
        let n = keys.len();
        self.submit_preview_json = json_string(&keys);
        self.submit_valid = true;
        self.submit_notice = QString::default();
        self.submit_changed();
        self.set_status(&if n == 1 {
            "Local check passed: 1 public key.".to_string()
        } else {
            format!("Local check passed: {n} public keys.")
        });
    }

    fn load_submit_file_internal(&mut self, raw_path: &str) -> QString {
        let path = path_from_qml(raw_path);
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| raw_path.to_string());
        const MAX_KEY_FILE_BYTES: u64 = 4 * 1024 * 1024;
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                self.submit_notice = format!("Could not open {name}: {error}").into();
                self.submit_notice_kind = "bad".into();
                self.submit_changed();
                return QString::default();
            }
        };
        if meta.len() > MAX_KEY_FILE_BYTES {
            self.submit_notice = "That file is larger than 4 MB and does not look like a public key.".into();
            self.submit_notice_kind = "bad".into();
            self.submit_changed();
            return QString::default();
        }
        let data = match fs::read(&path) {
            Ok(data) => data,
            Err(error) => {
                self.submit_notice = format!("Could not open {name}: {error}").into();
                self.submit_notice_kind = "bad".into();
                self.submit_changed();
                return QString::default();
            }
        };
        if String::from_utf8_lossy(&data).trim().is_empty() {
            self.submit_notice = format!("{name} is empty.").into();
            self.submit_notice_kind = "bad".into();
            self.submit_changed();
            return QString::default();
        }
        if data
            .windows(b"-----BEGIN PGP".len())
            .any(|w| w == b"-----BEGIN PGP")
        {
            let text = format!("{}\n", String::from_utf8_lossy(&data).trim());
            self.submit_text = text.clone().into();
            self.submit_text_changed();
            self.run_inspection(&text);
            self.set_status(&format!("Loaded {name}."));
            return text.into();
        }
        let armored: Value =
            serde_json::from_str(&keyzen_core::armor_public_key_json(&data)).unwrap_or_else(|_| json!({}));
        if armored.get("ok").and_then(Value::as_bool) != Some(true) {
            self.submit_notice = format!("{name} is not an OpenPGP public key.").into();
            self.submit_notice_kind = "bad".into();
            self.submit_changed();
            return QString::default();
        }
        let text = armored
            .get("armored")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.submit_text = text.clone().into();
        self.submit_text_changed();
        self.run_inspection(&text);
        self.set_status(&format!("Loaded {name} and converted it to ASCII armor."));
        text.into()
    }

    fn clear_submit_internal(&mut self) {
        self.submit_text = QString::default();
        self.submit_text_changed();
        self.submit_preview_json = "[]".into();
        self.submit_notice = QString::default();
        self.submit_valid = false;
        self.submit_busy = false;
        self.submit_result_message = QString::default();
        self.submit_success_json = "{}".into();
        self.submit_changed();
        self.set_status("Form cleared.");
    }

    fn run_submit(&mut self, text: &str, turnstile: &str, bearer: &str) {
        if self.submit_busy {
            return;
        }
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.submit_seq += 1;
        let seq = self.submit_seq;
        self.submit_busy = true;
        self.submit_result_message = QString::default();
        self.submit_success_json = "{}".into();
        self.submit_changed();
        self.set_status("Submitting public key…");

        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let turnstile = turnstile.to_string();
        let bearer = bearer.to_string();
        let deliver = queued_callback(move |outcome: SubmitOutcome| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.submit_seq != seq {
                    return;
                }
                b.submit_busy = false;
                if !outcome.ok {
                    let mut message = outcome.message.clone();
                    if message.to_ascii_lowercase().contains("challenge") {
                        message.push_str(" Use \"Open web submit page\" to solve the Cloudflare challenge in a browser, or enter an operator token.");
                    }
                    b.submit_result_ok = false;
                    b.submit_result_message = message.clone().into();
                    b.submit_changed();
                    b.set_status(&outcome.message);
                    return;
                }
                b.submit_result_ok = true;
                b.submit_result_message = outcome.message.clone().into();
                let mut info = if outcome.info.is_object() {
                    outcome.info.clone()
                } else {
                    json!({})
                };
                if let Some(fpr) = info.get("fpr").and_then(Value::as_str) {
                    info["fpr"] = json!(fpr.to_ascii_uppercase());
                }
                b.submit_success_json = json_string(&info);
                b.submit_changed();
                b.set_status("Key submitted.");
            }
        });
        std::thread::spawn(move || {
            let outcome = client::submit_key(&server, timeout, &trimmed, &turnstile, &bearer);
            deliver(outcome);
        });
    }

    fn run_download(&mut self, raw_fpr: &str) {
        if self.download_state.to_string() == "busy" || self.download_state.to_string() == "ready" {
            return;
        }
        let fpr = client::clean_fingerprint(raw_fpr);
        self.download_seq += 1;
        let seq = self.download_seq;
        self.download_state = "busy".into();
        self.download_fpr = fpr.clone().into();
        self.download_message = QString::default();
        self.download_changed();
        self.set_status(&format!("Downloading key {fpr}…"));

        let qptr = QPointer::from(&*self);
        let server = self.server_url.to_string();
        let timeout = self.timeout_seconds as u64;
        let format = self.export_format.to_string();
        let deliver = queued_callback(move |outcome: Result<DownloadedKey, String>| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.download_seq != seq {
                    return;
                }
                match outcome {
                    Ok(download) => {
                        b.download_suggested = download.suggested_name.clone().into();
                        b.download_fpr = download.fpr.clone().into();
                        b.pending_download = Some(PendingDownload {
                            payload: download.payload,
                            suggested_name: download.suggested_name,
                        });
                        b.download_state = "ready".into();
                        b.download_changed();
                        b.set_status("Choose where to save the public key.");
                    }
                    Err(message) => {
                        let mut text = message;
                        if !text.ends_with('.') {
                            text.push('.');
                        }
                        b.download_state = "error".into();
                        b.download_kind = "bad".into();
                        b.download_message = format!("Download failed: {text}").into();
                        b.download_changed();
                        b.set_status(&format!("Download failed: {text}"));
                    }
                }
            }
        });
        std::thread::spawn(move || {
            let outcome = client::download_key(&server, timeout, &fpr, &format);
            deliver(outcome);
        });
    }

    fn save_downloaded_internal(&mut self, raw_path: &str) {
        let Some(pending) = self.pending_download.clone() else {
            self.download_state = "idle".into();
            self.download_changed();
            return;
        };
        let path = path_from_qml(raw_path);
        match fs::write(&path, &pending.payload) {
            Ok(()) => {
                let display = path.to_string_lossy().to_string();
                self.pending_download = None;
                self.download_state = "idle".into();
                self.download_kind = "ok".into();
                self.download_message = format!("Saved {}.", pending.suggested_name).into();
                self.download_changed();
                self.set_status(&format!("Key saved to {display}"));
            }
            Err(error) => {
                self.download_state = "error".into();
                self.download_kind = "bad".into();
                self.download_message = format!(
                    "Could not save {}: {error}",
                    path.to_string_lossy()
                )
                .into();
                self.download_changed();
                self.set_status(&format!("Could not save key: {error}"));
            }
        }
    }

    fn run_connection_test(&mut self, url: &str) {
        let normalized = match client::normalize_server_url(url) {
            Ok(url) => url,
            Err(error) => {
                self.connection_state = "fail".into();
                self.connection_message = error.into();
                self.connection_changed();
                return;
            }
        };
        self.connection_seq += 1;
        let seq = self.connection_seq;
        self.connection_state = "testing".into();
        self.connection_message = format!("Checking {normalized}/.well-known/openpgpkey/policy…").into();
        self.connection_changed();
        let qptr = QPointer::from(&*self);
        let timeout = self.timeout_seconds as u64;
        let deliver = queued_callback(move |(ok, detail): (bool, String)| {
            if let Some(this) = qptr.as_pinned() {
                let mut b = this.borrow_mut();
                if b.connection_seq != seq {
                    return;
                }
                if ok {
                    b.connection_state = "ok".into();
                    b.connection_message = format!("Connected: {detail}").into();
                    b.connection_changed();
                    b.set_status(&format!("Connection test passed: {detail}"));
                } else {
                    b.connection_state = "fail".into();
                    b.connection_message = format!("Connection test failed: {detail}").into();
                    b.connection_changed();
                    b.set_status(&format!("Connection test failed: {detail}"));
                }
            }
        });
        std::thread::spawn(move || {
            let (ok, detail, _host) = client::probe_server(&normalized, timeout);
            deliver((ok, detail));
        });
    }

    fn save_settings_internal(&mut self, url: &str, theme: &str, format: &str, timeout: i32) -> bool {
        let normalized = match client::normalize_server_url(url) {
            Ok(url) => url,
            Err(error) => {
                self.settings_notice = error.into();
                self.settings_notice_kind = "bad".into();
                self.settings_notice_changed();
                return false;
            }
        };
        let theme = if matches!(theme, "system" | "light" | "dark") {
            theme.to_string()
        } else {
            "system".to_string()
        };
        let format = if format == "binary" { "binary" } else { "armored" }.to_string();
        let timeout = timeout.clamp(MIN_TIMEOUT, MAX_TIMEOUT);
        let url_changed = normalized != self.server_url.to_string();
        self.settings.server_url = normalized.clone();
        self.settings.theme = theme.clone();
        self.settings.export_format = format.clone();
        self.settings.timeout_seconds = timeout;
        if let Err(error) = settings::save_to(&self.settings_path, &self.settings) {
            self.settings_notice = error.into();
            self.settings_notice_kind = "bad".into();
            self.settings_notice_changed();
            return false;
        }
        self.server_url = normalized.clone().into();
        self.server_host = client::host_of(&normalized).into();
        self.theme_mode = theme.clone().into();
        self.dark = theme == "dark";
        self.timeout_seconds = timeout;
        self.export_format = format.into();
        self.settings_changed();
        self.theme_changed();
        self.server_changed();
        let notice = if url_changed {
            format!("Settings saved. Server changed to {normalized}; searches now go there.")
        } else {
            "Settings saved.".to_string()
        };
        self.settings_notice = notice.into();
        self.settings_notice_kind = "ok".into();
        self.settings_notice_changed();
        self.set_status("Settings saved.");
        if url_changed {
            self.connection_state = "idle".into();
            self.connection_message = QString::default();
            self.connection_changed();
            self.start_probe();
            if !self.last_query.is_empty() {
                let last = self.last_query.clone();
                self.run_search(&last);
            }
        }
        true
    }

    fn reset_settings_internal(&mut self) {
        let defaults = SettingsData {
            server_url: client::default_server_url().to_string(),
            timeout_seconds: DEFAULT_TIMEOUT,
            theme: "system".to_string(),
            export_format: "armored".to_string(),
            history: self.settings.history.clone(),
        };
        if let Err(error) = settings::save_to(&self.settings_path, &defaults) {
            self.settings_notice = format!("Could not reset settings: {error}").into();
            self.settings_notice_kind = "bad".into();
            self.settings_notice_changed();
            self.set_status("Could not reset settings.");
            return;
        }
        self.settings = defaults;
        self.server_url = self.settings.server_url.clone().into();
        self.server_host = client::host_of(&self.settings.server_url).into();
        self.theme_mode = "system".into();
        self.dark = false;
        self.timeout_seconds = DEFAULT_TIMEOUT;
        self.export_format = "armored".into();
        self.settings_changed();
        self.theme_changed();
        self.server_changed();
        self.settings_notice = "Defaults restored and saved.".into();
        self.settings_notice_kind = "ok".into();
        self.settings_notice_changed();
        self.set_status("Settings saved.");
        self.connection_state = "idle".into();
        self.connection_message = QString::default();
        self.connection_changed();
        self.start_probe();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_sentence_capitalizes_and_punctuates() {
        assert_eq!(error_sentence("bad crc".into()), "Bad crc.");
        assert_eq!(error_sentence("already fine!".into()), "Already fine!");
    }

    #[test]
    fn file_urls_are_decoded() {
        let path = path_from_qml("file:///tmp/My%20Key.asc");
        assert_eq!(path, PathBuf::from("/tmp/My Key.asc"));
        assert_eq!(path_from_qml("/tmp/key.asc"), PathBuf::from("/tmp/key.asc"));
    }
}
