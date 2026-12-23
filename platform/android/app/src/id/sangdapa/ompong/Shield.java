package id.sangdapa.ompong;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.Reader;
import java.net.URI;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Ompong Shield: parser + matcher subset daftar filter gaya Adblock Plus
 * (||domain^, ||domain/path, opsi $third-party dan $~document, kosmetik ##).
 * Logika murni tanpa dependensi Android agar bisa diuji unit di JVM.
 * Aturan yang tidak didukung (scriptlet +js, regex, exception @@, opsi lain)
 * dihitung sebagai diabaikan, bukan diam-diam dianggap bekerja.
 */
public final class Shield {
    static final class Rule {
        String domain;
        String path; // null = semua path
        boolean thirdPartyOnly;
        boolean notDocument;
    }

    private final Map<String, List<Rule>> byDomain = new HashMap<>();
    private final List<String> cosmeticGlobal = new ArrayList<>();
    private final Map<String, List<String>> cosmeticByDomain = new HashMap<>();
    public int networkRules;
    public int cosmeticRules;
    public int ignoredRules;

    public static Shield parse(Reader reader) throws IOException {
        Shield s = new Shield();
        BufferedReader br = new BufferedReader(reader);
        String line;
        while ((line = br.readLine()) != null) {
            s.parseLine(line.trim());
        }
        return s;
    }

    void parseLine(String line) {
        if (line.isEmpty() || line.startsWith("!") || line.startsWith("[")) return;
        // Kosmetik: [domain]##selector
        int hash = line.indexOf("##");
        if (hash >= 0 && !line.startsWith("||")) {
            String domains = line.substring(0, hash);
            String selector = line.substring(hash + 2).trim();
            if (selector.isEmpty() || selector.startsWith("+js(")) { ignoredRules++; return; }
            if (domains.isEmpty()) {
                cosmeticGlobal.add(selector);
            } else {
                for (String d : domains.split(",")) {
                    d = d.trim().toLowerCase(Locale.ROOT);
                    if (d.isEmpty() || d.startsWith("~")) continue;
                    List<String> list = cosmeticByDomain.get(d);
                    if (list == null) { list = new ArrayList<>(); cosmeticByDomain.put(d, list); }
                    list.add(selector);
                }
            }
            cosmeticRules++;
            return;
        }
        if (!line.startsWith("||")) { ignoredRules++; return; }
        String body = line.substring(2);
        Rule r = new Rule();
        int dollar = body.indexOf('$');
        if (dollar >= 0) {
            String opts = body.substring(dollar + 1);
            body = body.substring(0, dollar);
            for (String o : opts.split(",")) {
                o = o.trim();
                if (o.equals("third-party") || o.equals("3p")) r.thirdPartyOnly = true;
                else if (o.equals("~document")) r.notDocument = true;
                else if (!o.isEmpty()) { ignoredRules++; return; }
            }
        }
        int caret = body.indexOf('^');
        if (caret >= 0) body = body.substring(0, caret);
        int slash = body.indexOf('/');
        if (slash >= 0) {
            r.domain = body.substring(0, slash).toLowerCase(Locale.ROOT);
            r.path = body.substring(slash);
        } else {
            r.domain = body.toLowerCase(Locale.ROOT);
        }
        if (r.domain.isEmpty() || r.domain.contains("*") || r.domain.contains(" ")) {
            ignoredRules++; return;
        }
        List<Rule> list = byDomain.get(r.domain);
        if (list == null) { list = new ArrayList<>(); byDomain.put(r.domain, list); }
        list.add(r);
        networkRules++;
    }

    public static String hostOf(String url) {
        if (url == null) return null;
        try {
            String h = new URI(url).getHost();
            return h == null ? null : h.toLowerCase(Locale.ROOT);
        } catch (Exception e) {
            return null;
        }
    }

    static String pathOf(String url) {
        try {
            URI u = new URI(url);
            String p = u.getRawPath();
            if (p == null || p.isEmpty()) p = "/";
            if (u.getRawQuery() != null) p = p + "?" + u.getRawQuery();
            return p;
        } catch (Exception e) {
            return "/";
        }
    }

    /** Perkiraan same-site: host sama atau salah satu subdomain dari yang lain. */
    public static boolean isThirdParty(String pageHost, String host) {
        if (pageHost == null || host == null) return true;
        if (pageHost.equals(host)) return false;
        return !host.endsWith("." + pageHost) && !pageHost.endsWith("." + host);
    }

    /**
     * @param url URL permintaan
     * @param pageUrl URL halaman peminta (boleh null)
     * @param isMainFrame true bila navigasi dokumen utama
     */
    public boolean shouldBlock(String url, String pageUrl, boolean isMainFrame) {
        if (url == null) return false;
        String lower = url.toLowerCase(Locale.ROOT);
        if (!lower.startsWith("http://") && !lower.startsWith("https://")) return false;
        String host = hostOf(url);
        if (host == null) return false;
        String pageHost = hostOf(pageUrl);
        String path = null;
        // Periksa sufiks host: a.b.example.com -> b.example.com -> example.com
        String suffix = host;
        while (true) {
            List<Rule> rules = byDomain.get(suffix);
            if (rules != null) {
                for (Rule r : rules) {
                    if (r.notDocument && isMainFrame) continue;
                    if (r.thirdPartyOnly && !isThirdParty(pageHost, host)) continue;
                    if (r.path != null) {
                        if (path == null) path = pathOf(url);
                        if (!path.startsWith(r.path)) continue;
                    }
                    return true;
                }
            }
            int dot = suffix.indexOf('.');
            if (dot < 0) break;
            suffix = suffix.substring(dot + 1);
            if (!suffix.contains(".")) break;
        }
        return false;
    }

    /** Selector kosmetik yang berlaku untuk host halaman. */
    public List<String> cosmeticSelectorsFor(String pageHost) {
        List<String> out = new ArrayList<>(cosmeticGlobal);
        if (pageHost != null) {
            String suffix = pageHost;
            while (true) {
                List<String> list = cosmeticByDomain.get(suffix);
                if (list != null) out.addAll(list);
                int dot = suffix.indexOf('.');
                if (dot < 0) break;
                suffix = suffix.substring(dot + 1);
                if (!suffix.contains(".")) break;
            }
        }
        return out;
    }
}
