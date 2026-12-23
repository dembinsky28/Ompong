#!/usr/bin/env python3
"""Pemeriksa fondasi Apple di Linux (tanpa Swift/Xcode).

Yang dibuktikan: plist/JSON/YAML valid dan nilainya konsisten antarberkas
(bundle id, versi, deployment target), referensi manifest/project.yml ada
di disk, aturan Shield bundel == hasil konversi, kurung Swift seimbang,
impor Swift sesuai platform, tidak ada tipe ganda per target, ikon valid,
struktur zip placeholder benar dan isinya sama persis dengan sumber,
label jujur (placeholder/belum dikompilasi/wajib Mac) ada di README,
sintaks JS ekstensi (bila node ada), sintaks Swift via `swiftc -parse`
HANYA bila toolchain Swift benar-benar tersedia.

Yang TIDAK dibuktikan: kompilasi/typecheck Swift, runtime, simulator,
perangkat, codesign, notarization, App Store. Lulus checker ini bukan
bukti aplikasi jalan; itu wajib Mac + Xcode.
"""
import json
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).parent / "ShieldRules"))
from shield_to_content_rules import convert  # noqa: E402

failures = []
skips = []


def check(name, ok, detail=""):
    print(("OK   " if ok else "GAGAL ") + name + (f" — {detail}" if detail else ""))
    if not ok:
        failures.append(name)


def skip(name, detail=""):
    print("SKIP " + name + (f" — {detail}" if detail else ""))
    skips.append(name)


def strip_swift(text):
    text = re.sub(r'"""(?:.|\n)*?"""', '""', text)
    text = re.sub(r'"(?:\\.|[^"\\])*"', '""', text)
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"/\*(?:.|\n)*?\*/", "", text)
    return text


def load_plist(rel):
    return plistlib.loads((ROOT / rel).read_bytes())


# ---------- Plist: valid + nilai kunci persis ----------
try:
    mac_info = load_plist("platform/macos/OmpongApp/Resources/Info.plist")
    check("plist macOS Info", mac_info.get("CFBundleIdentifier") == "id.sangdapa.ompong"
          and mac_info.get("CFBundleExecutable") == "Ompong"
          and mac_info.get("CFBundleIconFile") == "AppIcon"
          and mac_info.get("CFBundleShortVersionString") == "0.1.0"
          and mac_info.get("LSMinimumSystemVersion") == "13.0"
          and mac_info.get("NSPrincipalClass") == "NSApplication")
    schemes = mac_info["CFBundleURLTypes"][0]["CFBundleURLSchemes"]
    check("plist macOS skema http/https", schemes == ["http", "https"], ",".join(schemes))
except Exception as exc:  # noqa: BLE001
    check("plist macOS Info", False, str(exc))
try:
    mac_ent = load_plist("platform/macos/OmpongApp/Ompong.entitlements")
    check("entitlements macOS sandbox+network",
          mac_ent.get("com.apple.security.app-sandbox") is True
          and mac_ent.get("com.apple.security.network.client") is True)
    ios_info = load_plist("platform/ios/OmpongApp/Info.plist")
    check("plist iOS Info", ios_info.get("CFBundleDisplayName") == "Ompong"
          and ios_info.get("CFBundleShortVersionString") == "0.1.0"
          and ios_info["CFBundleURLTypes"][0]["CFBundleURLSchemes"] == ["http", "https"])
    ios_ent = load_plist("platform/ios/OmpongApp/Ompong.entitlements")
    check("entitlements iOS web-browser dinyatakan (belum diberikan Apple)",
          ios_ent.get("com.apple.developer.web-browser") is True)
    ext_info = load_plist("platform/ios/OmpongApp/SafariExtension/Info.plist")
    check("plist SafariExtension",
          ext_info["NSExtension"]["NSExtensionPointIdentifier"]
          == "com.apple.Safari.web-extension"
          and "SafariWebExtensionHandler"
          in ext_info["NSExtension"]["NSExtensionPrincipalClass"])
except Exception as exc:  # noqa: BLE001
    check("plist/entitlements Apple", False, str(exc))

