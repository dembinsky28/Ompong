#!/usr/bin/env python3
"""Pemeriksa fondasi Apple di Linux (tanpa Swift/Xcode).

Yang dibuktikan: plist/JSON valid, referensi manifest ada, aturan Shield
hasil konversi cocok dengan yang dibundel, kurung Swift seimbang, struktur
.app di zip benar dan executable-nya placeholder berlabel.
Yang TIDAK dibuktikan: kompilasi Swift, runtime, simulator, App Store.
"""
import json
import plistlib
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).parent / "ShieldRules"))
from shield_to_content_rules import convert  # noqa: E402

failures = []


def check(name, ok, detail=""):
    print(("OK  " if ok else "GAGAL ") + name + (f" — {detail}" if detail else ""))
    if not ok:
        failures.append(name)


def strip_swift(text):
    text = re.sub(r'"""(?:.|\n)*?"""', '""', text)
    text = re.sub(r'"(?:\\.|[^"\\])*"', '""', text)
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"/\*(?:.|\n)*?\*/", "", text)
    return text


# Plist
for rel, keys in [
    ("platform/macos/OmpongApp/Resources/Info.plist",
     ["CFBundleIdentifier", "CFBundleExecutable", "CFBundleIconFile"]),
    ("platform/macos/OmpongApp/Ompong.entitlements",
     ["com.apple.security.app-sandbox"]),
    ("platform/ios/OmpongApp/Info.plist", ["CFBundleDisplayName"]),
    ("platform/ios/OmpongApp/Ompong.entitlements",
     ["com.apple.developer.web-browser"]),
    ("platform/ios/OmpongApp/SafariExtension/Info.plist", ["NSExtension"]),
]:
    try:
        data = plistlib.loads((ROOT / rel).read_bytes())
        check(f"plist {rel}", all(k in data for k in keys))
    except Exception as exc:  # noqa: BLE001
        check(f"plist {rel}", False, str(exc))

# JSON + manifest Safari
ext = ROOT / "platform/ios/OmpongApp/SafariExtension/Resources"
manifest = json.loads((ext / "manifest.json").read_text())
refs = [manifest["browser_action"]["default_popup"]]
refs += manifest["background"]["scripts"]
for cs in manifest["content_scripts"]:
    refs += cs.get("js", []) + cs.get("css", [])
check("manifest Safari: referensi berkas ada",
      all((ext / r).exists() for r in refs), ", ".join(refs))
check("manifest Safari: locale ada",
      (ext / "_locales" / manifest["default_locale"] / "messages.json").exists())
for rel in ["platform/ios/OmpongApp/Assets.xcassets/AppIcon.appiconset/Contents.json"]:
    json.loads((ROOT / rel).read_text())
    check(f"json {rel}", True)

# Aturan Shield bundel == hasil konversi daftar bawaan
rules, skipped = convert((ROOT / "assets/filters/ompong-default.txt").read_text())
for rel in ["platform/macos/OmpongApp/Resources/shield-content-rules.json",
            "platform/ios/OmpongApp/Resources/shield-content-rules.json"]:
    bundled = json.loads((ROOT / rel).read_text())
    check(f"aturan Shield {rel}", bundled == rules,
          f"{len(bundled)} aturan, {len(skipped)} dilewati (scriptlet)")

# Swift: keseimbangan kurung + penanda fitur wajib ada
swift_files = sorted(ROOT.glob("platform/macos/OmpongApp/Sources/**/*.swift")) \
    + sorted(ROOT.glob("platform/ios/OmpongApp/**/*.swift"))
for path in swift_files:
    text = strip_swift(path.read_text())
    ok = all(text.count(a) == text.count(b)
             for a, b in [("{", "}"), ("(", ")"), ("[", "]")])
    check(f"kurung seimbang {path.relative_to(ROOT)}", ok)
all_swift = "\n".join(p.read_text() for p in swift_files)
for marker in ["WKContentRuleListStore", "nonPersistent", "WKDownloadDelegate",
               "SafariWebExtensionHandler", "resolveAddress"]:
    check(f"penanda fitur {marker}", marker in all_swift)

# Ikon + zip .app
icns = (ROOT / "platform/macos/OmpongApp/Resources/AppIcon.icns").read_bytes()
check("AppIcon.icns header", icns[:4] == b"icns" and len(icns) > 10000,
      f"{len(icns)} byte")
zip_path = ROOT / "dist/Ompong-0.1.0-macos.app.zip"
if zip_path.exists():
    with zipfile.ZipFile(zip_path) as zf:
        names = zf.namelist()
        needed = ["Ompong.app/Contents/Info.plist",
                  "Ompong.app/Contents/PkgInfo",
                  "Ompong.app/Contents/MacOS/Ompong",
                  "Ompong.app/Contents/Resources/AppIcon.icns",
                  "Ompong.app/Contents/Resources/shield-content-rules.json",
                  "Ompong.app/Contents/Resources/README-uji.md"]
        check("zip .app: struktur", all(n in names for n in needed),
              f"{len(names)} entri")
        exe = zf.read("Ompong.app/Contents/MacOS/Ompong").decode("utf-8", "replace")
        check("zip .app: executable placeholder berlabel",
              "PLACEHOLDER" in exe and "BUKAN" in exe)
        plistlib.loads(zf.read("Ompong.app/Contents/Info.plist"))
        check("zip .app: Info.plist valid", True)
else:
    check("zip .app ada", False, str(zip_path))

print(f"\n{len(failures)} kegagalan" if failures else "\nSemua pemeriksaan lulus.")
raise SystemExit(1 if failures else 0)
