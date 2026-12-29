# Keyzen Desktop

A native desktop client for the [Keyzen](https://keyzen.zitzhen.cn) OpenPGP
keyserver, written in **Rust** with a **Qt 6 / QML** interface. There is no
C++ application code: `qmetaobject` exposes a Rust `QObject` backend to QML,
and the same Rust workspace owns the protocol core (query classification, MR
index parsing, armor handling and OpenPGP key inspection).

The interface follows the website's light and dark palettes, keeps all
user-visible copy in English, and makes every server response — including
errors, rate limits and the Turnstile requirement — readable without a
browser.

## Features

- **Search keys** by fingerprint, long key ID, email address or name. Queries
  are classified locally with the same rules as the website: ambiguous short
  key IDs (8 hex digits) and obsolete v3 fingerprints are refused with an
  explanation instead of being sent. Results show verification state,
  revocation and expiry badges, user IDs and a ready-to-copy `gpg --recv-keys`
  command.
- **Download public keys** in armored (`.asc`) or binary (`.gpg`) form. The
  client asks VKS for the exact fingerprint and falls back to HKP `op=get` if
  the key is not served by fingerprint; either format is converted on the fly.
  Downloads for unverified keys stay disabled.
- **Verify an address**: look up the key behind an email address, or ask the
  server to resend the confirmation email for a published key. A 404 ("that
  address is not a user ID on this key") and a 429 with `Retry-After` are shown
  as plain sentences.
- **Submit a public key**: paste armored text or open an `.asc` / binary
  `.gpg` file (binaries are armored automatically). The Rust core inspects the
  key locally before anything is uploaded: packets, fingerprint, user IDs,
  subkeys, CRC errors and a clear warning when the input is a private key
  block. The upload form carries an optional Turnstile token and operator
  token; when the server still asks for a challenge, the app links to the
  hosted web submit page.
- **Settings**: keyserver URL with a "Test connection" probe that checks
  `/.well-known/openpgpkey/policy` for WKD support, System / Light / Dark
  appearance, default download format (armored or binary), request timeout
  (3–120 seconds, default 15), recent search history (last 8 searches) and
  reset to defaults. Settings are stored as plain JSON.
- **Server status pill** in the sidebar: probes on startup, every 60 seconds
  and whenever the server changes, showing "Online · WKD ready", "Offline ·
  <reason>" or "Checking…".
- **No bitmap assets**: icons and the brand mark are drawn with QML `Canvas`.

## Repository layout

```
Cargo.toml             Cargo workspace (core + app)
core/                  Rust protocol library, no dependencies
  src/                 query, index, wkd, pgp, base64, sha, json, lib (safe Rust API)
  tests/fixtures/      public test keys
app/                   Rust + Qt 6 / QML desktop client
  src/client.rs        blocking HTTP client for HKP / VKS / WKD
  src/settings.rs      JSON settings and recent-search history
  src/backend.rs       QObject backend exposed to QML; worker threads + queued updates
  src/qml_resources.rs bundled QML resources
  src/main.rs          command line entry point
  qml/                 Main.qml, Theme.qml, components/, pages/
  tests/client_smoke.rs  protocol tests against an in-process HTTP server
scripts/
  mock_keyserver.py    local stand-in for the worker (standard library only)
  check-commits.py     Conventional Commits + DCO checker
.github/workflows/     CI: commit check, tests, release build and offscreen smoke
```

## How it talks to the keyserver

| Purpose | Request |
|---|---|
| Search | `GET /pks/lookup?op=index&options=mr&search=<query>` (machine-readable HKP index) |
| Download | `GET /vks/v1/by-fingerprint/<fpr>` (`application/pgp-keys`), falling back to `GET /pks/lookup?op=get&options=mr&search=0x<fpr>` |
| Upload | `POST /vks/v1/upload` with `keytext`, `cf-turnstile-response` and optional `Authorization: Bearer` |
| Resend confirmation | `POST /vks/v1/request-verify` with JSON `{fpr, email}` |
| Health / WKD | `GET /.well-known/openpgpkey/policy` (`protocol-version: 1`) |

The default keyserver is `https://keyzen.zitzhen.cn`. Network requests run on
worker threads with a configurable timeout, so the window stays responsive and
a slow server produces a readable error instead of a silently hung page.

## Building

Requirements:

- A stable Rust toolchain with `cargo` on `PATH`
- Qt 6.2 or newer with `Core`, `Gui`, `Qml`, `Quick` and `QuickControls2`
- The QML modules `QtQuick`, `QtQuick.Window`, `QtQuick.Controls`,
  `QtQuick.Layouts` and `QtQuick.Dialogs`
- A C++17 compiler and `pkg-config` (Qt's build tooling and the generated
  `qmetaobject` bridge are compiled by the system toolchain; no C++ application
  code is part of this repository)

Linux (Debian / Ubuntu):

```bash
sudo apt-get install -y build-essential pkg-config libgl1-mesa-dev libxkbcommon-dev \
    qt6-base-dev qt6-base-dev-tools qt6-declarative-dev qt6-declarative-dev-tools \
    qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
    qml6-module-qtquick-window qml6-module-qtquick-dialogs \
    qml6-module-qtqml-workerscript qml6-module-qtqml-models
git clone https://github.com/zitzhen/keyzen-desktop.git
cd keyzen-desktop
cargo build --release -p keyzen-desktop
./target/release/keyzen-desktop
```

`qmetaobject` locates Qt through `qmake` (or `QMAKE`), so make sure Qt 6's
`qmake6` is on `PATH` — for example `export PATH="/usr/lib/qt6/bin:$PATH"`.

macOS and Windows use the same Cargo project. Install Qt 6 with the Qt online
installer (or `aqtinstall`) and point `QMAKE` at that Qt installation before
running `cargo build --release -p keyzen-desktop`.

## Command line

```
keyzen-desktop [OPTIONS]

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
--help                      Show help and exit
--version                   Show the version and exit
```

`--server` and `--theme` are temporary overrides and are never persisted.
`--isolated-settings` keeps automated runs away from the user's settings file.

## Settings location

- Linux: `$XDG_CONFIG_HOME/keyzen-desktop/settings.json` (or
  `~/.config/keyzen-desktop/settings.json`)
- macOS: `~/Library/Application Support/Keyzen Desktop/settings.json`
- Windows: `%APPDATA%\Keyzen Desktop\settings.json`

## Testing

```bash
cargo test --workspace
```

This runs the core unit tests, the app unit tests (settings, URL handling,
armor decoding) and `app/tests/client_smoke.rs`, which drives the real HTTP
client against a small in-process server for probe, search, download, upload,
verification and error paths.

To try the interface without a real deployment, start the bundled mock server
and run the app against it:

```bash
python3 scripts/mock_keyserver.py --port 8765 &
QT_QPA_PLATFORM=offscreen cargo run -p keyzen-desktop -- \
    --isolated-settings --server http://127.0.0.1:8765 --query keyzen \
    --screenshot /tmp/keyzen-search.png --screenshot-delay 1500
```

On a headless Linux machine set `QT_QPA_PLATFORM=offscreen`; the app switches
Qt Quick to its software renderer automatically. The mock server serves the
fixtures in `core/tests/fixtures` and implements the worker's status codes and
error bodies; it is for development only.

## License

MIT. Keyzen is © 2026 ZIT小圳创科工作室.