# ---------- JSON + manifest Safari ----------
ext = ROOT / "platform/ios/OmpongApp/SafariExtension/Resources"
try:
    manifest = json.loads((ext / "manifest.json").read_text())
    refs = [manifest["browser_action"]["default_popup"]]
    refs += manifest["background"]["scripts"]
    for cs in manifest["content_scripts"]:
        refs += cs.get("js", []) + cs.get("css", [])
    check("manifest Safari: referensi berkas ada",
          all((ext / r).exists() for r in refs), ", ".join(refs))
    check("manifest Safari: subset jujur MV2 activeTab+storage",
          manifest.get("manifest_version") == 2
          and set(manifest.get("permissions", [])) <= {"activeTab", "storage"},
          ",".join(manifest.get("permissions", [])))
    messages = json.loads(
        (ext / "_locales" / manifest["default_locale"] / "messages.json").read_text())
    check("manifest Safari: locale valid", isinstance(messages, dict) and bool(messages))
    icon_json = json.loads((ROOT / "platform/ios/OmpongApp/Assets.xcassets"
                            / "AppIcon.appiconset/Contents.json").read_text())
    icon_file = icon_json["images"][0]["filename"]
    png = (ROOT / "platform/ios/OmpongApp/Assets.xcassets"
           / "AppIcon.appiconset" / icon_file).read_bytes()
    w, h = struct.unpack(">II", png[16:24]) if png[:8] == b"\x89PNG\r\n\x1a\n" else (0, 0)
    check("ikon iOS PNG 1024x1024", (w, h) == (1024, 1024), f"{icon_file} {w}x{h}")
except Exception as exc:  # noqa: BLE001
    check("JSON/manifest Safari", False, str(exc))

node = shutil.which("node")
if node:
    for js in sorted(ext.glob("*.js")):
        r = subprocess.run([node, "--check", str(js)], capture_output=True, text=True)
        check(f"sintaks JS {js.name}", r.returncode == 0, r.stderr.strip()[:120])
else:
    skip("sintaks JS ekstensi", "node tidak tersedia")

# ---------- Aturan Shield bundel == hasil konversi ----------
rules, skipped_rules = convert((ROOT / "assets/filters/ompong-default.txt").read_text())
for rel in ["platform/macos/OmpongApp/Resources/shield-content-rules.json",
            "platform/ios/OmpongApp/Resources/shield-content-rules.json"]:
    bundled = json.loads((ROOT / rel).read_text())
    check(f"aturan Shield {rel}", bundled == rules,
          f"{len(bundled)} aturan, {len(skipped_rules)} dilewati (scriptlet)")
for rel in ["platform/macos/OmpongApp/Resources/ompong-default.txt",
            "platform/ios/OmpongApp/Resources/ompong-default.txt"]:
    check(f"filter bundel sama sumber {rel}",
          (ROOT / rel).read_bytes()
          == (ROOT / "assets/filters/ompong-default.txt").read_bytes())

# ---------- Swift: struktur, impor, tipe ganda, penanda ----------
mac_swift = sorted(ROOT.glob("platform/macos/OmpongApp/Sources/**/*.swift"))
ios_swift = sorted(ROOT.glob("platform/ios/OmpongApp/Sources/**/*.swift"))
ext_swift = sorted(ROOT.glob("platform/ios/OmpongApp/SafariExtension/*.swift"))
check("berkas Swift ada",
      len(mac_swift) >= 5 and len(ios_swift) >= 5 and len(ext_swift) == 1,
      f"macOS {len(mac_swift)}, iOS {len(ios_swift)}, ekstensi {len(ext_swift)}")
for label, files, banned in [("macOS", mac_swift, {"UIKit"}),
                             ("iOS", ios_swift + ext_swift, {"AppKit"})]:
    types, dup = {}, []
    for path in files:
        text = path.read_text()
        imports = set(re.findall(r"^import\s+(\w+)", text, re.M))
        check(f"impor {label} {path.name} sesuai platform",
              not (imports & banned), ",".join(sorted(imports)))
        stripped = strip_swift(text)
        check(f"kurung seimbang {path.relative_to(ROOT)}",
              all(stripped.count(a) == stripped.count(b)
                  for a, b in [("{", "}"), ("(", ")"), ("[", "]")]))
        check(f"tanpa TODO/fatalError/try! {path.name}",
              not re.search(r"\bTODO\b|\bFIXME\b|fatalError|try!|as!", text))
        for name in re.findall(r"^(?:final\s+)?(?:class|struct|enum|actor)\s+(\w+)",
                               stripped, re.M):
            if name in types:
                dup.append(name)
            types[name] = path.name
    check(f"tipe Swift {label} tidak ganda", not dup, ",".join(dup))
