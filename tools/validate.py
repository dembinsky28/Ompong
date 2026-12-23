#!/usr/bin/env python3
"""Validate foundation assets: SVG XML, PNG sizes, local Markdown/HTML links."""
import re
import sys
import xml.etree.ElementTree as ET
from html.parser import HTMLParser
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
errors: list[str] = []

for svg in sorted((ROOT / "assets/brand").glob("*.svg")):
    try:
        ET.parse(svg)
    except ET.ParseError as e:
        errors.append(f"SVG rusak {svg.name}: {e}")

for size in (16, 32, 48, 128, 256, 512):
    for kind in ("icon", "logo"):
        p = ROOT / f"assets/brand/ompong-{kind}-{size}.png"
        if not p.exists():
            errors.append(f"PNG hilang {p.name}")
        elif Image.open(p).size != (size, size):
            errors.append(f"PNG ukuran salah {p.name}: {Image.open(p).size}")

class LinkParser(HTMLParser):
    def __init__(self):
        super().__init__()
        self.refs: list[str] = []
    def handle_starttag(self, tag, attrs):
        for k, v in attrs:
            if k in ("href", "src") and v:
                self.refs.append(v)

def check_ref(base: Path, ref: str, where: str) -> None:
    if ref.startswith(("http://", "https://", "mailto:", "#", "data:", "/")):
        # "/" = rute server loopback shell (mis. /logo.svg?t=token), bukan berkas
        return
    target = (base / ref.split("#")[0]).resolve()
    if not target.exists():
        errors.append(f"tautan lokal rusak di {where}: {ref}")

for md in sorted(ROOT.rglob("*.md")):
    if ".worker-" in md.name:
        continue
    for ref in re.findall(r"\]\(([^)]+)\)", md.read_text()):
        check_ref(md.parent, ref, str(md.relative_to(ROOT)))

for html in sorted(ROOT.rglob("*.html")):
    parser = LinkParser()
    parser.feed(html.read_text())
    for ref in parser.refs:
        check_ref(html.parent, ref, str(html.relative_to(ROOT)))

if errors:
    print("VALIDASI GAGAL:")
    print("\n".join("- " + e for e in errors))
    sys.exit(1)
print("validasi aset/tautan: OK")
