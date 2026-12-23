package id.sangdapa.ompong;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Build;
import android.os.Bundle;
import android.os.Debug;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.text.InputType;
import android.util.Base64;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.DownloadListener;
import android.webkit.GeolocationPermissions;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.PermissionRequest;
import android.webkit.SslErrorHandler;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayInputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Ompong Browser Android 0.1.0 — shell WebView sistem, UI gelap mengikuti
 * design/mockups/v2-mobile.png. WebView tidak mendukung ekstensi Chrome;
 * subset jujurnya adalah userscript (lihat menu Ekstensi).
 */
public class MainActivity extends Activity {
    // Palet mockup v2-mobile
    static final int BG = Color.parseColor("#0B0B1E");
    static final int PILL = Color.parseColor("#14142E");
    static final int TEAL = Color.parseColor("#2DE1C2");
    static final int LIME = Color.parseColor("#B6F09C");
    static final int MUTED = Color.parseColor("#B9B9D6");
    static final String DESKTOP_UA =
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) "
                    + "Chrome/126.0 Safari/537.36 Ompong/0.1.0";
    static final int REQ_FILE = 42;

    static final class Tab {
        WebView wv;
        String title = "Tab baru";
        volatile String url = null; // null = beranda
        boolean priv;
        boolean desktop;
        int blocked;
        final List<String> recentBlocked = Collections.synchronizedList(new ArrayList<String>());
    }

    final List<Tab> tabs = new ArrayList<>();
    // Host yang disentuh tab privat (frame utama + subresource). WebView
    // hanya punya SATU CookieManager global per aplikasi (tanpa profil
    // terpisah di API platform; multi-profile butuh AndroidX WebKit), jadi
    // isolasi penuh tidak mungkin di jalur ini. Mitigasi: cookie pihak
    // ketiga mati di tab privat, dan saat tab privat TERAKHIR ditutup,
    // cookie sesi dibersihkan + cookie host privat di bawah dihapus.
    // Batas jujur: selama privat terbuka cookie berbagi dengan tab biasa;
    // penghapusan bisa ikut mengeluarkan akun situs sama di tab biasa;
    // cookie persistent dengan path/domain tak terbaca mungkin tersisa.
    final Set<String> privateHosts = ConcurrentHashMap.newKeySet();
    // Origin (skema://host[:port]) yang disentuh tab privat, untuk
    // pembersihan WebStorage (localStorage/IndexedDB/dll) saat tab
    // privat terakhir ditutup. WebStorage juga global per aplikasi:
    // selama privat terbuka DOM storage berbagi dengan tab biasa, dan
    // deleteOrigin ikut menghapus data origin yang sama milik tab
    // biasa (konsekuensi yang sama seperti cookie, lihat README).
    final Set<String> privateOrigins = ConcurrentHashMap.newKeySet();
    Tab active;
    Shield shield;
    SharedPreferences prefs;
    final Handler ui = new Handler(Looper.getMainLooper());

    FrameLayout content;
    LinearLayout homeView;
    LinearLayout shortcutRow;
    EditText addressBar;
    TextView ramPill;
    TextView clockText;
    TextView greetText;
    TextView shieldBtn;
    TextView tabBtn;
    TextView backBtn;
    TextView fwdBtn;
    ProgressBar progress;
    volatile long sessionBlocked;
    ValueCallback<Uri[]> fileCallback;
    View customView;
    WebChromeClient.CustomViewCallback customCallback;

    int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    GradientDrawable pill(int fill, int stroke) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(fill);
        g.setCornerRadius(dp(28));
        if (stroke != 0) g.setStroke(dp(1), stroke);
        return g;
    }

    TextView label(String text, int sizeSp, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(text);
        t.setTextSize(sizeSp);
        t.setTextColor(color);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        prefs = getSharedPreferences("ompong", MODE_PRIVATE);
        loadShield();
        buildUi();
        List<String> restore = null;
        if (saved != null) restore = saved.getStringArrayList("tabUrls");
        if (restore != null && !restore.isEmpty()) {
            for (String u : restore) {
                Tab t = newTab(false, false);
                if (u != null && !u.isEmpty()) navigate(t, u);
            }
            int idx = saved.getInt("activeTab", 0);
            switchTab(tabs.get(Math.min(idx, tabs.size() - 1)));
        } else {
            switchTab(newTab(false, false));
        }
        handleIntent(getIntent());
        startClockAndRam();
    }

    void loadShield() {
        try {
            shield = Shield.parse(new InputStreamReader(
                    getAssets().open("filters/ompong-default.txt"), StandardCharsets.UTF_8));
        } catch (Exception e) {
            shield = new Shield();
            toast("Daftar filter Shield gagal dimuat: " + e.getMessage());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIntent(intent);
    }

    void handleIntent(Intent intent) {
        if (intent == null) return;
        String action = intent.getAction();
        if (Intent.ACTION_VIEW.equals(action) && intent.getData() != null) {
            String u = intent.getDataString();
            if (active != null && active.url == null) navigate(active, u);
            else switchTab(newTab(false, true));
            if (active.url == null) navigate(active, u);
        } else if (Intent.ACTION_SEND.equals(action)) {
            String text = intent.getStringExtra(Intent.EXTRA_TEXT);
            if (text != null && active != null) navigate(active, Urls.normalize(text, searchTemplate()));
        }
    }

    String searchTemplate() {
        String engine = prefs.getString("searchEngine", "DuckDuckGo");
        if ("Google".equals(engine)) return "https://www.google.com/search?q=%s";
        if ("Bing".equals(engine)) return "https://www.bing.com/search?q=%s";
        return "https://duckduckgo.com/?q=%s";
    }

    // ---------- UI ----------
    void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);

        // Address pill: logo + alamat + RAM pill (mockup v2-mobile)
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setBackground(pill(PILL, TEAL));
        top.setPadding(dp(14), dp(4), dp(6), dp(4));
        LinearLayout.LayoutParams topLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(52));
        topLp.setMargins(dp(10), dp(10), dp(10), dp(6));
        TextView logo = label("O", 20, TEAL, true);
        top.addView(logo);
        addressBar = new EditText(this);
        addressBar.setHint("Cari atau ketik alamat");
        addressBar.setHintTextColor(MUTED);
        addressBar.setTextColor(Color.WHITE);
        addressBar.setTextSize(15);
        addressBar.setSingleLine(true);
        addressBar.setBackgroundColor(Color.TRANSPARENT);
        addressBar.setInputType(InputType.TYPE_TEXT_VARIATION_URI);
        addressBar.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        addressBar.setSelectAllOnFocus(true);
        addressBar.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_SEARCH || actionId == EditorInfo.IME_ACTION_GO
                    || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER)) {
                String target = Urls.normalize(addressBar.getText().toString(), searchTemplate());
                if (target != null && active != null) navigate(active, target);
                hideKeyboard();
                return true;
            }
            return false;
        });
        top.addView(addressBar, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        ramPill = label("— MB", 12, Color.WHITE, false);
        ramPill.setBackground(pill(Color.parseColor("#23234A"), 0));
        ramPill.setPadding(dp(10), dp(5), dp(10), dp(5));
        ramPill.setOnClickListener(v -> toast("RAM proses Ompong saat ini: " + ramPill.getText()
                + " (PSS). Tab privat/tertutup membebaskan WebView-nya."));
        top.addView(ramPill);
        root.addView(top, topLp);

        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setMax(100);
        progress.setVisibility(View.GONE);
        root.addView(progress, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(3)));

        content = new FrameLayout(this);
        root.addView(content, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        buildHome();
        content.addView(homeView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        // Bottom bar mockup: ‹ › Shield ★ [tab] ⋮
        LinearLayout bottom = new LinearLayout(this);
        bottom.setOrientation(LinearLayout.HORIZONTAL);
        bottom.setGravity(Gravity.CENTER_VERTICAL);
        bottom.setBackgroundColor(Color.parseColor("#080818"));
        bottom.setPadding(dp(6), dp(4), dp(6), dp(8));
        backBtn = barButton("‹", v -> { if (active != null && active.wv.canGoBack()) active.wv.goBack(); });
        fwdBtn = barButton("›", v -> { if (active != null && active.wv.canGoForward()) active.wv.goForward(); });
        shieldBtn = barButton("Shield", v -> showShieldPanel());
        TextView starBtn = barButton("★", v -> toggleBookmark());
        tabBtn = barButton("[1]", v -> showTabs());
        TextView menuBtn = barButton("⋮", v -> showMenu());
        bottom.addView(backBtn, weight());
        bottom.addView(fwdBtn, weight());
        bottom.addView(shieldBtn, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.6f));
        bottom.addView(starBtn, weight());
        bottom.addView(tabBtn, weight());
        bottom.addView(menuBtn, weight());
        root.addView(bottom, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        setContentView(root);
    }

    LinearLayout.LayoutParams weight() {
        return new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
    }

    TextView barButton(String text, View.OnClickListener click) {
        TextView t = label(text, 17, Color.WHITE, false);
        t.setGravity(Gravity.CENTER);
        t.setPadding(dp(4), dp(10), dp(4), dp(10));
        t.setOnClickListener(click);
        return t;
    }

    /** Latar beranda: gradasi malam -> senja + bintang + bukit, seperti mockup. */
    static final class HomeBackground extends View {
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        final float[][] stars = new float[140][3];
        HomeBackground(Context c) {
            super(c);
            Random r = new Random(23);
            for (int i = 0; i < stars.length; i++) {
                stars[i][0] = r.nextFloat();
                stars[i][1] = r.nextFloat() * 0.75f;
                stars[i][2] = 1f + r.nextFloat() * 2f;
            }
        }
        @Override protected void onDraw(Canvas canvas) {
            int w = getWidth(), h = getHeight();
            paint.setShader(new LinearGradient(0, 0, 0, h,
                    new int[]{Color.parseColor("#0B0B2E"), Color.parseColor("#3B1D5E"),
                            Color.parseColor("#8E2A5C"), Color.parseColor("#E85D3D"),
                            Color.parseColor("#2A1440")},
                    new float[]{0f, 0.38f, 0.62f, 0.8f, 1f}, Shader.TileMode.CLAMP));
            canvas.drawRect(0, 0, w, h, paint);
            paint.setShader(null);
            paint.setColor(Color.WHITE);
            for (float[] s : stars) canvas.drawCircle(s[0] * w, s[1] * h, s[2], paint);
            paint.setColor(Color.parseColor("#1B0F33"));
            android.graphics.Path hill = new android.graphics.Path();
            hill.moveTo(0, h * 0.86f);
            hill.lineTo(w * 0.35f, h * 0.8f);
            hill.lineTo(w * 0.7f, h * 0.85f);
            hill.lineTo(w, h * 0.82f);
            hill.lineTo(w, h);
            hill.lineTo(0, h);
            hill.close();
            canvas.drawPath(hill, paint);
        }
    }

    void buildHome() {
        FrameLayout frame = new FrameLayout(this);
        frame.addView(new HomeBackground(this), new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        ScrollView scroll = new ScrollView(this);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(22), dp(26), dp(22), dp(22));

        TextView mark = label("O", 44, Color.parseColor("#FFE9C9"), true);
        col.addView(mark);
        clockText = label("--:--", 64, Color.WHITE, true);
        col.addView(clockText);
        greetText = label("", 15, Color.WHITE, false);
        col.addView(greetText);

        // Search pill beranda
        LinearLayout search = new LinearLayout(this);
        search.setOrientation(LinearLayout.HORIZONTAL);
        search.setGravity(Gravity.CENTER_VERTICAL);
        search.setBackground(pill(Color.parseColor("#10102A"), TEAL));
        search.setPadding(dp(16), dp(2), dp(4), dp(2));
        LinearLayout.LayoutParams searchLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(56));
        searchLp.setMargins(0, dp(26), 0, dp(26));
        final EditText homeSearch = new EditText(this);
        homeSearch.setHint("Cari di web");
        homeSearch.setHintTextColor(MUTED);
        homeSearch.setTextColor(Color.WHITE);
        homeSearch.setTextSize(16);
        homeSearch.setSingleLine(true);
        homeSearch.setBackgroundColor(Color.TRANSPARENT);
        homeSearch.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        homeSearch.setOnEditorActionListener((v, actionId, event) -> {
            String target = Urls.normalize(homeSearch.getText().toString(), searchTemplate());
            if (target != null && active != null) navigate(active, target);
            homeSearch.setText("");
            hideKeyboard();
            return true;
        });
        search.addView(homeSearch, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        TextView go = label("⌕", 22, BG, true);
        go.setGravity(Gravity.CENTER);
        GradientDrawable goBg = new GradientDrawable(
                GradientDrawable.Orientation.LEFT_RIGHT, new int[]{TEAL, LIME});
        goBg.setCornerRadius(dp(24));
        go.setBackground(goBg);
        go.setOnClickListener(v -> {
            String target = Urls.normalize(homeSearch.getText().toString(), searchTemplate());
            if (target != null && active != null) navigate(active, target);
            homeSearch.setText("");
            hideKeyboard();
        });
        search.addView(go, new LinearLayout.LayoutParams(dp(48), dp(48)));
        col.addView(search, searchLp);

        shortcutRow = new LinearLayout(this);
        shortcutRow.setOrientation(LinearLayout.HORIZONTAL);
        col.addView(shortcutRow);
        refreshShortcuts();

        TextView note = label("Ompong Shield aktif sejak awal. Ketuk Shield di bawah "
                + "untuk melihat yang diblokir di situs ini.", 13, MUTED, false);
        LinearLayout.LayoutParams noteLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        noteLp.setMargins(0, dp(28), 0, 0);
        col.addView(note, noteLp);

        scroll.addView(col);
        frame.addView(scroll, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        homeView = new LinearLayout(this);
        homeView.addView(frame, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    List<String[]> shortcuts() {
        List<String[]> out = new ArrayList<>();
        String raw = prefs.getString("shortcuts", null);
        if (raw == null) {
            out.add(new String[]{"YouTube", "https://www.youtube.com"});
            out.add(new String[]{"Google", "https://www.google.com"});
            out.add(new String[]{"Wikipedia", "https://id.wikipedia.org"});
        } else {
            for (String line : raw.split("\n")) {
                String[] p = line.split("\t", 2);
                if (p.length == 2) out.add(p);
            }
        }
        return out;
    }

    void saveShortcuts(List<String[]> list) {
        StringBuilder sb = new StringBuilder();
        for (String[] s : list) sb.append(s[0]).append('\t').append(s[1]).append('\n');
        prefs.edit().putString("shortcuts", sb.toString()).apply();
    }

    void refreshShortcuts() {
        if (shortcutRow == null) return;
        shortcutRow.removeAllViews();
        final List<String[]> list = shortcuts();
        int[] colors = {Color.parseColor("#7C3AED"), Color.parseColor("#4F46E5"),
                Color.parseColor("#E4572E"), Color.parseColor("#0E7490")};
        for (int i = 0; i < list.size() && i < 7; i++) {
            final String[] s = list.get(i);
            LinearLayout cell = new LinearLayout(this);
            cell.setOrientation(LinearLayout.VERTICAL);
            cell.setGravity(Gravity.CENTER_HORIZONTAL);
            TextView icon = label(s[0].substring(0, 1).toUpperCase(Locale.ROOT), 20, Color.WHITE, true);
            icon.setGravity(Gravity.CENTER);
            GradientDrawable bg = new GradientDrawable();
            bg.setColor(colors[i % colors.length]);
            bg.setCornerRadius(dp(16));
            icon.setBackground(bg);
            cell.addView(icon, new LinearLayout.LayoutParams(dp(56), dp(56)));
            TextView name = label(s[0], 12, Color.WHITE, false);
            name.setGravity(Gravity.CENTER);
            cell.addView(name);
            cell.setOnClickListener(v -> { if (active != null) navigate(active, s[1]); });
            cell.setOnLongClickListener(v -> {
                new AlertDialog.Builder(this).setTitle(s[0])
                        .setItems(new CharSequence[]{"Hapus shortcut"}, (d, w) -> {
                            List<String[]> cur = shortcuts();
                            cur.removeIf(x -> x[0].equals(s[0]) && x[1].equals(s[1]));
                            saveShortcuts(cur);
                            refreshShortcuts();
                        }).show();
                return true;
            });
            shortcutRow.addView(cell, weight());
        }
        LinearLayout add = new LinearLayout(this);
        add.setOrientation(LinearLayout.VERTICAL);
        add.setGravity(Gravity.CENTER_HORIZONTAL);
        TextView plus = label("+", 22, Color.WHITE, false);
        plus.setGravity(Gravity.CENTER);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#23234A"));
        bg.setCornerRadius(dp(16));
        plus.setBackground(bg);
        add.addView(plus, new LinearLayout.LayoutParams(dp(56), dp(56)));
        TextView name = label("Tambah", 12, Color.WHITE, false);
        name.setGravity(Gravity.CENTER);
        add.addView(name);
        add.setOnClickListener(v -> promptTwo("Tambah shortcut", "Nama", "Alamat (mis. detik.com)",
                (a, b) -> {
                    String target = Urls.normalize(b, searchTemplate());
                    if (a.trim().isEmpty() || target == null) { toast("Nama dan alamat wajib diisi."); return; }
                    List<String[]> cur = shortcuts();
                    cur.add(new String[]{a.trim(), target});
                    saveShortcuts(cur);
                    refreshShortcuts();
                }));
        shortcutRow.addView(add, weight());
    }

    // ---------- Tab & WebView ----------
    Tab newTab(boolean priv, boolean switchTo) {
        final Tab tab = new Tab();
        tab.priv = priv;
        tab.title = priv ? "Tab privat" : "Tab baru";
        WebView wv = new WebView(this);
        tab.wv = wv;
        applySettings(tab);
        wv.setWebViewClient(new OmpongClient(tab));
        wv.setWebChromeClient(new OmpongChrome(tab));
        wv.setDownloadListener((url, userAgent, contentDisposition, mimeType, contentLength) ->
                startDownload(url, userAgent, contentDisposition, mimeType));
        wv.setVisibility(View.GONE);
        content.addView(wv, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        tabs.add(tab);
        updateChrome();
        if (switchTo) switchTab(tab);
        return tab;
    }

    void applySettings(Tab tab) {
        WebSettings s = tab.wv.getSettings();
        s.setJavaScriptEnabled(prefs.getBoolean("javascript", true));
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setLoadWithOverviewMode(true);
        s.setUseWideViewPort(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setSupportZoom(true);
        s.setMediaPlaybackRequiresUserGesture(true);
        // Halaman HTTPS tidak boleh memuat subresource HTTP (audit A-1).
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setSafeBrowsingEnabled(true);
        s.setSupportMultipleWindows(false);
        if (tab.desktop) s.setUserAgentString(DESKTOP_UA);
        else s.setUserAgentString(null);
        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        // Tab privat: cookie pihak ketiga selalu mati, apa pun preferensi.
        cm.setAcceptThirdPartyCookies(tab.wv,
                !tab.priv && !prefs.getBoolean("blockThirdPartyCookies", true));
        if (tab.priv) {
            tab.wv.clearHistory();
            tab.wv.clearCache(true);
        }
    }

    void switchTab(Tab tab) {
        active = tab;
        for (Tab t : tabs) t.wv.setVisibility(t == tab && t.url != null ? View.VISIBLE : View.GONE);
        homeView.setVisibility(tab.url == null ? View.VISIBLE : View.GONE);
        addressBar.setText(tab.url == null ? "" : tab.url);
        addressBar.setHint(tab.priv ? "Tab privat — cari atau ketik alamat" : "Cari atau ketik alamat");
        updateChrome();
    }

    void closeTab(Tab tab) {
        boolean lastPrivate = tab.priv
                && tabs.stream().noneMatch(t -> t != tab && t.priv);
        tabs.remove(tab);
        content.removeView(tab.wv);
        if (tab.priv) {
            tab.wv.clearCache(true);
            tab.wv.clearHistory();
            tab.wv.clearFormData();
        }
        tab.wv.destroy();
        if (lastPrivate) clearPrivateData();
        if (tabs.isEmpty()) switchTab(newTab(false, false));
        else if (active == tab) switchTab(tabs.get(tabs.size() - 1));
        else updateChrome();
    }

    void notePrivateHost(Tab tab, String url) {
        if (!tab.priv) return;
        if (privateHosts.size() < 500) {
            String host = Shield.hostOf(url);
            if (host != null && !host.isEmpty()) privateHosts.add(host);
        }
        if (privateOrigins.size() < 500) {
            String origin = Urls.originOf(url);
            if (origin != null) privateOrigins.add(origin);
        }
    }

    /**
     * Hapus DOM storage (localStorage, IndexedDB, WebSQL, cache API
     * per origin) untuk origin yang disentuh tab privat, lewat
     * WebStorage.deleteOrigin. Kunci origin dari getOrigins dicocokkan
     * ternormalisasi (Urls.originOf) lalu dihapus dengan kunci aslinya,
     * karena format persis kunci adalah milik WebView. Konsekuensi:
     * data origin yang sama di tab biasa ikut terhapus — tidak ada
     * pemisahan per tab di WebView. Origin yang tidak pernah tercatat
     * (mis. dibuat service worker tanpa permintaan terintersep, atau
     * melebihi batas 500) bisa tersisa; force-stop melewatkan ini.
     */
    void clearPrivateStorage() {
        if (privateOrigins.isEmpty()) return;
        final Set<String> targets = new HashSet<>(privateOrigins);
        privateOrigins.clear();
        WebStorage storage = WebStorage.getInstance();
        for (String origin : targets) storage.deleteOrigin(origin);
        storage.getOrigins(origins -> {
            if (origins == null) return;
            for (Object key : origins.keySet()) {
                String origin = String.valueOf(key);
                if (targets.contains(origin) || targets.contains(Urls.originOf(origin))) {
                    storage.deleteOrigin(origin);
                }
            }
        });
    }

    /**
     * Keluar dari sesi privat terakhir: hapus cookie sesi global dan
     * kedaluwarsakan cookie yang terbaca untuk host yang disentuh privat.
     * Nama cookie dibaca dari getCookie (nilai tidak dipakai/disimpan);
     * penghapusan memakai Path=/ untuk host dan domain induknya, jadi
     * cookie ber-path lain bisa tersisa — batas WebView, lihat privateHosts.
     */
    void clearPrivateData() {
        clearPrivateStorage();
        CookieManager cm = CookieManager.getInstance();
        for (String host : privateHosts) {
            Set<String> names = new HashSet<>();
            for (String scheme : new String[]{"https", "http"}) {
                String header = cm.getCookie(scheme + "://" + host + "/");
                if (header == null) continue;
                for (String pair : header.split(";")) {
                    int eq = pair.indexOf('=');
                    if (eq > 0) names.add(pair.substring(0, eq).trim());
                }
            }
            // Host sendiri + induk (a.b.example -> b.example, example)
            List<String> domains = new ArrayList<>();
            for (String d = host; d.contains("."); d = d.substring(d.indexOf('.') + 1)) {
                domains.add(d);
                if (d.indexOf('.') == d.lastIndexOf('.')) break;
            }
            if (domains.isEmpty()) domains.add(host);
            for (String name : names) {
                for (String d : domains) {
                    String expire = name + "=; Max-Age=0; Path=/; Domain=" + d;
                    cm.setCookie("https://" + host + "/", expire);
                    cm.setCookie("http://" + host + "/", expire);
                }
                cm.setCookie("https://" + host + "/", name + "=; Max-Age=0; Path=/");
            }
        }
        privateHosts.clear();
        cm.removeSessionCookies(ok -> cm.flush());
        cm.flush();
    }

    void navigate(Tab tab, String url) {
        if (url == null) return;
        url = Urls.upgradeHttp(url); // cleartext mati; HTTP lokal tetap
        notePrivateHost(tab, url);
        tab.url = url;
        tab.blocked = 0;
        tab.recentBlocked.clear();
        if (tab == active) {
            homeView.setVisibility(View.GONE);
            tab.wv.setVisibility(View.VISIBLE);
            addressBar.setText(url);
        }
        tab.wv.loadUrl(url);
        updateChrome();
    }

    void goHome() {
        if (active == null) return;
        active.url = null;
        active.title = active.priv ? "Tab privat" : "Tab baru";
        active.wv.stopLoading();
        switchTab(active);
    }

    void updateChrome() {
        if (tabBtn == null) return;
        tabBtn.setText("[" + tabs.size() + "]");
        int blocked = active == null ? 0 : active.blocked;
        shieldBtn.setText(blocked > 0 ? "Shield·" + blocked : "Shield");
        shieldBtn.setTextColor(shieldEnabled() ? TEAL : MUTED);
        boolean canBack = active != null && active.url != null && active.wv.canGoBack();
        boolean canFwd = active != null && active.url != null && active.wv.canGoForward();
        backBtn.setTextColor(canBack ? Color.WHITE : MUTED);
        fwdBtn.setTextColor(canFwd ? Color.WHITE : MUTED);
    }

    boolean shieldEnabled() { return prefs.getBoolean("shield", true); }

    Set<String> whitelist() {
        return new HashSet<>(prefs.getStringSet("shieldWhitelist", new HashSet<String>()));
    }

    boolean siteWhitelisted(String host) {
        if (host == null) return false;
        for (String w : whitelist()) if (host.equals(w) || host.endsWith("." + w)) return true;
        return false;
    }

    final class OmpongClient extends WebViewClient {
        final Tab tab;
        OmpongClient(Tab tab) { this.tab = tab; }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            notePrivateHost(tab, url);
            if (!shieldEnabled() || shield == null) return null;
            String referer = request.getRequestHeaders() == null
                    ? null : request.getRequestHeaders().get("Referer");
            String pageUrl = referer != null ? referer : tab.url;
            if (siteWhitelisted(Shield.hostOf(pageUrl))) return null;
            if (shield.shouldBlock(url, pageUrl, request.isForMainFrame())) {
                tab.blocked++;
                String host = Shield.hostOf(url);
                synchronized (tab.recentBlocked) {
                    if (host != null && !tab.recentBlocked.contains(host)) {
                        tab.recentBlocked.add(0, host);
                        while (tab.recentBlocked.size() > 30) tab.recentBlocked.remove(tab.recentBlocked.size() - 1);
                    }
                }
                sessionBlocked++;
                ui.post(() -> { if (tab == active) updateChrome(); });
                Map<String, String> headers = new HashMap<>();
                headers.put("Access-Control-Allow-Origin", "*");
                return new WebResourceResponse("text/plain", "utf-8", 200, "OK",
                        headers, new ByteArrayInputStream(new byte[0]));
            }
            return null;
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            String lower = url.toLowerCase(Locale.ROOT);
            if (lower.startsWith("http://")) {
                String upgraded = Urls.upgradeHttp(url);
                if (!upgraded.equals(url)) { view.loadUrl(upgraded); return true; }
                return false; // host lokal: diizinkan network security config
            }
            if (lower.startsWith("https://")
                    || lower.startsWith("about:") || lower.startsWith("data:")) return false;
            // Skema aplikasi lain (intent:, tel:, mailto:, market:, whatsapp:) -> sistem
            try {
                Intent intent = lower.startsWith("intent:")
                        ? Intent.parseUri(url, Intent.URI_INTENT_SCHEME)
                        : new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addCategory(Intent.CATEGORY_BROWSABLE);
                startActivity(intent);
            } catch (Exception e) {
                toast("Tidak ada aplikasi untuk membuka tautan ini.");
            }
            return true;
        }

        @Override public void onPageStarted(WebView view, String url, android.graphics.Bitmap favicon) {
            tab.url = url;
            notePrivateHost(tab, url);
            tab.blocked = 0;
            tab.recentBlocked.clear();
            if (tab == active) {
                addressBar.setText(url);
                homeView.setVisibility(View.GONE);
                view.setVisibility(View.VISIBLE);
                progress.setVisibility(View.VISIBLE);
                updateChrome();
            }
        }

        @Override public void onPageFinished(WebView view, String url) {
            tab.url = url;
            String title = view.getTitle();
            if (title != null && !title.isEmpty()) tab.title = title;
            if (!tab.priv) addHistory(title, url);
            injectPageScripts(tab, url);
            if (tab == active) {
                addressBar.setText(url);
                progress.setVisibility(View.GONE);
                updateChrome();
            }
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame()) {
                String desc = error.getDescription() == null ? "" : error.getDescription().toString();
                String html = "<html><head><meta name='viewport' content='width=device-width'>"
                        + "<style>body{background:#0B0B1E;color:#fff;font-family:sans-serif;padding:32px}"
                        + "a{color:#2DE1C2}</style></head><body><h2>Halaman tidak dapat dimuat</h2>"
                        + "<p>" + escapeHtml(desc) + "</p><p>" + escapeHtml(request.getUrl().toString())
                        + "</p><p>Periksa koneksi, lalu coba lagi.</p></body></html>";
                view.loadDataWithBaseURL(null, html, "text/html", "utf-8", null);
            }
        }

        @Override
        public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
            // Tolak bawaan (audit A-1): tidak ada opsi "tetap lanjut".
            // Dialog di bawah hanya memberi tahu; handler sudah dibatalkan
            // sebelum dialog tampil, apa pun yang ditekan pengguna.
            handler.cancel();
            String reason;
            switch (error.getPrimaryError()) {
                case SslError.SSL_EXPIRED: reason = "sertifikat kedaluwarsa"; break;
                case SslError.SSL_IDMISMATCH: reason = "nama host tidak cocok dengan sertifikat"; break;
                case SslError.SSL_NOTYETVALID: reason = "sertifikat belum berlaku"; break;
                case SslError.SSL_UNTRUSTED: reason = "penerbit sertifikat tidak tepercaya"; break;
                case SslError.SSL_DATE_INVALID: reason = "tanggal sertifikat tidak valid"; break;
                case SslError.SSL_INVALID: reason = "sertifikat tidak valid"; break;
                default: reason = "galat SSL " + error.getPrimaryError(); break;
            }
            new AlertDialog.Builder(MainActivity.this)
                    .setTitle("Koneksi diblokir: sertifikat bermasalah")
                    .setMessage("Koneksi ke " + Urls.displayHost(error.getUrl())
                            + " dibatalkan karena " + reason + ". Ompong tidak "
                            + "menyediakan opsi melanjutkan koneksi yang tidak "
                            + "terverifikasi.")
                    .setPositiveButton("Mengerti", null)
                    .show();
        }
    }

    final class OmpongChrome extends WebChromeClient {
        final Tab tab;
        OmpongChrome(Tab tab) { this.tab = tab; }

        @Override public void onProgressChanged(WebView view, int newProgress) {
            if (tab != active) return;
            progress.setProgress(newProgress);
            progress.setVisibility(newProgress >= 100 ? View.GONE : View.VISIBLE);
        }

        @Override public void onReceivedTitle(WebView view, String title) {
            if (title != null && !title.isEmpty()) tab.title = title;
        }

        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback,
                                         FileChooserParams params) {
            if (fileCallback != null) fileCallback.onReceiveValue(null);
            fileCallback = callback;
            try {
                startActivityForResult(params.createIntent(), REQ_FILE);
            } catch (Exception e) {
                fileCallback = null;
                toast("Tidak ada aplikasi pemilih berkas.");
                return false;
            }
            return true;
        }

        @Override
        public boolean onJsAlert(WebView view, String url, String message, JsResult result) {
            new AlertDialog.Builder(MainActivity.this)
                    .setTitle(Urls.displayHost(url)).setMessage(message)
                    .setPositiveButton("OK", (d, w) -> result.confirm())
                    .setOnCancelListener(d -> result.cancel()).show();
            return true;
        }

        @Override
        public boolean onJsConfirm(WebView view, String url, String message, JsResult result) {
            new AlertDialog.Builder(MainActivity.this)
                    .setTitle(Urls.displayHost(url)).setMessage(message)
                    .setPositiveButton("OK", (d, w) -> result.confirm())
                    .setNegativeButton("Batal", (d, w) -> result.cancel())
                    .setOnCancelListener(d -> result.cancel()).show();
            return true;
        }

        @Override
        public boolean onJsPrompt(WebView view, String url, String message,
                                  String defaultValue, JsPromptResult result) {
            final EditText input = new EditText(MainActivity.this);
            input.setText(defaultValue == null ? "" : defaultValue);
            new AlertDialog.Builder(MainActivity.this)
                    .setTitle(Urls.displayHost(url)).setMessage(message).setView(input)
                    .setPositiveButton("OK", (d, w) -> result.confirm(input.getText().toString()))
                    .setNegativeButton("Batal", (d, w) -> result.cancel())
                    .setOnCancelListener(d -> result.cancel()).show();
            return true;
        }

        @Override
        public void onGeolocationPermissionsShowPrompt(String origin,
                                                       GeolocationPermissions.Callback callback) {
            new AlertDialog.Builder(MainActivity.this)
                    .setTitle("Izin lokasi")
                    .setMessage(Urls.displayHost(origin) + " meminta lokasi Anda. Izinkan?")
                    .setPositiveButton("Izinkan", (d, w) -> callback.invoke(origin, true, false))
                    .setNegativeButton("Tolak", (d, w) -> callback.invoke(origin, false, false))
                    .show();
        }

        @Override public void onPermissionRequest(PermissionRequest request) {
            // Kamera/mikrofon dari web ditolak di 0.1.0 sampai alur izin runtime diuji di HP.
            request.deny();
            toast("Izin kamera/mikrofon web belum didukung di Ompong 0.1.0.");
        }

        @Override
        public void onShowCustomView(View view, CustomViewCallback callback) {
            if (customView != null) { callback.onCustomViewHidden(); return; }
            customView = view;
            customCallback = callback;
            FrameLayout decor = (FrameLayout) getWindow().getDecorView();
            decor.addView(view, new FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        }

        @Override public void onHideCustomView() {
            if (customView == null) return;
            FrameLayout decor = (FrameLayout) getWindow().getDecorView();
            decor.removeView(customView);
            customView = null;
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
            if (customCallback != null) customCallback.onCustomViewHidden();
            customCallback = null;
        }

        @Override
        public boolean onCreateWindow(WebView view, boolean isDialog, boolean isUserGesture,
                                      Message resultMsg) {
            // target=_blank: buka tab baru (supportMultipleWindows mati, jadi ini jarang terpanggil)
            Tab t = newTab(tab.priv, true);
            WebView.WebViewTransport transport = (WebView.WebViewTransport) resultMsg.obj;
            transport.setWebView(t.wv);
            resultMsg.sendToTarget();
            return true;
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_FILE && fileCallback != null) {
            Uri[] result = WebChromeClient.FileChooserParams.parseResult(resultCode, data);
            fileCallback.onReceiveValue(result);
            fileCallback = null;
        }
    }

    // ---------- Injeksi: kosmetik Shield + userscript ----------
    void injectPageScripts(Tab tab, String url) {
        if (!prefs.getBoolean("javascript", true)) return;
        StringBuilder js = new StringBuilder();
        if (shieldEnabled() && shield != null && !siteWhitelisted(Shield.hostOf(url))) {
            List<String> selectors = shield.cosmeticSelectorsFor(Shield.hostOf(url));
            if (!selectors.isEmpty()) {
                StringBuilder css = new StringBuilder();
                for (String sel : selectors) {
                    if (css.length() > 0) css.append(',');
                    css.append(sel);
                }
                css.append("{display:none !important;}");
                js.append("(function(){var s=document.createElement('style');")
                        .append("s.textContent=").append(jsString(css.toString()))
                        .append(";document.documentElement.appendChild(s);})();");
            }
        }
        for (String[] script : userscripts()) {
            if (!"1".equals(script[1])) continue;
            String code = new String(Base64.decode(script[2], Base64.DEFAULT), StandardCharsets.UTF_8);
            js.append("\ntry{\n").append(code).append("\n}catch(e){console.warn('Ompong userscript',e);}");
        }
        if (js.length() > 0) tab.wv.evaluateJavascript(js.toString(), null);
    }

    static String jsString(String s) {
        return "'" + s.replace("\\", "\\\\").replace("'", "\\'")
                .replace("\n", "\\n").replace("\r", "") + "'";
    }

    static String escapeHtml(String s) {
        if (s == null) return "";
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
                .replace("\"", "&quot;");
    }

    // ---------- Unduhan ----------
    void startDownload(String url, String userAgent, String contentDisposition, String mimeType) {
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                        != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 7);
        }
        try {
            String name = URLUtil.guessFileName(url, contentDisposition, mimeType);
            DownloadManager.Request req = new DownloadManager.Request(Uri.parse(url));
            req.setMimeType(mimeType);
            req.addRequestHeader("User-Agent", userAgent);
            String cookie = CookieManager.getInstance().getCookie(url);
            if (cookie != null) req.addRequestHeader("Cookie", cookie);
            req.setTitle(name);
            req.setDescription("Diunduh dengan Ompong");
            req.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
            req.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, "Ompong/" + name);
            DownloadManager dm = (DownloadManager) getSystemService(DOWNLOAD_SERVICE);
            dm.enqueue(req);
            recordDownload(name, url);
            toast("Mengunduh " + name + " ke Download/Ompong");
        } catch (Exception e) {
            toast("Unduhan gagal dimulai: " + e.getMessage());
        }
    }

    void recordDownload(String name, String url) {
        String raw = prefs.getString("downloads", "");
        String entry = System.currentTimeMillis() + "\t" + name + "\t" + url;
        prefs.edit().putString("downloads", entry + "\n" + raw).apply();
    }

    // ---------- Bookmark & riwayat ----------
    List<String[]> entries(String key) {
        List<String[]> out = new ArrayList<>();
        String raw = prefs.getString(key, "");
        for (String line : raw.split("\n")) {
            if (line.trim().isEmpty()) continue;
            out.add(line.split("\t", 3));
        }
        return out;
    }

    void saveEntries(String key, List<String[]> list) {
        StringBuilder sb = new StringBuilder();
        for (String[] e : list) {
            for (int i = 0; i < e.length; i++) {
                if (i > 0) sb.append('\t');
                sb.append(e[i] == null ? "" : e[i].replace("\t", " ").replace("\n", " "));
            }
            sb.append('\n');
        }
        prefs.edit().putString(key, sb.toString()).apply();
    }

    void addHistory(String title, String url) {
        if (url == null || !(url.startsWith("http://") || url.startsWith("https://"))) return;
        List<String[]> list = entries("history");
        if (!list.isEmpty() && list.get(0).length == 3 && url.equals(list.get(0)[2])) return;
        list.add(0, new String[]{String.valueOf(System.currentTimeMillis()),
                title == null ? Urls.displayHost(url) : title, url});
        while (list.size() > 300) list.remove(list.size() - 1);
        saveEntries("history", list);
    }

    void toggleBookmark() {
        if (active == null || active.url == null) { toast("Buka halaman dulu untuk mem-bookmark."); return; }
        List<String[]> list = entries("bookmarks");
        for (int i = 0; i < list.size(); i++) {
            if (list.get(i).length == 2 && active.url.equals(list.get(i)[1])) {
                list.remove(i);
                saveEntries("bookmarks", list);
                toast("Bookmark dihapus.");
                return;
            }
        }
        list.add(0, new String[]{active.title, active.url});
        saveEntries("bookmarks", list);
        toast("Ditambah ke bookmark: " + active.title);
    }

    void showEntries(String title, String key, boolean withTime) {
        final List<String[]> list = entries(key);
        if (list.isEmpty()) { toast(title + " masih kosong."); return; }
        CharSequence[] items = new CharSequence[list.size()];
        SimpleDateFormat fmt = new SimpleDateFormat("d MMM HH:mm", new Locale("id", "ID"));
        for (int i = 0; i < list.size(); i++) {
            String[] e = list.get(i);
            if (withTime && e.length == 3) {
                String when = "";
                try { when = fmt.format(new Date(Long.parseLong(e[0]))) + " · "; } catch (Exception ignored) {}
                items[i] = e[1] + "\n" + when + Urls.displayHost(e[2]);
            } else if (e.length >= 2) {
                items[i] = e[0] + "\n" + Urls.displayHost(e[1]);
            } else items[i] = e[0];
        }
        new AlertDialog.Builder(this).setTitle(title)
                .setItems(items, (d, w) -> {
                    String[] e = list.get(w);
                    String url = withTime && e.length == 3 ? e[2] : (e.length >= 2 ? e[1] : null);
                    if (url != null && active != null) navigate(active, url);
                })
                .setNeutralButton("Hapus semua", (d, w) -> {
                    prefs.edit().remove(key).apply();
                    toast(title + " dibersihkan.");
                })
                .setNegativeButton("Tutup", null)
                .show();
    }

    // ---------- Panel & menu ----------
    void showShieldPanel() {
        String host = active == null ? null : Shield.hostOf(active.url);
        boolean whitelisted = siteWhitelisted(host);
        StringBuilder msg = new StringBuilder();
        msg.append(shieldEnabled() ? "Shield aktif" : "Shield mati (pengaturan)");
        if (host != null) msg.append(" untuk ").append(host);
        msg.append("\n\nDiblokir di tab ini: ").append(active == null ? 0 : active.blocked);
        msg.append("\nTotal sejak dipasang: ")
                .append(prefs.getLong("shieldTotal", 0) + sessionBlocked);
        if (shield != null) {
            msg.append("\nAturan jaringan: ").append(shield.networkRules)
                    .append(" · kosmetik: ").append(shield.cosmeticRules)
                    .append(" · diabaikan: ").append(shield.ignoredRules);
        }
        if (active != null && !active.recentBlocked.isEmpty()) {
            msg.append("\n\nDomain terakhir diblokir:");
            synchronized (active.recentBlocked) {
                for (String h : active.recentBlocked) msg.append("\n• ").append(h);
            }
        }
        msg.append("\n\nCatatan jujur: daftar bawaan masih awal (bukan EasyList lengkap). "
                + "Iklan first-party yang menyatu dengan stream (mis. sebagian YouTube/Spotify) "
                + "tidak dijanjikan hilang.");
        AlertDialog.Builder b = new AlertDialog.Builder(this)
                .setTitle("Ompong Shield").setMessage(msg.toString())
                .setNegativeButton("Tutup", null);
        if (host != null) {
            b.setPositiveButton(whitelisted ? "Aktifkan Shield di situs ini" : "Matikan Shield di situs ini",
                    (d, w) -> {
                        Set<String> wl = whitelist();
                        if (whitelisted) wl.remove(host); else wl.add(host);
                        prefs.edit().putStringSet("shieldWhitelist", wl).apply();
                        toast(whitelisted ? "Shield aktif lagi di " + host
                                : "Shield dimatikan di " + host + ". Muat ulang halaman.");
                        if (active != null && active.url != null) active.wv.reload();
                    });
        }
        b.show();
    }

    void showTabs() {
        CharSequence[] items = new CharSequence[tabs.size() + 2];
        for (int i = 0; i < tabs.size(); i++) {
            Tab t = tabs.get(i);
            items[i] = (t == active ? "● " : "○ ") + (t.priv ? "[Privat] " : "")
                    + t.title + "\n" + (t.url == null ? "Beranda" : Urls.displayHost(t.url));
        }
        items[tabs.size()] = "+ Tab baru";
        items[tabs.size() + 1] = "+ Tab privat";
        new AlertDialog.Builder(this).setTitle("Tab (" + tabs.size() + ") — ketuk untuk pindah, "
                        + "tahan menu untuk menutup tab aktif")
                .setItems(items, (d, w) -> {
                    if (w < tabs.size()) switchTab(tabs.get(w));
                    else switchTab(newTab(w == tabs.size() + 1, false));
                })
                .setNeutralButton("Tutup tab aktif", (d, w) -> { if (active != null) closeTab(active); })
                .setNegativeButton("Batal", null)
                .show();
    }

    void showMenu() {
        final boolean onPage = active != null && active.url != null;
        List<String> labels = new ArrayList<>();
        labels.add("Beranda");
        labels.add("Muat ulang");
        labels.add("Tab baru");
        labels.add("Tab privat baru");
        labels.add("Tutup tab ini");
        labels.add("Bookmark");
        labels.add("Riwayat");
        labels.add("Unduhan");
        labels.add("Ekstensi & userscript");
        labels.add("Cari di halaman");
        labels.add(active != null && active.desktop ? "Mode ponsel" : "Mode desktop");
        labels.add("Bagikan halaman");
        labels.add("Salin tautan");
        labels.add("Pengaturan");
        labels.add("Tentang Ompong");
        new AlertDialog.Builder(this).setTitle("Ompong")
                .setItems(labels.toArray(new CharSequence[0]), (d, w) -> {
                    switch (w) {
                        case 0: goHome(); break;
                        case 1: if (onPage) active.wv.reload(); break;
                        case 2: switchTab(newTab(false, false)); break;
                        case 3: switchTab(newTab(true, false)); break;
                        case 4: if (active != null) closeTab(active); break;
                        case 5: showEntries("Bookmark", "bookmarks", false); break;
                        case 6: showEntries("Riwayat", "history", true); break;
                        case 7: showDownloads(); break;
                        case 8: showExtensions(); break;
                        case 9: findInPage(); break;
                        case 10:
                            if (active != null) {
                                active.desktop = !active.desktop;
                                applySettings(active);
                                if (onPage) active.wv.reload();
                                toast(active.desktop ? "Mode desktop aktif." : "Mode ponsel aktif.");
                            }
                            break;
                        case 11:
                            if (onPage) {
                                Intent share = new Intent(Intent.ACTION_SEND);
                                share.setType("text/plain");
                                share.putExtra(Intent.EXTRA_SUBJECT, active.title);
                                share.putExtra(Intent.EXTRA_TEXT, active.url);
                                startActivity(Intent.createChooser(share, "Bagikan"));
                            } else toast("Tidak ada halaman untuk dibagikan.");
                            break;
                        case 12:
                            if (onPage) {
                                ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                                cm.setPrimaryClip(ClipData.newPlainText("url", active.url));
                                toast("Tautan disalin.");
                            }
                            break;
                        case 13: showSettings(); break;
                        case 14: showAbout(); break;
                        default: break;
                    }
                }).show();
    }

    void showDownloads() {
        final List<String[]> list = entries("downloads");
        if (list.isEmpty()) {
            toast("Belum ada unduhan dari Ompong. Berkas masuk ke Download/Ompong.");
            return;
        }
        CharSequence[] items = new CharSequence[list.size()];
        for (int i = 0; i < list.size(); i++) {
            String[] e = list.get(i);
            items[i] = (e.length >= 2 ? e[1] : e[0]) + "\nDownload/Ompong";
        }
        new AlertDialog.Builder(this).setTitle("Unduhan Ompong")
                .setItems(items, (d, w) -> {
                    try {
                        startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS));
                    } catch (Exception e) {
                        toast("Buka aplikasi File > Download > Ompong.");
                    }
                })
                .setNegativeButton("Tutup", null).show();
    }

    void findInPage() {
        if (active == null || active.url == null) { toast("Buka halaman dulu."); return; }
        final EditText input = new EditText(this);
        input.setHint("Kata yang dicari");
        new AlertDialog.Builder(this).setTitle("Cari di halaman").setView(input)
                .setPositiveButton("Cari", (d, w) -> {
                    String q = input.getText().toString();
                    if (!q.isEmpty()) {
                        active.wv.findAllAsync(q);
                        toast("Menyorot \"" + q + "\". Gunakan menu lagi untuk kata lain.");
                    }
                })
                .setNeutralButton("Hapus sorotan", (d, w) -> active.wv.clearMatches())
                .setNegativeButton("Batal", null).show();
    }

    // ---------- Ekstensi subset jujur: userscript ----------
    List<String[]> userscripts() {
        List<String[]> out = new ArrayList<>();
        String raw = prefs.getString("userscripts", null);
        if (raw == null) {
            out.add(new String[]{"Mode gelap paksa", "0", b64(
                    "var s=document.createElement('style');"
                    + "s.textContent='html{filter:invert(0.92) hue-rotate(180deg);background:#111}'"
                    + "+'img,video{filter:invert(1) hue-rotate(180deg)}';"
                    + "document.documentElement.appendChild(s);")});
            out.add(new String[]{"Hentikan autoplay video", "0", b64(
                    "document.querySelectorAll('video').forEach(function(v){"
                    + "v.autoplay=false;v.removeAttribute('autoplay');});")});
            out.add(new String[]{"Perbesar teks 110%", "0", b64(
                    "document.documentElement.style.fontSize='110%';")});
            saveUserscripts(out);
            return out;
        }
        for (String line : raw.split("\n")) {
            String[] p = line.split("\t", 3);
            if (p.length == 3) out.add(p);
        }
        return out;
    }

    static String b64(String s) {
        return Base64.encodeToString(s.getBytes(StandardCharsets.UTF_8), Base64.NO_WRAP);
    }

    void saveUserscripts(List<String[]> list) {
        StringBuilder sb = new StringBuilder();
        for (String[] s : list) sb.append(s[0]).append('\t').append(s[1]).append('\t').append(s[2]).append('\n');
        prefs.edit().putString("userscripts", sb.toString()).apply();
    }

    void showExtensions() {
        final List<String[]> list = userscripts();
        CharSequence[] items = new CharSequence[list.size() + 1];
        for (int i = 0; i < list.size(); i++) {
            items[i] = ("1".equals(list.get(i)[1]) ? "☑ " : "☐ ") + list.get(i)[0];
        }
        items[list.size()] = "+ Tambah userscript sendiri";
        new AlertDialog.Builder(this)
                .setTitle("Ekstensi & userscript")
                .setMessage("Jujur: WebView Android tidak mendukung ekstensi Chrome/Chrome Web Store, "
                        + "jadi uBlock Origin dsb. belum bisa dipasang di jalur ini. Yang bekerja sekarang: "
                        + "Ompong Shield bawaan + userscript di bawah (dijalankan tiap halaman selesai dimuat). "
                        + "Jalur ekstensi penuh direncanakan lewat mesin GeckoView/Chromium dan belum terbukti.")
                .setItems(items, (d, w) -> {
                    if (w < list.size()) {
                        String[] s = list.get(w);
                        s[1] = "1".equals(s[1]) ? "0" : "1";
                        saveUserscripts(list);
                        toast(s[0] + ("1".equals(s[1]) ? " aktif. Muat ulang halaman." : " mati."));
                        showExtensions();
                    } else {
                        promptTwo("Userscript baru", "Nama", "Kode JavaScript",
                                (name, code) -> {
                                    if (name.trim().isEmpty() || code.trim().isEmpty()) {
                                        toast("Nama dan kode wajib diisi.");
                                        return;
                                    }
                                    List<String[]> cur = userscripts();
                                    cur.add(new String[]{name.trim(), "1", b64(code)});
                                    saveUserscripts(cur);
                                    toast("Userscript \"" + name.trim() + "\" aktif. "
                                            + "Hanya jalankan kode yang Anda percaya.");
                                });
                    }
                })
                .setNeutralButton("Hapus userscript buatan sendiri", (d, w) -> {
                    List<String[]> cur = userscripts();
                    while (cur.size() > 3) cur.remove(cur.size() - 1);
                    saveUserscripts(cur);
                    toast("Userscript buatan sendiri dihapus.");
                })
                .setNegativeButton("Tutup", null)
                .show();
    }

    // ---------- Pengaturan ----------
    void showSettings() {
        final String[] keys = {"shield", "blockThirdPartyCookies", "javascript"};
        CharSequence[] items = new CharSequence[]{
                (shieldEnabled() ? "☑ " : "☐ ") + "Ompong Shield (blokir iklan/pelacak)",
                (prefs.getBoolean("blockThirdPartyCookies", true) ? "☑ " : "☐ ")
                        + "Blokir cookie pihak ketiga",
                (prefs.getBoolean("javascript", true) ? "☑ " : "☐ ") + "JavaScript",
                "Mesin pencari: " + prefs.getString("searchEngine", "DuckDuckGo"),
                "Bersihkan riwayat, cookie & cache",
                "Reset shortcut beranda",
        };
        new AlertDialog.Builder(this).setTitle("Pengaturan")
                .setItems(items, (d, w) -> {
                    if (w < 3) {
                        boolean cur = prefs.getBoolean(keys[w], true);
                        prefs.edit().putBoolean(keys[w], !cur).apply();
                        for (Tab t : tabs) applySettings(t);
                        updateChrome();
                        toast("Pengaturan disimpan. Muat ulang halaman agar terasa.");
                        showSettings();
                    } else if (w == 3) {
                        final String[] engines = {"DuckDuckGo", "Google", "Bing"};
                        new AlertDialog.Builder(this).setTitle("Mesin pencari")
                                .setItems(engines, (d2, w2) -> {
                                    prefs.edit().putString("searchEngine", engines[w2]).apply();
                                    toast("Mesin pencari: " + engines[w2]);
                                }).show();
                    } else if (w == 4) {
                        prefs.edit().remove("history").apply();
                        CookieManager.getInstance().removeAllCookies(null);
                        WebStorage.getInstance().deleteAllData();
                        for (Tab t : tabs) {
                            t.wv.clearCache(true);
                            t.wv.clearHistory();
                            t.wv.clearFormData();
                        }
                        toast("Riwayat, cookie, dan cache dibersihkan. Bookmark tetap.");
                    } else {
                        prefs.edit().remove("shortcuts").apply();
                        refreshShortcuts();
                        toast("Shortcut beranda direset.");
                    }
                })
                .setNegativeButton("Tutup", null).show();
    }

    void showAbout() {
        new AlertDialog.Builder(this).setTitle("Ompong Browser 0.1.0")
                .setMessage("Browser ringan gelap dengan Ompong Shield, dikembangkan dari konsep "
                        + "Madify (ringan) dan Brave Shields (blokir iklan/pelacak). Bukan fork dan "
                        + "tidak berafiliasi dengan keduanya.\n\n"
                        + "Mesin: WebView sistem Android. Ekstensi Chrome belum didukung mesin ini; "
                        + "subset yang bekerja adalah Shield + userscript.\n\n"
                        + "Build uji debug — belum terbukti di semua perangkat. Laporkan bug beserta "
                        + "langkahnya.")
                .setPositiveButton("OK", null).show();
    }

    // ---------- Util dialog ----------
    interface TwoInput { void onInput(String a, String b); }

    void promptTwo(String title, String hintA, String hintB, final TwoInput cb) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(20), dp(8), dp(20), 0);
        final EditText a = new EditText(this);
        a.setHint(hintA);
        final EditText b = new EditText(this);
        b.setHint(hintB);
        b.setMinLines(2);
        col.addView(a);
        col.addView(b);
        new AlertDialog.Builder(this).setTitle(title).setView(col)
                .setPositiveButton("Simpan", (d, w) ->
                        cb.onInput(a.getText().toString(), b.getText().toString()))
                .setNegativeButton("Batal", null).show();
    }

    void toast(String msg) { Toast.makeText(this, msg, Toast.LENGTH_LONG).show(); }

    void hideKeyboard() {
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        View v = getCurrentFocus();
        if (imm != null && v != null) imm.hideSoftInputFromWindow(v.getWindowToken(), 0);
    }

    // ---------- Jam & RAM ----------
    void startClockAndRam() {
        final Runnable tick = new Runnable() {
            @Override public void run() {
                Date now = new Date();
                clockText.setText(new SimpleDateFormat("HH:mm", Locale.ROOT).format(now));
                int hour = Integer.parseInt(new SimpleDateFormat("HH", Locale.ROOT).format(now));
                String greet = hour < 4 ? "Selamat malam" : hour < 11 ? "Selamat pagi"
                        : hour < 15 ? "Selamat siang" : hour < 19 ? "Selamat sore" : "Selamat malam";
                greetText.setText(greet + " · "
                        + new SimpleDateFormat("EEEE, d MMM yyyy", new Locale("id", "ID")).format(now));
                Debug.MemoryInfo mi = new Debug.MemoryInfo();
                Debug.getMemoryInfo(mi);
                ramPill.setText((mi.getTotalPss() / 1024) + " MB");
                ui.postDelayed(this, 5000);
            }
        };
        ui.post(tick);
    }

    // ---------- Lifecycle ----------
    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        ArrayList<String> urls = new ArrayList<>();
        for (Tab t : tabs) urls.add(t.priv ? "" : (t.url == null ? "" : t.url));
        out.putStringArrayList("tabUrls", urls);
        out.putInt("activeTab", Math.max(0, tabs.indexOf(active)));
    }

    @Override public void onBackPressed() {
        if (customView != null) {
            // keluar fullscreen video
            FrameLayout decor = (FrameLayout) getWindow().getDecorView();
            decor.removeView(customView);
            customView = null;
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
            if (customCallback != null) customCallback.onCustomViewHidden();
            customCallback = null;
            return;
        }
        if (active != null && active.url != null && active.wv.canGoBack()) {
            active.wv.goBack();
        } else if (active != null && active.url != null) {
            goHome();
        } else {
            moveTaskToBack(true);
        }
    }

    @Override protected void onPause() {
        super.onPause();
        for (Tab t : tabs) t.wv.onPause();
        if (sessionBlocked > 0) {
            prefs.edit().putLong("shieldTotal",
                    prefs.getLong("shieldTotal", 0) + sessionBlocked).apply();
            sessionBlocked = 0;
        }
        CookieManager.getInstance().flush();
    }

    @Override protected void onResume() {
        super.onResume();
        for (Tab t : tabs) t.wv.onResume();
        updateChrome();
    }

    @Override protected void onDestroy() {
        // Bila proses dimatikan paksa (force-stop/crash) pembersihan ini
        // tidak jalan — batas yang dinyatakan di README uji.
        if (tabs.stream().anyMatch(t -> t.priv)) clearPrivateData();
        for (Tab t : tabs) {
            content.removeView(t.wv);
            t.wv.destroy();
        }
        tabs.clear();
        super.onDestroy();
    }
}
