#!/usr/bin/env python3
"""Konverter daftar filter Ompong Shield -> WKContentRuleList JSON.

Subset yang didukung (selaras docs/ompong-shield.md):
  ||domain^  ||domain/path  @@||domain/path (pengecualian)
  opsi: $third-party, $~third-party, $~document, tipe sumber daya
        (script,image,stylesheet,xhr,media,font,subframe,document),
        $domain=a.id|~sub.a.id
  kosmetik: ##selector, domain##selector, domain#@#selector (pengecualian)
Yang TIDAK diterjemahkan (dilaporkan di stderr, tidak diam-diam):
  scriptlet ##+js(...), opsi tak dikenal, regex/wildcard domain.
WKContentRuleList tidak punya penghitung blokir dan tidak bisa menjalankan
scriptlet; panel Shield Apple menampilkan status + jumlah aturan aktif,
bukan angka blokir per tab (itu butuh lapisan jaringan CEF/core).
"""
import json
import re
import sys

RESOURCE_TYPES = {
    "script": "script", "image": "image", "stylesheet": "style-sheet",
    "xhr": "fetch", "media": "media", "font": "font",
    "subframe": "document", "document": "document",
}
ALL_RESOURCE_TYPES = ["document", "image", "style-sheet", "script", "font",
                      "raw", "svg-document", "media", "popup", "fetch",
                      "websocket", "other"]
DOMAIN_RE = re.compile(r"^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$")


def esc(text):
    return re.escape(text)


def url_filter(domain, path):
    host = r"([^/]+\.)?" + esc(domain)
    if path:
        return r"^https?://" + host + esc(path) + r".*"
    return r"^https?://" + host + r"([/?#].*)?$"


def convert_line(line):
    """-> (rule dict | None, alasan_dilewati | None)"""
    line = line.strip()
    if not line or line.startswith("!") or line.startswith("["):
        return None, None
    # Kosmetik
    m = re.match(r"^([^#]*)#(#+|@#)(.+)$", line)
    if m and not line.startswith("||"):
        domains, marker, selector = m.group(1), m.group(2), m.group(3)
        if selector.startswith("+js("):
            return None, "scriptlet tidak didukung WKContentRuleList"
        if len(selector) > 512:
            return None, "selector >512 byte"
        trigger = {"url-filter": ".*"}
        if domains:
            ds = [d.strip().lstrip("*.") for d in domains.split(",") if d.strip()]
            if not all(DOMAIN_RE.match(d) for d in ds):
                return None, "domain kosmetik tidak valid"
            trigger["if-domain"] = ["*" + d for d in ds]
        if marker == "@#":
            return {"trigger": trigger,
                    "action": {"type": "ignore-previous-rules"}}, None
        return {"trigger": trigger,
                "action": {"type": "css-display-none", "selector": selector}}, None
    # Jaringan
    exception = line.startswith("@@")
    body = line[2:] if exception else line
    if not body.startswith("||"):
        return None, "bentuk aturan di luar subset"
    body = body[2:]
    options = []
    if "$" in body:
        body, opt = body.split("$", 1)
        options = [o.strip() for o in opt.split(",") if o.strip()]
    body = body.rstrip("^")
    if "/" in body:
        domain, path = body.split("/", 1)
        path = "/" + path.rstrip("^")
    else:
        domain, path = body, ""
    domain = domain.lower()
    if not DOMAIN_RE.match(domain):
        return None, "domain tidak valid/wildcard"
    trigger = {"url-filter": url_filter(domain, path)}
    resource_types, exclude_document = [], False
    for opt in options:
        if opt == "third-party":
            trigger["load-type"] = ["third-party"]
        elif opt == "~third-party":
            trigger["load-type"] = ["first-party"]
        elif opt == "~document":
            exclude_document = True
        elif opt in RESOURCE_TYPES:
            resource_types.append(RESOURCE_TYPES[opt])
        elif opt.startswith("domain="):
            inc, exc = [], []
            for d in opt[len("domain="):].split("|"):
                (exc if d.startswith("~") else inc).append("*" + d.lstrip("~"))
            if inc:
                trigger["if-domain"] = inc
            if exc:
                trigger["unless-domain"] = exc
        elif opt == "important":
            continue  # urutan daftar dipertahankan; WK tidak punya prioritas
        else:
            return None, f"opsi tak dikenal: {opt}"
    if exclude_document and not resource_types:
        resource_types = [t for t in ALL_RESOURCE_TYPES if t != "document"]
    if resource_types:
        trigger["resource-type"] = sorted(set(resource_types))
    action = {"type": "ignore-previous-rules"} if exception else {"type": "block"}
    return {"trigger": trigger, "action": action}, None


def convert(text):
    rules, skipped = [], []
    for i, raw in enumerate(text.splitlines(), 1):
        rule, why = convert_line(raw)
        if rule:
            rules.append(rule)
        elif why:
            skipped.append((i, raw.strip(), why))
    return rules, skipped


def main(argv):
    if len(argv) != 3:
        print("pakai: shield_to_content_rules.py <filter.txt> <keluar.json>",
              file=sys.stderr)
        return 2
    with open(argv[1], encoding="utf-8") as fh:
        rules, skipped = convert(fh.read())
    with open(argv[2], "w", encoding="utf-8") as fh:
        json.dump(rules, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    for lineno, raw, why in skipped:
        print(f"dilewati baris {lineno}: {raw} ({why})", file=sys.stderr)
    print(f"{len(rules)} aturan WKContentRuleList, {len(skipped)} dilewati")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
