#!/usr/bin/env python3
"""Check commit messages against the Keyzen Desktop rules.

Rules (kept in sync with CONTRIBUTING.md):

  * Conventional Commits header: ``<type>(<scope>): <subject>``
  * subject is lowercase, imperative, has no trailing period, and the whole
    header is at most 72 characters
  * the body is separated from the header by a blank line and prose wraps at
    72 characters (URLs, long tokens and trailers are exempt)
  * every non-merge commit ends with a ``Signed-off-by`` trailer that matches
    the commit author (name and email)

Usage:
    python3 scripts/check-commits.py [rev-range]

The default range is ``HEAD~1..HEAD``. Merge commits are skipped.
"""

from __future__ import annotations

import re
import subprocess
import sys

TYPES = (
    "feat",
    "fix",
    "docs",
    "test",
    "ci",
    "chore",
    "refactor",
    "perf",
    "build",
    "i18n",
    "revert",
)
HEADER_RE = re.compile(
    r"^(?P<type>" + "|".join(TYPES) + r")"
    r"(?:\((?P<scope>[a-z0-9][a-z0-9/_-]*)\))?"
    r"!?: (?P<subject>.+)$"
)
SIGNOFF_RE = re.compile(r"^Signed-off-by: (?P<name>[^<>]+) <(?P<email>[^<>\s]+)>$")
TRAILER_RE = re.compile(
    r"^(?:Signed-off-by|Co-authored-by|Reviewed-by|Acked-by|Tested-by|"
    r"Reported-by|Helped-by|Refs|Closes|Fixes|Link|See-also):"
)
MAX_HEADER = 72
MAX_BODY_LINE = 72


def git(*args: str) -> str:
    proc = subprocess.run(
        ["git", *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if proc.returncode != 0:
        message = proc.stderr.strip() or proc.stdout.strip() or "git failed"
        raise RuntimeError(message)
    return proc.stdout


def check_commit(sha: str, author_name: str, author_email: str, message: str) -> list[str]:
    problems: list[str] = []
    lines = message.rstrip("\n").split("\n")
    if not lines or not lines[0].strip():
        return ["empty commit message"]

    header = lines[0]
    match = HEADER_RE.match(header)
    if not match:
        problems.append(
            "header is not a Conventional Commit "
            f"(expected '<type>(<scope>): <subject>', types: {', '.join(TYPES)}): {header!r}"
        )
    else:
        subject = match.group("subject").strip()
        if len(header) > MAX_HEADER:
            problems.append(f"header is {len(header)} characters (limit {MAX_HEADER}): {header!r}")
        if subject[0] != subject[0].lower():
            problems.append(f"subject must start lowercase: {subject!r}")
        if subject.endswith("."):
            problems.append(f"subject must not end with a period: {subject!r}")
        if "  " in subject:
            problems.append(f"subject contains repeated spaces: {subject!r}")

    body = lines[1:]
    if len(lines) > 1:
        if lines[1].strip() != "":
            problems.append("body must be separated from the header by a blank line")
        else:
            body = lines[2:]

    for number, line in enumerate(body, start=2 if len(lines) > 1 else 1):
        stripped = line.strip()
        if not stripped or TRAILER_RE.match(stripped):
            continue
        if len(line) > MAX_BODY_LINE and " " in stripped and not stripped.startswith("http"):
            problems.append(
                f"body line {number} is {len(line)} characters (limit {MAX_BODY_LINE}): {line!r}"
            )

    trailers = [line.strip() for line in body if TRAILER_RE.match(line.strip())]
    signoffs = [SIGNOFF_RE.match(line) for line in trailers]
    signoffs = [m for m in signoffs if m]
    if not signoffs:
        problems.append("missing 'Signed-off-by: Name <email>' trailer")
    else:
        last = signoffs[-1]
        if last.group("email").lower() != author_email.lower():
            problems.append(
                "Signed-off-by email "
                f"<{last.group('email')}> does not match the commit author <{author_email}>"
            )
        if last.group("name").strip().lower() != author_name.strip().lower():
            problems.append(
                "Signed-off-by name "
                f"{last.group('name').strip()!r} does not match the commit author {author_name!r}"
            )

    return problems


def main(argv: list[str]) -> int:
    if len(argv) > 2 or (len(argv) == 2 and argv[1] in ("-h", "--help")):
        print(__doc__.strip())
        return 0 if len(argv) == 2 else 2
    rev_range = argv[1] if len(argv) == 2 else "HEAD~1..HEAD"

    try:
        output = git(
            "log",
            "--no-merges",
            "--format=%H%x1f%an%x1f%ae%x1f%B%x1e",
            rev_range,
        )
    except RuntimeError as exc:
        print(f"error: cannot read commits in {rev_range!r}: {exc}", file=sys.stderr)
        return 2

    records = [record.strip("\n") for record in output.split("\x1e") if record.strip()]
    if not records:
        print(f"No non-merge commits in {rev_range}; nothing to check.")
        return 0

    failed = 0
    for record in records:
        parts = record.split("\x1f", 3)
        if len(parts) != 4:
            continue
        sha, author_name, author_email, message = parts
        problems = check_commit(sha, author_name, author_email, message)
        subject = message.split("\n", 1)[0]
        if problems:
            failed += 1
            print(f"FAIL {sha[:12]} {subject}")
            for problem in problems:
                print(f"  - {problem}")
        else:
            print(f"PASS {sha[:12]} {subject}")

    if failed:
        print(f"\n{failed} of {len(records)} commit(s) failed the message check.")
        return 1
    print(f"\nAll {len(records)} commit(s) pass the message check.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))