all_swift = "\n".join(p.read_text() for p in mac_swift + ios_swift + ext_swift)
for marker in ["WKContentRuleListStore", "nonPersistent", "WKDownloadDelegate",
               "SafariWebExtensionHandler", "resolveAddress"]:
    check(f"penanda fitur {marker}", marker in all_swift)
check("entry macOS main.swift NSApplication",
      "NSApplication.shared" in
      (ROOT / "platform/macos/OmpongApp/Sources/Ompong/main.swift").read_text())
check("entry iOS @main", "@main" in
      (ROOT / "platform/ios/OmpongApp/Sources/Ompong/OmpongApp.swift").read_text())
check("resource Shield dirujuk Swift ada di kedua bundle",
      'forResource: "shield-content-rules"' in all_swift)

swiftc = shutil.which("swiftc") or shutil.which("swift")
if swiftc:
    for path in mac_swift + ios_swift + ext_swift:
        r = subprocess.run([swiftc, "-parse", str(path)],
                           capture_output=True, text=True)
        check(f"swiftc -parse {path.name}", r.returncode == 0,
              r.stderr.strip()[:160])
else:
    skip("swiftc -parse (sintaks Swift)",
         "toolchain Swift/Xcode tidak tersedia di mesin ini; wajib Mac")

# ---------- project.yml (XcodeGen) kedua platform ----------
try:
    import yaml
except ImportError:
    yaml = None
if yaml is None:
    skip("parse project.yml", "PyYAML tidak tersedia")
else:
    for rel, want_targets, want_deploy in [
            ("platform/macos/OmpongApp/project.yml", {"Ompong"}, ("macOS", "13.0")),
            ("platform/ios/OmpongApp/project.yml", {"Ompong", "SafariExtension"},
             ("iOS", "16.0"))]:
        base = (ROOT / rel).parent
        try:
            spec = yaml.safe_load((ROOT / rel).read_text())
            targets = spec.get("targets", {})
            check(f"project.yml {rel} target", set(targets) == want_targets,
                  ",".join(sorted(targets)))
            check(f"project.yml {rel} deploymentTarget",
                  str(spec["options"]["deploymentTarget"][want_deploy[0]])
                  == want_deploy[1])
            check(f"project.yml {rel} scheme Ompong",
                  "Ompong" in spec.get("schemes", {}))
            missing = []
            for tname, target in targets.items():
                for src in target.get("sources", []):
                    path = src["path"] if isinstance(src, dict) else src
                    if not (base / path).exists():
                        missing.append(f"{tname}:{path}")
                for key in ("info", "entitlements"):
                    if key in target and not (base / target[key]["path"]).exists():
                        missing.append(f"{tname}:{target[key]['path']}")
            check(f"project.yml {rel} semua path ada", not missing, ",".join(missing))
            check(f"project.yml {rel} bundle id",
                  targets["Ompong"]["settings"]["base"]["PRODUCT_BUNDLE_IDENTIFIER"]
                  == "id.sangdapa.ompong")
        except Exception as exc:  # noqa: BLE001
            check(f"project.yml {rel}", False, str(exc))
    ios_spec = yaml.safe_load((ROOT / "platform/ios/OmpongApp/project.yml").read_text())
    deps = ios_spec["targets"]["Ompong"].get("dependencies", [])
    check("project.yml iOS ekstensi ter-embed",
          any(d.get("target") == "SafariExtension" and d.get("embed") for d in deps))

pkg = (ROOT / "platform/macos/OmpongApp/Package.swift").read_text()
check("Package.swift macOS v13 + executableTarget",
      ".macOS(.v13)" in pkg and "executableTarget" in pkg
      and (ROOT / "platform/macos/OmpongApp/Sources/Ompong").is_dir())
build_sh = (ROOT / "platform/macos/OmpongApp/build-app.sh").read_text()
check("build-app.sh guard Darwin + codesign entitlements",
      '"$(uname)" != "Darwin"' in build_sh and "codesign" in build_sh
      and "Ompong.entitlements" in build_sh)

