package id.sangdapa.ompong;

import java.io.UnsupportedEncodingException;
import java.net.URLEncoder;
import java.util.Locale;

/** Normalisasi masukan address bar: URL langsung atau pencarian. Murni JVM. */
public final class Urls {
    private Urls() {}

    public static String normalize(String input, String searchTemplate) {
        if (input == null) return null;
        String s = input.trim();
        if (s.isEmpty()) return null;
        String lower = s.toLowerCase(Locale.ROOT);
        if (lower.startsWith("http://") || lower.startsWith("https://")
                || lower.startsWith("about:") || lower.startsWith("data:")
                || lower.startsWith("file://")) {
            return s;
        }
        boolean looksLikeHost = !s.contains(" ") && !s.contains("\t")
                && (s.contains(".") || lower.startsWith("localhost"));
        if (looksLikeHost) {
            String hostPart = s.split("[/?#]")[0];
            // "example" tanpa titik sudah disaring; "a.b" dianggap host.
            if (hostPart.contains(".") || hostPart.startsWith("localhost")) {
                return "https://" + s;
            }
        }
        try {
            return searchTemplate.replace("%s", URLEncoder.encode(s, "UTF-8"));
        } catch (UnsupportedEncodingException e) {
            return searchTemplate.replace("%s", s);
        }
    }

    public static String displayHost(String url) {
        String h = Shield.hostOf(url);
        return h == null ? (url == null ? "" : url) : h;
    }
}
