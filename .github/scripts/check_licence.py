"""The project's licence is the published PolyForm Noncommercial License 1.0.0 word for word (BL-2986).

LICENSE is the Required Notice line, a blank line, then the licence exactly as published at
https://raw.githubusercontent.com/polyformproject/polyform-licenses/1.0.0/PolyForm-Noncommercial-1.0.0.md
(tag 1.0.0 = commit a2316cfa35d3947fdc5af4bcc1f321662bfd79d8, 4563 bytes). Setup's manifest names it, and
LICENSING.md exists and points to it.
"""
import hashlib
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
NOTICE = "Required Notice: Copyright (c) 2026 navyas321 (https://github.com/navyas321/firered-reforged-3d)"
PUBLISHED_SHA256 = "c0ea4a896d2c8c394b29f9427589996db826cd501c512279ff0ed3ef48fabbe5"

problems = []
text = (ROOT / "LICENSE").read_bytes().replace(b"\r\n", b"\n")
head, _, body = text.partition(b"\n\n")
if head.decode("utf-8") != NOTICE:
    problems.append("LICENSE does not start with the Required Notice line")
if hashlib.sha256(body).hexdigest() != PUBLISHED_SHA256:
    problems.append("LICENSE differs from the published PolyForm Noncommercial License 1.0.0")
if 'license = "PolyForm-Noncommercial-1.0.0"' not in (ROOT / "installer" / "Cargo.toml").read_text(encoding="utf-8"):
    problems.append("installer/Cargo.toml does not name the licence")
licensing = ROOT / "LICENSING.md"
if not licensing.is_file() or "(LICENSE)" not in licensing.read_text(encoding="utf-8"):
    problems.append("LICENSING.md is missing or does not point to LICENSE")
for p in problems:
    print("licence:", p)
print("licence ok" if not problems else f"licence: {len(problems)} problem(s)")
sys.exit(1 if problems else 0)