# ---------- Ikon macOS + zip placeholder ----------
icns = (ROOT / "platform/macos/OmpongApp/Resources/AppIcon.icns").read_bytes()
check("AppIcon.icns header", icns[:4] == b"icns" and len(icns) > 10000,
      f"{len(icns)} byte")
zip_path = ROOT / "dist/Ompong-0.1.0-macos-placeholder.zip"
stale_name = "Ompong-0.1.0-macos" + ".app.zip"  # nama basi audit M-1
check("nama zip placeholder jujur (M-1)", zip_path.exists()
      and not (ROOT / "dist" / stale_name).exists(), zip_path.name)
if zip_path.exists():
    with zipfile.ZipFile(zip_path) as zf:
        names = zf.namelist()
        needed = ["Ompong.app/Contents/Info.plist", "Ompong.app/Contents/PkgInfo",
                  "Ompong.app/Contents/MacOS/Ompong",
                  "Ompong.app/Contents/Resources/AppIcon.icns",
                  "Ompong.app/Contents/Resources/ompong-default.txt",
                  "Ompong.app/Contents/Resources/shield-content-rules.json",
                  "Ompong.app/Contents/Resources/README-uji.md"]
        check("zip placeholder: struktur", all(n in names for n in needed),
              f"{len(names)} entri")
        exe = zf.read("Ompong.app/Contents/MacOS/Ompong")
        check("zip placeholder: executable berlabel, bukan Mach-O",
              b"PLACEHOLDER" in exe and b"BUKAN" in exe
              and exe[:4] not in (b"\xfe\xed\xfa\xce", b"\xce\xfa\xed\xfe",
                                  b"\xfe\xed\xfa\xcf", b"\xcf\xfa\xed\xfe",
                                  b"\xca\xfe\xba\xbe"))
        plistlib.loads(zf.read("Ompong.app/Contents/Info.plist"))
        check("zip placeholder: Info.plist valid", True)
        for arc, src in [
                ("Ompong.app/Contents/Info.plist",
                 "platform/macos/OmpongApp/Resources/Info.plist"),
                ("Ompong.app/Contents/Resources/AppIcon.icns",
                 "platform/macos/OmpongApp/Resources/AppIcon.icns"),
                ("Ompong.app/Contents/Resources/ompong-default.txt",
                 "platform/macos/OmpongApp/Resources/ompong-default.txt"),
                ("Ompong.app/Contents/Resources/shield-content-rules.json",
                 "platform/macos/OmpongApp/Resources/shield-content-rules.json"),
                ("Ompong.app/Contents/Resources/README-uji.md",
                 "platform/macos/README-uji.md")]:
            check(f"zip placeholder: {arc.split('/')[-1]} sama sumber",
                  zf.read(arc) == (ROOT / src).read_bytes())

# ---------- Label jujur, tanpa nama zip basi ----------
for rel, needles in [
        ("platform/macos/README.md", ["placeholder", "BELUM terbukti", "Mac"]),
        ("platform/macos/README-uji.md",
         ["placeholder", "BELUM terbukti", "wajib Mac", "belum dikompilasi",
          "Ompong-0.1.0-macos-placeholder.zip"]),
        ("platform/ios/README.md", ["BELUM terbukti", "Mac/Xcode"]),
        ("platform/ios/README-uji.md",
         ["BELUM terbukti", "wajib Mac", "belum dikompilasi"])]:
    text = (ROOT / rel).read_text()
    check(f"label jujur {rel}", all(n in text for n in needles),
          "kurang: " + ",".join(n for n in needles if n not in text))
stale = []
for base in ["platform/macos", "platform/ios", "platform/apple-shared"]:
    for path in (ROOT / base).rglob("*"):
        if path.is_file() and path.suffix in (".md", ".py", ".yml", ".sh", ".swift"):
            if stale_name in path.read_text(errors="replace"):
                stale.append(str(path.relative_to(ROOT)))
check("tidak ada nama zip basi macos.app.zip", not stale, ",".join(stale))

print(f"\n{len(failures)} kegagalan, {len(skips)} dilewati (SKIP bukan lulus)."
      if failures else
      f"\nSemua pemeriksaan lulus ({len(skips)} SKIP dinyatakan di atas; "
      "SKIP bukan bukti kompilasi/runtime).")
raise SystemExit(1 if failures else 0)
