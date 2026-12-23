package id.sangdapa.ompong;

import java.io.FileReader;
import java.io.StringReader;

/** Unit test logika Shield + Urls di JVM biasa. Exit != 0 bila gagal. */
public class ShieldTest {
    static int passed = 0, failed = 0;

    static void check(String name, boolean cond) {
        if (cond) { passed++; System.out.println("PASS " + name); }
        else { failed++; System.out.println("FAIL " + name); }
    }

    public static void main(String[] args) throws Exception {
        String rules = "! komentar\n"
                + "[Ompong Shield 0.1]\n"
                + "||doubleclick.net^\n"
                + "||googletagmanager.com^$third-party\n"
                + "||shorte.st^$~document\n"
                + "||youtube.com/pagead/\n"
                + "||vk.com/js/api/openapi.js\n"
                + "##.adsbygoogle\n"
                + "youtube.com##ytd-ad-slot-renderer\n"
                + "youtube.com##+js(yt-ad-skip-guard)\n"
                + "@@||example.com^\n"
                + "||bad*rule.com^\n";
        Shield s = Shield.parse(new StringReader(rules));
        check("network rules=5", s.networkRules == 5);
        check("cosmetic rules=2", s.cosmeticRules == 2);
        check("ignored>=3 (scriptlet, exception, wildcard)", s.ignoredRules >= 3);

        check("blokir domain iklan", s.shouldBlock(
                "https://googleads.g.doubleclick.net/pagead/id", "https://news.example/", false));
        check("blokir subdomain dalam", s.shouldBlock(
                "https://a.b.doubleclick.net/x.js", "https://news.example/", false));
        check("tidak blokir domain mirip", !s.shouldBlock(
                "https://notdoubleclick.net/x.js", "https://news.example/", false));
        check("tidak blokir domain bersih", !s.shouldBlock(
                "https://example.com/app.js", "https://example.com/", false));
        check("third-party diblokir di situs lain", s.shouldBlock(
                "https://www.googletagmanager.com/gtm.js", "https://news.example/", false));
        check("third-party tidak diblokir first-party", !s.shouldBlock(
                "https://www.googletagmanager.com/gtm.js", "https://googletagmanager.com/", false));
        check("~document: subresource diblokir", s.shouldBlock(
                "https://shorte.st/banner.js", "https://news.example/", false));
        check("~document: navigasi utama lolos", !s.shouldBlock(
                "https://shorte.st/abc", "https://news.example/", true));
        check("path rule cocok", s.shouldBlock(
                "https://www.youtube.com/pagead/interaction/", "https://www.youtube.com/", false));
        check("path rule tidak menyentuh path lain", !s.shouldBlock(
                "https://www.youtube.com/watch?v=1", "https://www.youtube.com/", false));
        check("path file persis", s.shouldBlock(
                "https://vk.com/js/api/openapi.js", "https://news.example/", false));
        check("data: tidak diblokir", !s.shouldBlock("data:text/plain,hi", null, false));
        check("blob: tidak diblokir", !s.shouldBlock("blob:https://x/1", null, false));

        check("kosmetik global ada", s.cosmeticSelectorsFor("example.com").contains(".adsbygoogle"));
        check("kosmetik youtube hanya di youtube",
                s.cosmeticSelectorsFor("www.youtube.com").contains("ytd-ad-slot-renderer")
                        && !s.cosmeticSelectorsFor("example.com").contains("ytd-ad-slot-renderer"));

        // Daftar bawaan asli repo
        if (args.length > 0) {
            Shield real = Shield.parse(new FileReader(args[0]));
            System.out.println("Daftar asli: network=" + real.networkRules
                    + " cosmetic=" + real.cosmeticRules + " ignored=" + real.ignoredRules);
            check("daftar asli network>150", real.networkRules > 150);
            check("daftar asli blokir doubleclick", real.shouldBlock(
                    "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
                    "https://www.detik.com/", false));
            check("daftar asli blokir GA", real.shouldBlock(
                    "https://www.google-analytics.com/analytics.js",
                    "https://www.detik.com/", false));
            check("daftar asli tidak blokir detik sendiri", !real.shouldBlock(
                    "https://www.detik.com/", "https://www.detik.com/", true));
            check("daftar asli tidak blokir youtube watch", !real.shouldBlock(
                    "https://www.youtube.com/watch?v=abc", "https://www.youtube.com/", true));
            check("daftar asli blokir youtube pagead", real.shouldBlock(
                    "https://www.youtube.com/pagead/adview", "https://www.youtube.com/", false));
        }

        String ddg = "https://duckduckgo.com/?q=%s";
        check("url polos -> https", "https://detik.com".equals(Urls.normalize("detik.com", ddg)));
        check("url dengan path", "https://example.com/a?b=1".equals(
                Urls.normalize("example.com/a?b=1", ddg)));
        check("skema dipertahankan", "http://example.com".equals(
                Urls.normalize("http://example.com", ddg)));
        check("kata -> pencarian", Urls.normalize("harga beras hari ini", ddg)
                .startsWith("https://duckduckgo.com/?q=harga"));
        check("satu kata -> pencarian", Urls.normalize("wikipedia", ddg).contains("q=wikipedia"));
        check("localhost -> https", Urls.normalize("localhost:8080", ddg)
                .equals("https://localhost:8080"));
        check("kosong -> null", Urls.normalize("  ", ddg) == null);

        System.out.println("HASIL: " + passed + " lulus, " + failed + " gagal");
        if (failed > 0) System.exit(1);
    }
}
