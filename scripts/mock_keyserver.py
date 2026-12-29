#!/usr/bin/env python3
"""A tiny mock of the Keyzen worker for UI development and screenshots.

It serves the protocol endpoints the desktop client uses, backed by the
fixtures in core/tests/fixtures. It is not a substitute for integration tests
against a real deployment; it just makes every UI state reachable offline.

    python3 scripts/mock_keyserver.py --port 8765
    QT_QPA_PLATFORM=offscreen ./build/bin/keyzen-desktop \
        --isolated-settings --server http://127.0.0.1:8765 --query keyzen
"""

import argparse
import base64
import json
import re
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "core" / "tests" / "fixtures"

ED25519_FPR = "02B2E1117C4F3EA5A1888D17471E5C363F5A2934"
RSA_FPR = "7A6475BC95AF88AD357FABEEF05ECB6CC6721581"
REVOKED_FPR = "A1B2C3D4E5F60718293A4B5C6D7E8F9012345678"
UNVERIFIED_FPR = "00000000DEADBEEF00000000DEADBEEF00000000"


def dearmor(path: Path) -> bytes:
    lines = path.read_text(encoding="utf-8").splitlines()
    out, started, headers_done = [], False, False
    for line in lines:
        line = line.strip()
        if line.startswith("-----BEGIN"):
            started = True
            continue
        if line.startswith("-----END"):
            break
        if not started:
            continue
        if not headers_done:
            if not line:
                headers_done = True
            elif ":" not in line:
                headers_done = True
                out.append(line)
            continue
        if line.startswith("="):
            break
        out.append(line)
    return base64.b64decode("".join(out))


BINARIES = {
    ED25519_FPR: dearmor(FIXTURES / "ed25519.asc"),
    RSA_FPR: dearmor(FIXTURES / "rsa2uids.asc"),
}


def esc(text: str) -> str:
    return urllib.parse.quote(text, safe="")


# (fpr, algo, bits, created, expires, flags, [(uid, created, expires, flags)])
KEYS = [
    (ED25519_FPR, 22, 255, 1796838604, 0, "",
     [("Keyzen Test <test@keyzen.example>", 1796838604, 0, "")]),
    (RSA_FPR, 1, 2048, 1796838604, 1859910604, "",
     [("Keyzen RSA <rsa@keyzen.example>", 1796838604, 1859910604, ""),
      ("Keyzen RSA Secondary <rsa2@keyzen.example>", 1796839000, 1859910604, "")]),
    (REVOKED_FPR, 19, 256, 1760000000, 0, "r",
     [("Retired Signing Key <retired@keyzen.example>", 1760000000, 0, "r")]),
    (UNVERIFIED_FPR, 1, 4096, 1796838604, 0, "", []),
]


def mr_index(entries) -> str:
    lines = [f"info:1:{len(entries)}"]
    for fpr, algo, bits, created, expires, flags, uids in entries:
        lines.append(f"pub:{fpr}:{algo}:{bits}:{created}:{expires}:{flags}")
        for uid, ucreated, uexpires, uflags in uids:
            lines.append(f"uid:{esc(uid)}:{ucreated}:{uexpires}:{uflags}")
    return "\n".join(lines) + "\n"


def filter_keys(search: str):
    search = search.strip()
    if re.fullmatch(r"[0-9A-Fa-f]{40,64}", search):
        return [k for k in KEYS if k[0].upper() == search.upper()]
    if "@" in search:
        needle = search.lower()
        return [k for k in KEYS if any(needle in u[0].lower() for u in k[6])]
    if search.lower() in {"", "none", "nobody", "nothing", "nokey"}:
        return []
    return KEYS


