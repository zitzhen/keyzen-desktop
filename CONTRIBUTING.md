# Contributing

Thanks for taking a look at Keyzen Desktop. The project is small and the
rules are short.

## Ground rules

**Rust and Qt 6 / QML only.** The desktop client is implemented in Rust. The
`qmetaobject` crate exposes the Rust `Backend` object to QML, and all views
live in `app/qml/`. Do not add C++ or C++/Qt source files, CMake projects or
other UI toolkits. If a Qt feature is missing from `qmetaobject`, explain the
gap and discuss it in an issue first.

**Match the server and the website.** The desktop client is a second front
end for the same worker as [Keyzen](https://github.com/zitzhen/Keyzen). Query
classification, machine-readable HKP parsing, VKS request fields and the copy
for empty states and warnings should stay identical to the website. A change
to protocol behaviour needs a citation (worker source, HKP draft, or a real
transcript) and a test.

**Do not weaken the publication guarantee.** An unverified key must keep its
warning and its download button disabled. There is no client-side bypass for
address confirmation.

**Everything user-visible is English.** User interface strings, README,
comments and commit messages are written in English. The copyright line keeps
the official Chinese name of the studio (`ZIT小圳创科工作室`).

**No binary assets.** Icons and the brand mark are drawn with QML `Canvas`.
Do not commit screenshots, fonts, `.ico` files or other bitmaps to the
repository; screenshots belong in a pull request comment or a release page.

## Getting started

```bash
git clone https://github.com/zitzhen/keyzen-desktop.git
cd keyzen-desktop
cargo test --workspace
python3 scripts/mock_keyserver.py --port 8765 &
QT_QPA_PLATFORM=offscreen cargo run -p keyzen-desktop -- \
    --isolated-settings --server http://127.0.0.1:8765 --query keyzen \
    --screenshot /tmp/keyzen-search.png --screenshot-delay 1500
```

Requirements are listed in [README.md](README.md#building): a stable Rust
toolchain and Qt 6.2+ with the `Core`, `Gui`, `Qml`, `Quick`,
`QuickControls2` and `QuickDialogs` QML modules. Make sure Qt 6's `qmake6`
is on `PATH` (for example `export PATH="/usr/lib/qt6/bin:$PATH"`).

Ctrl+C the mock server when you are done. The mock listens on
`http://127.0.0.1:8765` by default.

## What CI enforces

`.github/workflows/ci.yml` runs on every push and pull request:

| Job | Command | What it catches |
|---|---|---|
| commits | `python3 scripts/check-commits.py <range>` | non-conventional subjects, over-long headers, missing or mismatched DCO sign-off |
| test | `cargo test --workspace` | core protocol regressions, settings bugs, HTTP client protocol breakage |
| build | `cargo build --release -p keyzen-desktop` and an offscreen `--screenshot` run against the mock server | compile errors, QML load failures, startup crashes |

Run the same checks locally before opening a pull request:

```bash
cargo test --workspace
python3 scripts/check-commits.py origin/main..HEAD
```

## Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <subject>

<body>

Signed-off-by: Your Name <you@example.com>
```

The subject is lowercase, imperative, and has no trailing period. The whole
header line stays under 72 characters; body prose wraps at 72 characters
(URLs, long tokens and the sign-off trailer are exempt).

**Types in use:** `feat`, `fix`, `docs`, `test`, `ci`, `chore`, `refactor`,
`perf`, `build`, `i18n`, `revert`.

**Scopes** name the part of the tree that changed: `core`, `app`, `ui`,
`network`, `build`, `docs`, `ci`, `test`, `scripts`. Omit the scope when the
change is repository-wide.

```
feat(app): add the rust qt desktop client
fix(network): fall back to hkp when vks has no key by fingerprint
test(app): add protocol smoke tests against a local http server
docs: add readme and contributing guide
```

One commit does one thing. If the subject needs the word "and", it is probably
two commits. A commit should also stand on its own: it must build and its
tests must pass in isolation, because `git bisect` depends on that.

The body explains *why* when the reason is not obvious from the diff. For
anything touching protocol behaviour, cite the evidence.

### Sign-off

Every commit carries a [Developer Certificate of Origin](https://developercertificate.org/)
trailer. Use `git commit -s` to add it. The trailer must match the commit
author (name and email). Commits without a valid `Signed-off-by` are rejected
by `scripts/check-commits.py` and by CI.

```bash
git commit -s -m "fix(network): fall back to hkp when vks has no key by fingerprint"
```

## Tests

New behaviour needs a test. Pick the layer that matches the change:

| Layer | File | Use when |
|---|---|---|
| Core unit | `core/src/*.rs` (`#[cfg(test)]`) | query classification, SHA/Base64 helpers, armor codec, MR index parsing, WKD hashing, OpenPGP key inspection |
| App unit | `app/src/client.rs`, `app/src/settings.rs`, `app/src/backend.rs` (`#[cfg(test)]`) | URL normalisation, armor decoding, error text, settings sanitising and history, backend helpers |
| Client smoke | `app/tests/client_smoke.rs` | probe, lookup, downloads and format conversion, upload tokens/conflicts/rate limits, request-verify, timeout and unreachable errors |
| Interface smoke | `--screenshot` against `scripts/mock_keyserver.py` | QML load failures, missing pages, startup crashes, visual regressions |

The mock server (`scripts/mock_keyserver.py`) serves the fixtures in
`core/tests/fixtures` and models the worker's status codes and error bodies.
When you add a query type or an endpoint, extend the mock and add a check to
the right test. Keep mocks protocol-correct (machine-readable HKP index,
`application/pgp-keys` VKS responses, JSON error bodies where the worker sends
JSON and plain text where it sends text).

### Interface checks

Run the app offscreen with `--isolated-settings` and `--server` pointing at
the mock. Screenshots are written with QML `grabToImage` from
`window.contentItem`, so no display server or window manager is needed on
Linux (`QT_QPA_PLATFORM=offscreen` selects Qt Quick's software backend
automatically). Each run exits after saving the image.

### Fixtures

`core/tests/fixtures` contains public test keys only. Never commit a private
key block or a real person's key.

## Code layout and style

- **Rust owns everything.** Protocol logic lives in `core`; the network client
  and settings live in `app/src/client.rs` and `app/src/settings.rs`; the QML
  bridge lives in `app/src/backend.rs`. Do not duplicate MR parsing or
  OpenPGP packet walking in QML.
- **Network calls stay off the Qt main thread.** `Backend` spawns a worker for
  each request and delivers results with `queued_callback` guarded by a
  `QPointer`; never block the GUI thread on HTTP.
- **QML is the view layer only.** Pages call `backend` methods and bind to its
  properties. Put colours, spacing and fonts in `Theme.qml` and shared
  controls in `app/qml/components/`.
- **Settings** live in `settings.json` (`server_url`, `timeout_seconds`,
  `theme`, `export_format`, `history`). `--server`, `--theme` and
  `--isolated-settings` must never touch the user's saved settings.
- **Format Rust with `cargo fmt` and keep the build warning-clean**
  (`cargo clippy --workspace` is welcome but not required).

## License

By contributing you agree that your changes are licensed under the MIT
License found in [LICENSE](LICENSE).
