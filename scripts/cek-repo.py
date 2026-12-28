#!/usr/bin/env python3
"""Fails when a tracked file holds a secret or text of a paid edition.

The paid editions live outside this repository. When the folder is absent (CI, a fresh
clone of the public repo) the paid-content check is reported as skipped, not passed.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAID = Path(os.environ.get("CABOOK_EDITIONS_DIR", ROOT.parent / "cabook-editions" / "editions"))
SECRET = re.compile(
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----(?:\s|\\n)*[A-Za-z0-9+/=]{40,}|\bsk-[A-Za-z0-9_-]{24,}|\bghp_[A-Za-z0-9]{36}\b|\bAKIA[0-9A-Z]{16}\b"
)
# Strings shorter than this are ordinary words that any product may use.
MIN_LEN = 40


def tracked():
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT, check=True, capture_output=True,
    ).stdout
    for name in out.decode().split("\0"):
        path = ROOT / name
        if name and path.is_file():
            try:
                yield name, path.read_text(encoding="utf-8")
            except UnicodeDecodeError:
                continue


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for item in value.values():
            yield from strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from strings(item)


def paid_strings():
    found = {}
    for path in PAID.rglob("*.json"):
        for text in strings(json.loads(path.read_text(encoding="utf-8"))):
            if len(text) >= MIN_LEN and not text.startswith(("http://", "https://", "../")):
                found[text] = path.relative_to(PAID).as_posix()
    return found


def main():
    files = list(tracked())
    # Test fixtures of the secret scrubber must look like secrets.
    allowed = re.compile(r"(^|/)(tests?|fixtures?)/|\.test\.|_tests?\.rs$|/(pii|crash)\.rs$|/scrubber\.rs$")
    problems = [
        f"secret-like text in {name}"
        for name, text in files
        if SECRET.search(text) and not allowed.search(name)
    ]
    if PAID.is_dir():
        paid = paid_strings()
        for name, text in files:
            # The golden vectors are copied by task 0.8 and hold formulas the editions share.
            if name.startswith("tests/vectors/"):
                continue
            for needle, source in paid.items():
                if needle in text:
                    problems.append(f"paid text of {source} in {name}: {needle[:40]}...")
        print(f"checked {len(files)} files against {len(paid)} paid strings")
    else:
        print(f"SKIPPED paid-content check: {PAID} not found")
    for p in problems:
        print(p)
    print("FAIL" if problems else "secret scan ok")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
