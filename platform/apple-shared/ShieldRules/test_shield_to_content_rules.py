#!/usr/bin/env python3
"""Uji parser konverter Shield -> WKContentRuleList (jalan di Linux)."""
import json
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from shield_to_content_rules import convert, convert_line  # noqa: E402

REPO = Path(__file__).resolve().parents[3]


class ConvertTest(unittest.TestCase):
    def test_domain_anchor(self):
        rule, why = convert_line("||doubleclick.net^")
        self.assertIsNone(why)
        self.assertEqual(rule["action"], {"type": "block"})
        rx = re.compile(rule["trigger"]["url-filter"])
        self.assertTrue(rx.match("https://ads.doubleclick.net/x.js"))
        self.assertTrue(rx.match("https://doubleclick.net/"))
        self.assertFalse(rx.match("https://notdoubleclick.net/"))
        self.assertFalse(rx.match("https://doubleclick.net.evil.id/"))

    def test_path_and_third_party(self):
        rule, _ = convert_line("||youtube.com/pagead/")
        rx = re.compile(rule["trigger"]["url-filter"])
        self.assertTrue(rx.match("https://www.youtube.com/pagead/interaction/"))
        self.assertFalse(rx.match("https://www.youtube.com/watch?v=1"))
        rule, _ = convert_line("||googletagmanager.com^$third-party")
        self.assertEqual(rule["trigger"]["load-type"], ["third-party"])

    def test_not_document_and_exception(self):
        rule, _ = convert_line("||shorte.st^$~document")
        self.assertNotIn("document", rule["trigger"]["resource-type"])
        rule, _ = convert_line("@@||ads.contoh.id/baik/")
        self.assertEqual(rule["action"], {"type": "ignore-previous-rules"})

    def test_cosmetic(self):
        rule, _ = convert_line("youtube.com##ytd-ad-slot-renderer")
        self.assertEqual(rule["action"]["type"], "css-display-none")
        self.assertEqual(rule["trigger"]["if-domain"], ["*youtube.com"])
        rule, _ = convert_line("##.adsbygoogle")
        self.assertNotIn("if-domain", rule["trigger"])

    def test_skipped_reported_not_silent(self):
        for line in ("youtube.com##+js(yt-ad-skip-guard)",
                     "||x.id^$redirect=noop.js", "||*.wildcard.id^",
                     "/regex-aturan/"):
            rule, why = convert_line(line)
            self.assertIsNone(rule, line)
            self.assertTrue(why, line)

    def test_bundled_filter_list(self):
        text = (REPO / "assets/filters/ompong-default.txt").read_text("utf-8")
        rules, skipped = convert(text)
        self.assertGreater(len(rules), 200)
        # Hanya scriptlet yang boleh dilewati dari daftar bawaan.
        self.assertTrue(all("scriptlet" in w for _, _, w in skipped), skipped)
        for rule in rules:  # semua url-filter harus regex valid
            re.compile(rule["trigger"]["url-filter"])
        json.dumps(rules)  # harus serializable


if __name__ == "__main__":
    unittest.main(verbosity=2)
