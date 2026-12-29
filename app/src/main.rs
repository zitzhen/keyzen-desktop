//! Keyzen Desktop native entry point: parse CLI options, load the bundled QML
//! interface and run it on a Rust `Backend` object.

use keyzen_desktop::backend::{Backend, StartupConfig};
use keyzen_desktop::qml_resources;
use qmetaobject::prelude::*;
use qmetaobject::QUrl;
use std::env;
use std::process::ExitCode;

const USAGE: &str = "\
Keyzen Desktop — native OpenPGP keyserver client

USAGE:
    keyzen-desktop [OPTIONS]

OPTIONS:
    --server <URL>              Use this keyserver for this run without saving it
    --page <page>               Open search, verify, submit, or settings
    --query <text>              Run a key search on startup
    --theme <theme>             Use system, light, or dark for this run only
    --verify-email <address>    Check an address on startup
    --submit-key <path>         Load an armored or binary public key on startup
    --screenshot <path>         Save a screenshot to <path> and exit
    --screenshot-delay <ms>     Wait before capturing (default 3000, 200-60000)
    --isolated-settings         Use a temporary settings file for this run
    --window-size <WxH>         Start with the given window size
    --help                      Show this help and exit
    --version                   Show the version and exit
";

fn parse_size(raw: &str) -> Option<(i32, i32)> {
    let lower = raw.to_ascii_lowercase();
    let (w, h) = lower.split_once('x')?;
    let w: i32 = w.parse().ok()?;
    let h: i32 = h.parse().ok()?;
    if w >= 400 && h >= 300 && w <= 10000 && h <= 10000 {
        Some((w, h))
    } else {
        None
    }
}

fn next_value(args: &mut std::iter::Peekable<impl Iterator<Item = String>>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("{flag} requires a value"))
}

fn parse_args() -> Result<StartupConfig, String> {
    let mut cfg = StartupConfig {
        screenshot_delay_ms: 3000,
        ..StartupConfig::default()
    };
    let mut args = env::args().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                std::process::exit(0);
            }
            "--version" | "-V" => {
                println!("keyzen-desktop {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--server" => cfg.server_override = Some(next_value(&mut args, "--server")?),
            "--page" => cfg.page = Some(next_value(&mut args, "--page")?),
            "--query" => cfg.query = Some(next_value(&mut args, "--query")?),
            "--theme" => cfg.theme_override = Some(next_value(&mut args, "--theme")?),
            "--verify-email" => cfg.verify_email = Some(next_value(&mut args, "--verify-email")?),
            "--submit-key" => cfg.submit_key = Some(next_value(&mut args, "--submit-key")?),
            "--screenshot" => cfg.screenshot_path = Some(next_value(&mut args, "--screenshot")?),
            "--screenshot-delay" => {
                let raw = next_value(&mut args, "--screenshot-delay")?;
                let value: i64 = raw
                    .parse()
                    .map_err(|_| format!("--screenshot-delay expects milliseconds, got {raw}"))?;
                cfg.screenshot_delay_ms = value.clamp(200, 60_000) as i32;
            }
            "--isolated-settings" => cfg.isolated_settings = true,
            "--window-size" => {
                let raw = next_value(&mut args, "--window-size")?;
                let (w, h) = parse_size(&raw)
                    .ok_or_else(|| format!("--window-size expects WIDTHxHEIGHT, got {raw}"))?;
                cfg.window_width = Some(w);
                cfg.window_height = Some(h);
            }
            other => return Err(format!("unknown option: {other}")),
        }
    }
    if let Some(page) = cfg.page.as_deref() {
        if !matches!(page, "search" | "verify" | "submit" | "settings") {
            return Err(format!(
                "unknown page: {page} (expected search, verify, submit, or settings)"
            ));
        }
    }
    if let Some(theme) = cfg.theme_override.as_deref() {
        if !matches!(theme, "system" | "light" | "dark") {
            return Err(format!("unknown theme: {theme} (expected system, light, or dark)"));
        }
    }
    Ok(cfg)
}

fn main() -> ExitCode {
    let cfg = match parse_args() {
        Ok(cfg) => cfg,
        Err(error) => {
            eprintln!("keyzen-desktop: {error}");
            eprintln!("Try 'keyzen-desktop --help' for usage.");
            return ExitCode::from(2);
        }
    };

    if env::var("QT_QPA_PLATFORM").as_deref() == Ok("offscreen")
        && env::var("QT_QUICK_BACKEND").is_err()
    {
        env::set_var("QT_QUICK_BACKEND", "software");
    }

    qml_resources::qml_resources();
    let mut engine = QmlEngine::new();
    let backend = QObjectBox::new(Backend::new(cfg));
    engine.set_object_property("kzBackend".into(), backend.pinned());
    engine.load_url(QUrl::from(QString::from("qrc:/qml/Main.qml")));
    engine.exec();
    std::process::exit(0);
}