class Handler(BaseHTTPRequestHandler):
    server_version = "KeyzenMock/1.0"

    def log_message(self, fmt, *args):
        print("%s - %s" % (self.address_string(), fmt % args), flush=True)

    def send_text(self, status: int, body: str, ctype: str = "text/plain; charset=utf-8", headers=None):
        data = body.encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def send_json(self, status: int, payload, headers=None):
        self.send_text(status, json.dumps(payload), "application/json; charset=utf-8", headers)

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        query = urllib.parse.parse_qs(parsed.query, keep_blank_values=True)

        if path == "/.well-known/openpgpkey/policy":
            return self.send_text(
                200,
                "protocol-version: 1\nsubmission-address: keyzen-admin@mock.keyzen.example\n",
            )

        if path == "/pks/lookup":
            op = query.get("op", [""])[0]
            search = query.get("search", [""])[0]
            if op == "index":
                return self.send_text(200, mr_index(filter_keys(search)))
            if op == "get":
                fpr = search.strip().lstrip("0x").lstrip("0X").upper()
                data = BINARIES.get(fpr)
                if not data:
                    return self.send_text(404, "No key found\n")
                return self.send_bytes(data)
            return self.send_text(400, "Bad request\n")

        if path.startswith("/vks/v1/by-fingerprint/"):
            fpr = urllib.parse.unquote(path.rsplit("/", 1)[-1]).strip().upper()
            data = BINARIES.get(fpr)
            if not data:
                return self.send_text(404, "No key found\n")
            return self.send_bytes(data)

        if path in ("/", "/submit/", "/verify/"):
            return self.send_text(200, "<!doctype html><title>Keyzen mock</title><p>Keyzen mock server</p>", "text/html; charset=utf-8")

        return self.send_text(404, "No key found\n")

    def send_bytes(self, data: bytes):
        self.send_response(200)
        self.send_header("Content-Type", "application/pgp-keys")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def do_POST(self):
        parsed = urllib.parse.urlparse(self.path)
        length = int(self.headers.get("Content-Length", "0") or 0)
        raw = self.rfile.read(length) if length > 0 else b""

        if parsed.path == "/vks/v1/request-verify":
            try:
                payload = json.loads(raw.decode("utf-8"))
            except Exception:
                return self.send_json(400, {"error": "fpr and email are required"})
            fpr = str(payload.get("fpr", "")).upper()
            email = str(payload.get("email", "")).lower()
            if not re.fullmatch(r"[0-9A-F]{40,64}", fpr) or "@" not in email:
                return self.send_json(400, {"error": "fpr and email are required"})
            if email.startswith("missing@"):
                return self.send_json(404, {"error": "that address is not a user ID on this key"})
            if email.startswith("throttle@"):
                return self.send_json(429, {"error": "too many requests", "retry_after": 60}, {"Retry-After": "60"})
            return self.send_json(202, {"status": "queued"})

        if parsed.path in ("/vks/v1/upload", "/pks/add"):
            ctype = (self.headers.get("Content-Type") or "").lower()
            keytext = ""
            token = ""
            if "application/x-www-form-urlencoded" in ctype:
                form = urllib.parse.parse_qs(raw.decode("utf-8"), keep_blank_values=True)
                keytext = form.get("keytext", [""])[0]
                token = form.get("cf-turnstile-response", [""])[0]
            elif "application/json" in ctype:
                try:
                    payload = json.loads(raw.decode("utf-8"))
                except Exception:
                    payload = {}
                keytext = str(payload.get("keytext", ""))
                token = str(payload.get("cf-turnstile-response", ""))
            else:
                keytext = raw.decode("utf-8", "replace")
            if "-----BEGIN PGP" not in keytext:
                return self.send_text(400, "Missing keytext\n")
            operator = (self.headers.get("Authorization") or "").startswith("Bearer ")
            if not operator:
                if token == "bad-token":
                    return self.send_text(400, "Verification challenge failed (invalid-token). Reload the page and try again.\n")
                if not token:
                    return self.send_text(400, "Verification challenge failed (missing-input-response). Reload the page and try again.\n")
            if "-----END PGP PUBLIC KEY BLOCK-----" not in keytext:
                return self.send_text(400, "Truncated key block\n")
            return self.send_json(200, {"ok": True, "counts": {"inserted": 1}, "keys": [{"fpr": ED25519_FPR, "status": "inserted"}]})

        return self.send_text(404, "No key found\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--host", default="127.0.0.1")
    args = parser.parse_args()
    httpd = ThreadingHTTPServer((args.host, args.port), Handler)
    print(f"Keyzen mock listening on http://{args.host}:{args.port}", flush=True)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
