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
        if (lower.startsWith("http://")) {
            // Cleartext dimatikan (usesCleartextTraffic=false): naikkan ke
            // HTTPS, kecuali host lokal untuk pengembangan/pengujian.
            return upgradeHttp(s);
        }
        if (lower.startsWith("https://")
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
                // localhost tanpa skema: HTTP lokal diizinkan network config.
                return isLocalHost(hostPart) ? "http://" + s : "https://" + s;
            }
        }
        try {
            return searchTemplate.replace("%s", URLEncoder.encode(s, "UTF-8"));
        } catch (UnsupportedEncodingException e) {
            return searchTemplate.replace("%s", s);
        }
    }

    /** Host lokal yang boleh cleartext: localhost, 127.0.0.0/8, ::1. */
    public static boolean isLocalHost(String hostPort) {
        if (hostPort == null) return false;
        String h = hostPort.trim().toLowerCase(Locale.ROOT);
        int at = h.lastIndexOf('@');
        if (at >= 0) h = h.substring(at + 1);
        if (h.startsWith("[")) {
            int end = h.indexOf(']');
            h = end > 0 ? h.substring(1, end) : h;
            return h.equals("::1");
        }
        int colon = h.indexOf(':');
        if (colon >= 0) h = h.substring(0, colon);
        if (h.equals("localhost") || h.endsWith(".localhost")) return true;
        // 127.0.0.0/8 numerik saja; "127.evil.com" bukan host lokal.
        return h.matches("127\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}");
    }

    /** http:// non-lokal -> https://; selain itu apa adanya. */
    public static String upgradeHttp(String url) {
        if (url == null) return null;
        String lower = url.toLowerCase(Locale.ROOT);
        if (!lower.startsWith("http://")) return url;
        String rest = url.substring("http://".length());
        String hostPort = rest.split("[/?#]")[0];
        if (isLocalHost(hostPort)) return url;
        return "https://" + rest;
    }

    /**
     * Origin terserialisasi (skema://host[:port]) untuk URL http/https,
     * atau null untuk skema lain/tidak sah. Port bawaan skema dihilangkan
     * dan host diturunkan hurufnya agar cocok dengan kunci origin
     * WebStorage; kredensial di URL tidak pernah ikut.
     */
    public static String originOf(String url) {
        if (url == null) return null;
        try {
            java.net.URI u = new java.net.URI(url.trim());
            String scheme = u.getScheme();
            if (scheme == null) return null;
            scheme = scheme.toLowerCase(Locale.ROOT);
            if (!scheme.equals("http") && !scheme.equals("https")) return null;
            String host = u.getHost();
            if (host == null || host.isEmpty()) return null;
            host = host.toLowerCase(Locale.ROOT);
            // IPv6: getHost bisa mengembalikan "[::1]" atau "::1".
            if (host.startsWith("[") && host.endsWith("]")) {
                host = host.substring(1, host.length() - 1);
            }
            if (host.contains(":")) host = "[" + host + "]";
            int port = u.getPort();
            boolean defaultPort = port < 0
                    || (scheme.equals("https") && port == 443)
                    || (scheme.equals("http") && port == 80);
            return scheme + "://" + host + (defaultPort ? "" : ":" + port);
        } catch (Exception e) {
            return null;
        }
    }

    public static String displayHost(String url) {
        String h = Shield.hostOf(url);
        return h == null ? (url == null ? "" : url) : h;
    }
}
