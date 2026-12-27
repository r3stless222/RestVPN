package app.restvpn;

import static app.restvpn.Glass.*;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.graphics.*;
import android.graphics.drawable.ColorDrawable;
import android.net.VpnService;
import android.os.*;
import android.text.Editable;
import android.text.InputType;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.view.*;
import android.widget.*;

import org.json.*;

import java.net.*;
import java.util.*;
import java.util.concurrent.*;

public final class Main extends Activity {
    private LinearLayout root, body, nav, header;
    private ListView scroll;
    private final ServerAdapter adapter = new ServerAdapter();
    private Dashboard dashboard;
    private Dialog sheet;
    private TextView logView;
    private int tab;
    private boolean previous, loading;
    private final Glass.Ambient ambient = new Glass.Ambient();
    private final Handler timer = new Handler(Looper.getMainLooper());
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private Profiles profiles;
    Glass ui;
    JSONObject db;
    boolean testing;
    final Map<String, Integer> times = new ConcurrentHashMap<>();
    private final Runnable tick =
            new Runnable() {
                public void run() {
                    if (previous != Tunnel.busy
                            || (dashboard != null && dashboard.session != Tunnel.session)) show();
                    if (dashboard != null) dashboard.update();
                    if (logView != null && !Tunnel.events().contentEquals(logView.getText()))
                        logView.setText(Tunnel.events());
                    timer.postDelayed(this, 1000);
                }
            };

    @Override
    public void onCreate(Bundle b) {
        super.onCreate(b);
        profiles = new Profiles(this);
        try {
            db = profiles.load();
        } catch (Exception e) {
            toast("Не удалось открыть хранилище профилей");
            finish();
            return;
        }
        ui = new Glass(this);
        root = ui.box(false);
        root.setBackground(ambient);
        edgeToEdge();
        setContentView(root);
        header = ui.box(true);
        int gap = ui.dp(ui.shortScreen ? 2 : 9);
        header.setPadding(ui.dp(19), gap, ui.dp(17), gap);
        root.addView(header);
        body = ui.box(false);
        body.setGravity(Gravity.TOP);
        int edge = ui.dp(ui.compact ? 14 : 18);
        body.setPadding(edge, ui.dp(ui.shortScreen ? 3 : 7), edge, ui.dp(ui.shortScreen ? 0 : 4));
        scroll = new ListView(this);
        scroll.setDivider(null);
        scroll.setItemsCanFocus(true);
        scroll.setSelector(new ColorDrawable(Color.TRANSPARENT));
        scroll.setVerticalScrollBarEnabled(false);
        scroll.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        scroll.addHeaderView(body, null, false);
        scroll.setAdapter(adapter);
        root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        nav = ui.box(true);
        nav.setBackground(ui.surface(NAV, 25));
        int pad = ui.dp(ui.shortScreen ? 4 : 6);
        nav.setPadding(pad, pad, pad, pad);
        LinearLayout.LayoutParams navLayout = new LinearLayout.LayoutParams(-1, -2);
        navLayout.setMargins(
                edge, ui.dp(ui.shortScreen ? 3 : 6), edge, ui.dp(ui.shortScreen ? 6 : 14));
        root.addView(nav, navLayout);
        if (b != null) tab = b.getInt("tab");
        show();
        refresh(true);
    }

    @SuppressWarnings(
            "deprecation") // Legacy opt-in on API 30–34. Android 15+ already draws under the bars.
    private void edgeToEdge() {
        if (Build.VERSION.SDK_INT < 30) return;
        if (Build.VERSION.SDK_INT < 35) getWindow().setDecorFitsSystemWindows(false);
        root.setOnApplyWindowInsetsListener(
                (v, insets) -> {
                    Insets edges =
                            insets.getInsets(
                                    WindowInsets.Type.systemBars()
                                            | WindowInsets.Type.displayCutout()
                                            | WindowInsets.Type.ime());
                    v.setPadding(edges.left, edges.top, edges.right, edges.bottom);
                    return insets;
                });
    }

    @Override
    protected void onSaveInstanceState(Bundle b) {
        super.onSaveInstanceState(b);
        b.putInt("tab", tab);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (db != null) tick.run();
    }

    @Override
    protected void onPause() {
        timer.removeCallbacks(tick);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        close();
        io.shutdownNow();
        super.onDestroy();
    }

    void add(View v) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.bottomMargin = ui.dp(ui.shortScreen ? 8 : 12);
        body.addView(v, p);
    }

    void hint(String s) {
        add(ui.text(s, 13, MUTED, 550));
    }

    void toast(String s) {
        Toast.makeText(this, s, Toast.LENGTH_SHORT).show();
    }

    boolean locked() {
        if (Tunnel.busy) toast("Сначала отключите VPN");
        else if (loading) toast("Дождитесь обновления");
        return Tunnel.busy || loading;
    }

    void change(String key, Object value) {
        try {
            db.put(key, value);
            profiles.save(db);
        } catch (Exception e) {
            toast("Не удалось сохранить изменения");
            try {
                db = profiles.load();
            } catch (Exception ex) {
                finish();
                return;
            }
        }
        show();
    }

    void page(int i) {
        close();
        getSystemService(android.view.inputmethod.InputMethodManager.class)
                .hideSoftInputFromWindow(root.getWindowToken(), 0);
        tab = i;
        show();
        scroll.setSelection(0);
        body.setAlpha(.4f);
        body.setTranslationY(ui.dp(5));
        body.animate().translationY(0).alpha(1).setDuration(165).start();
    }

    void show() {
        previous = Tunnel.busy;
        adapter.rows.clear();
        adapter.manual.clear();
        adapter.notifyDataSetChanged();
        ambient.active(Tunnel.active);
        header.removeAllViews();
        body.removeAllViews();
        nav.removeAllViews();
        dashboard = null;
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.drawable.icon);
        header.addView(logo, ui.dp(31), ui.dp(31));
        header.addView(ui.space(7, 1));
        header.addView(ui.text("Rest", 21, LIGHT, 800));
        header.addView(ui.text("VPN", 21, MINT, 800));
        header.addView(ui.space(11, 1));
        header.addView(ui.badge("0.3.0", ICE));
        header.addView(ui.space(1, 1), ui.weight());
        View extra =
                tab == 2
                        ? ui.tool(LOG, "Журнал", ICE, this::logs)
                        : ui.tool(ADD, "Добавить сервер", LIGHT, this::addSheet);
        extra.setBackground(ui.surface(INSET, 16));
        header.addView(extra);
        String[] pages = {"Главная", "Серверы", "Настройки"};
        int[] icons = {HOME, SERVERS, SETTINGS};
        for (int i = 0; i < pages.length; i++) {
            int index = i;
            int color = i == tab ? LIGHT : MUTED;
            TextView t = ui.single(pages[i], 12, color, i == tab ? 800 : 650);
            t.setGravity(Gravity.CENTER);
            t.setCompoundDrawablePadding(ui.dp(4));
            t.setCompoundDrawablesWithIntrinsicBounds(
                    null, ui.new Glyph(icons[i], color, 21), null, null);
            t.setSelected(i == tab);
            if (i == tab) t.setBackground(ui.surface(BUTTON, 19));
            ui.action(t, () -> page(index));
            nav.addView(t, new LinearLayout.LayoutParams(0, ui.dp(ui.shortScreen ? 48 : 55), 1));
        }
        if (tab == 0) dashboard = new Dashboard(this);
        else if (tab == 1) servers();
        else settings();
    }

    static String name(JSONObject n) {
        String raw = n.optString("name");
        String clean =
                raw.replaceAll("[\\x{1F1E6}-\\x{1F1FF}]{2}", "").replaceAll("\\s+", " ").trim();
        return clean.isEmpty() ? "Сервер" : clean;
    }

    static String protocol(JSONObject n) {
        String s = n.optString("protocol");
        switch (s) {
            case "hysteria2":
                s = "Hysteria 2";
                break;
            case "shadowsocks":
                s = "Shadowsocks";
                break;
            case "trojan":
                s = "Trojan";
                break;
            case "vmess":
                s = "VMess";
                break;
            default:
                s = s.toUpperCase(Locale.ROOT);
        }
        JSONObject tls = n.optJSONObject("outbound").optJSONObject("tls");
        return s
                + (tls != null && tls.has("reality") ? " Reality" : "")
                + (tls != null && tls.optBoolean("insecure") ? " · без проверки TLS" : "");
    }

    private static final java.util.regex.Pattern FLAG =
            java.util.regex.Pattern.compile("[\\x{1F1E6}-\\x{1F1FF}]{2}");

    View flag(JSONObject node) {
        if (node == null) return ui.tile(GLOBE, ICE);
        String raw = node.optString("name");
        java.util.regex.Matcher m = FLAG.matcher(raw);
        String f = m.find() ? m.group() : null;
        if (f == null) {
            String words = raw.toLowerCase(Locale.ROOT);
            String[] places = {
                "🇩🇪германия|germany|frankfurt|франкфурт",
                "🇳🇱нидерланды|netherlands|amsterdam|амстердам",
                "🇫🇮финляндия|finland|helsinki|хельсинки",
                "🇬🇧британия|united kingdom|london|лондон",
                "🇫🇷франция|france|paris|париж",
                "🇵🇱польша|poland|warsaw|варшава",
                "🇷🇺россия|russia|москва",
                "🇺🇸сша|united states|нью-йорк",
                "🇸🇪швеция|sweden",
                "🇯🇵япония|japan",
                "🇪🇺европа|europe"
            };
            outer:
            for (String p : places)
                for (String word : p.substring(4).split("\\|"))
                    if (words.contains(word)) {
                        f = p.substring(0, 4);
                        break outer;
                    }
        }
        if (f == null) return ui.tile(GLOBE, ICE);
        TextView t = ui.text(f, 23, LIGHT, 600);
        t.setGravity(Gravity.CENTER);
        t.setBackground(ui.surface(INSET, 13));
        t.setLayoutParams(new LinearLayout.LayoutParams(ui.dp(40), ui.dp(40)));
        return t;
    }

    String route() {
        return db.optBoolean("smart") ? "Умный обход" : "Весь трафик";
    }

    String split() {
        return new String[] {"Все приложения", "В обход VPN", "Только в VPN"}[db.optInt("split")];
    }

    String splitDetail() {
        if (db.optInt("split") == 0) return "Раздельное туннелирование";
        return "Выбрано приложений: " + db.optJSONArray("apps").length();
    }

    void close() {
        if (sheet != null) {
            sheet.dismiss();
            sheet = null;
        }
        logView = null;
    }

    LinearLayout panel(String title) {
        close();
        sheet = new Dialog(this, android.R.style.Theme_Material_Dialog_NoActionBar);
        sheet.setCanceledOnTouchOutside(true);
        Window w = sheet.getWindow();
        w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        w.setDimAmount(.62f);
        w.setGravity(Gravity.BOTTOM);
        LinearLayout pad = ui.box(false);
        pad.setPadding(ui.dp(10), ui.dp(12), ui.dp(10), ui.dp(12));
        LinearLayout content = ui.box(false);
        content.setBackground(ui.surface(SHEET, 29));
        content.setPadding(ui.dp(18), ui.dp(13), ui.dp(18), ui.dp(20));
        LinearLayout top = ui.box(true);
        top.addView(ui.text(title, 20, LIGHT, 800), ui.weight());
        top.addView(ui.tool(CLOSE, "Закрыть", MUTED, this::close));
        content.addView(top);
        content.addView(ui.space(1, 10));
        ScrollView sv = new ScrollView(this);
        sv.addView(content);
        pad.addView(sv);
        sheet.setContentView(pad);
        sheet.show();
        w.setLayout(-1, -2);
        return content;
    }

    void addSheet() {
        if (locked()) return;
        LinearLayout content = panel("Добавить сервер");
        content.addView(
                ui.row(
                        ui.tile(CLIP, MINT),
                        "Вставить из буфера",
                        "Ссылка или список серверов",
                        null,
                        () -> {
                            ClipData clip =
                                    getSystemService(ClipboardManager.class).getPrimaryClip();
                            if (clip == null
                                    || clip.getItemCount() == 0
                                    || clip.getItemAt(0).getText() == null) {
                                toast("Скопируйте ссылку");
                                return;
                            }
                            submit(clip.getItemAt(0).getText().toString().trim());
                        }));
        content.addView(ui.space(1, 12));
        EditText field = input("https://…  /  vless://…", LINK);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        content.addView(field);
        content.addView(ui.space(1, 10));
        content.addView(
                ui.text(
                        "Поддерживаются HTTPS-подписки, VLESS, VMess, Trojan, Hysteria 2,"
                                + " Shadowsocks и TUIC.",
                        13,
                        MUTED,
                        550));
        content.addView(ui.space(1, 16));
        content.addView(
                ui.button(0, "Добавить", true, () -> submit(field.getText().toString().trim())));
    }

    EditText input(String hint, int icon) {
        EditText e = new EditText(this);
        e.setSingleLine();
        e.setTextColor(LIGHT);
        e.setHintTextColor(MUTED);
        e.setTextSize(15);
        e.setBackground(ui.surface(INSET, 16));
        e.setHint(hint);
        e.setGravity(Gravity.CENTER_VERTICAL);
        e.setCompoundDrawablesWithIntrinsicBounds(ui.new Glyph(icon, MUTED, 18), null, null, null);
        e.setCompoundDrawablePadding(ui.dp(10));
        e.setPadding(ui.dp(14), ui.dp(10), ui.dp(14), ui.dp(10));
        e.setMinimumHeight(ui.dp(50));
        return e;
    }

    void submit(String raw) {
        if (raw.isEmpty()) {
            toast("Введите ссылку");
            return;
        }
        if (raw.regionMatches(true, 0, "http://", 0, 7)) {
            toast("Для подписки нужна защищённая ссылка HTTPS");
            return;
        }
        if (raw.regionMatches(true, 0, "https://", 0, 8)) {
            LinearLayout content = panel("Добавить подписку?");
            content.addView(
                    ui.text(
                            "При обновлении провайдер получит идентификатор установки (HWID),"
                                    + " модель и версию Android. При запуске обновляются подписки"
                                    + " старше часа.",
                            15,
                            ICE,
                            550));
            content.addView(ui.space(1, 16));
            content.addView(
                    ui.button(
                            0,
                            "Добавить подписку",
                            true,
                            () -> {
                                close();
                                fetch(Collections.singletonList(raw));
                            }));
        } else {
            close();
            fetch(Collections.singletonList(raw));
        }
    }

    void search(EditText field, java.util.function.Consumer<String> filter) {
        field.addTextChangedListener(
                new TextWatcher() {
                    public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

                    public void onTextChanged(CharSequence s, int a, int b, int c) {
                        filter.accept(s.toString().toLowerCase(Locale.ROOT).trim());
                    }

                    public void afterTextChanged(Editable s) {}
                });
    }

    void connect() {
        if (Tunnel.busy) {
            startService(new Intent(this, Tunnel.class).setAction("stop"));
            return;
        }
        if (Profiles.current(db) == null) {
            addSheet();
            return;
        }
        if (locked()) return;
        JSONObject tls = Profiles.current(db).optJSONObject("outbound").optJSONObject("tls");
        if (tls != null && tls.optBoolean("insecure")) {
            LinearLayout content = panel("Проверка TLS отключена");
            content.addView(
                    ui.text(
                            "В этом профиле отключена проверка сертификата сервера. При подмене"
                                + " сервера данные могут попасть к посторонним.",
                            15,
                            WARN,
                            650));
            content.addView(ui.space(1, 16));
            content.addView(ui.button(0, "Отмена", true, this::close));
            content.addView(ui.space(1, 10));
            content.addView(
                    ui.button(
                            0,
                            "Всё равно подключить",
                            false,
                            () -> {
                                close();
                                prepareVpn();
                            }));
            return;
        }
        prepareVpn();
    }

    void prepareVpn() {
        Intent request = VpnService.prepare(this);
        if (request != null) startActivityForResult(request, 42);
        else start();
    }

    void start() {
        startForegroundService(new Intent(this, Tunnel.class));
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != 0)
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 8);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == 42 && result == RESULT_OK) start();
        else if (request == 42) toast("Подключение отменено");
    }

    private final class ServerAdapter extends BaseAdapter {
        final ArrayList<JSONObject> rows = new ArrayList<>();
        final Map<JSONObject, Integer> manual = new IdentityHashMap<>();
        JSONObject selected;

        public int getCount() {
            return rows.size();
        }

        public JSONObject getItem(int i) {
            return rows.get(i);
        }

        public long getItemId(int i) {
            return i;
        }

        public View getView(int i, View recycled, ViewGroup parent) {
            JSONObject node = getItem(i);
            boolean current = node == selected;
            String id = node.optString("id");
            LinearLayout end = ui.box(true);
            Integer ms = times.get(id);
            if (ms != null) end.addView(ui.text(ms + " мс", 13, ms < 110 ? MINT : ICE, 650));
            if (current) {
                end.addView(ui.space(8, 1));
                end.addView(ui.icon(CHECK, 20, MINT));
            }
            Integer index = manual.get(node);
            if (index != null) end.addView(removeButton(index, name(node)));
            LinearLayout row =
                    ui.row(
                            flag(node),
                            name(node),
                            protocol(node),
                            end,
                            () -> {
                                if (current) {
                                    page(0);
                                    return;
                                }
                                if (!locked()) {
                                    change("id", id);
                                    page(0);
                                }
                            });
            if (current) row.setBackground(ui.surface(SELECTED, 22));
            FrameLayout frame =
                    recycled instanceof FrameLayout
                            ? (FrameLayout) recycled
                            : new FrameLayout(Main.this);
            frame.removeAllViews();
            int edge = body.getPaddingLeft();
            frame.setPadding(edge, 0, edge, ui.dp(8));
            frame.addView(row);
            return frame;
        }
    }

    private View removeButton(int index, String title) {
        return ui.tool(
                TRASH,
                "Удалить " + title,
                MUTED,
                () -> {
                    if (locked()) return;
                    LinearLayout confirm = panel("Удалить профиль?");
                    confirm.addView(ui.text(title, 15, ICE, 650));
                    confirm.addView(ui.space(1, 16));
                    confirm.addView(
                            ui.button(
                                    0,
                                    "Удалить с телефона",
                                    true,
                                    () -> {
                                        close();
                                        JSONArray feeds = db.optJSONArray("feeds");
                                        feeds.remove(index);
                                        change("feeds", feeds);
                                    }));
                });
    }

    void servers() {
        JSONArray feeds = db.optJSONArray("feeds");
        LinearLayout caption = ui.box(true);
        caption.addView(ui.text("Серверы", 25, LIGHT, 800), ui.weight());
        if (loading) caption.addView(ui.text("Подождите…", 13, ICE, 650));
        else
            for (int i = 0; i < feeds.length(); i++) {
                if (feeds.optJSONObject(i).has("url")) {
                    caption.addView(
                            ui.tool(
                                    REFRESH,
                                    "Обновить подписки",
                                    ICE,
                                    () -> {
                                        if (!locked()) refresh(false);
                                    }));
                    break;
                }
            }
        add(caption);
        if (feeds.length() == 0) {
            LinearLayout empty = ui.box(false);
            empty.setGravity(Gravity.CENTER_HORIZONTAL);
            empty.setBackground(ui.surface(CARD, 25));
            empty.setPadding(ui.dp(24), ui.dp(32), ui.dp(24), ui.dp(24));
            empty.addView(ui.tile(SERVERS, MINT));
            empty.addView(ui.space(1, 14));
            empty.addView(ui.text("Добавьте первый сервер", 19, LIGHT, 800));
            empty.addView(ui.space(1, 8));
            TextView desc =
                    ui.text(
                            "Скопируйте ссылку на сервер или подписку у вашего провайдера.",
                            14,
                            MUTED,
                            550);
            desc.setGravity(Gravity.CENTER);
            empty.addView(desc);
            empty.addView(ui.space(1, 25));
            empty.addView(ui.button(0, "Добавить сервер", true, this::addSheet));
            add(empty);
            return;
        }
        for (int i = 0; i < feeds.length(); i++) {
            int index = i;
            JSONObject feed = feeds.optJSONObject(i);
            JSONArray nodes = feed.optJSONArray("nodes");
            if (!feed.has("url") && nodes.length() == 1) {
                adapter.manual.put(nodes.optJSONObject(0), i);
                continue;
            }
            LinearLayout card = ui.box(false);
            card.setBackground(ui.surface(CARD, 22));
            LinearLayout row = ui.box(true);
            row.setPadding(ui.dp(14), ui.dp(10), ui.dp(6), ui.dp(10));
            row.addView(ui.tile(feed.has("url") ? LINK : CLIP, ICE));
            row.addView(ui.space(12, 1));
            String date =
                    android.text.format.DateFormat.format("dd.MM   HH:mm", feed.optLong("time"))
                            .toString();
            row.addView(
                    ui.pair(
                            feed.has("url") ? feed.optString("name") : "Ручной импорт",
                            "Серверов: " + feed.optJSONArray("nodes").length() + "   ·   " + date),
                    ui.weight());
            row.addView(removeButton(index, feed.optString("name")));
            card.addView(row);
            String details = feed.optString("info");
            if (!details.isEmpty()) {
                TextView desc = ui.text(details, 13, ICE, 550);
                desc.setPadding(ui.dp(16), ui.dp(3), ui.dp(14), ui.dp(16));
                desc.setMaxLines(3);
                desc.setEllipsize(TextUtils.TruncateAt.END);
                desc.setOnClickListener(
                        v -> {
                            desc.setMaxLines(desc.getMaxLines() == 3 ? Integer.MAX_VALUE : 3);
                        });
                card.addView(desc);
            }
            if (feed.has("meta")) providerDetails(card, feed.optJSONObject("meta"));
            add(card);
        }
        ArrayList<JSONObject> all = Profiles.nodes(db);
        adapter.selected = Profiles.current(db);
        all.sort(
                Comparator.comparingInt(
                        n -> times.getOrDefault(n.optString("id"), Integer.MAX_VALUE)));
        add(
                ui.row(
                        ui.tile(BOLT, MINT),
                        "Автовыбор",
                        "По задержке TCP",
                        ui.icon(ARROW, 18, MUTED),
                        this::ping));
        EditText query = input("Название или протокол", SEARCH);
        query.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        add(query);
        TextView none = ui.text("Серверы не найдены", 14, MUTED, 600);
        add(none);
        java.util.function.Consumer<String> filter =
                q -> {
                    adapter.rows.clear();
                    String[] words = q.split("\\s+");
                    outer:
                    for (JSONObject n : all) {
                        String haystack =
                                (n.optString("name")
                                                + " "
                                                + protocol(n)
                                                + " "
                                                + n.optString("protocol"))
                                        .toLowerCase(Locale.ROOT);
                        for (String part : words) if (!haystack.contains(part)) continue outer;
                        adapter.rows.add(n);
                    }
                    none.setVisibility(adapter.rows.isEmpty() ? View.VISIBLE : View.GONE);
                    adapter.notifyDataSetChanged();
                };
        search(query, filter);
        filter.accept("");
    }

    void providerDetails(LinearLayout card, JSONObject meta) {
        String usage = "";
        if (!meta.isNull("used"))
            usage = android.text.format.Formatter.formatFileSize(this, meta.optLong("used"));
        if (meta.optLong("total") > 0)
            usage +=
                    (usage.isEmpty() ? "Лимит: " : " / ")
                            + android.text.format.Formatter.formatFileSize(
                                    this, meta.optLong("total"));
        if (meta.optLong("expire") > 0)
            usage +=
                    (usage.isEmpty() ? "" : "   ·   ")
                            + "до "
                            + android.text.format.DateFormat.format(
                                    "dd.MM.yyyy", meta.optLong("expire") * 1000);
        if (!usage.isEmpty()) {
            TextView quota = ui.text(usage, 13, ICE, 650);
            quota.setPadding(ui.dp(16), 0, ui.dp(16), ui.dp(10));
            card.addView(quota);
        }
        LinearLayout links = ui.box(true);
        for (String k : new String[] {"support", "website"}) {
            if (meta.isNull(k)) continue;
            android.net.Uri u = android.net.Uri.parse(meta.optString(k));
            if (!"https".equals(u.getScheme()) || u.getHost() == null) continue;
            links.addView(
                    ui.button(
                            0,
                            k.equals("support") ? "Поддержка" : "Сайт",
                            false,
                            () -> {
                                LinearLayout confirm = panel("Открыть ссылку?");
                                confirm.addView(ui.text(u.getHost(), 14, ICE, 600));
                                confirm.addView(ui.space(1, 12));
                                confirm.addView(
                                        ui.button(
                                                0,
                                                "Перейти",
                                                true,
                                                () -> {
                                                    close();
                                                    try {
                                                        startActivity(
                                                                new Intent(Intent.ACTION_VIEW, u)
                                                                        .addCategory(
                                                                                Intent
                                                                                        .CATEGORY_BROWSABLE));
                                                    } catch (ActivityNotFoundException e) {
                                                        toast("Нет приложения для открытия ссылки");
                                                    }
                                                }));
                            }),
                    ui.weight());
        }
        if (links.getChildCount() > 0) card.addView(links);
    }

    void measureOne(JSONObject n) {
        if (n == null) {
            addSheet();
            return;
        }
        if (testing || locked()) return;
        testing = true;
        io.execute(
                () -> {
                    measure(n);
                    runOnUiThread(
                            () -> {
                                testing = false;
                                if (!times.containsKey(n.optString("id")))
                                    toast("TCP-проверка недоступна для этого сервера");
                                if (dashboard != null) dashboard.update();
                            });
                });
    }

    private void measure(JSONObject n) {
        String id = n.optString("id");
        times.remove(id);
        String proto = n.optString("protocol");
        if (proto.equals("hysteria2") || proto.equals("tuic")) return;
        try (Socket s = new Socket()) {
            long t = SystemClock.elapsedRealtime();
            s.connect(new InetSocketAddress(n.optString("host"), n.optInt("port")), 1800);
            times.put(id, Math.max(1, (int) (SystemClock.elapsedRealtime() - t)));
        } catch (Exception ignored) {
        }
    }

    void refresh(boolean auto) {
        if (Tunnel.busy || loading) return;
        List<String> urls = new ArrayList<>();
        JSONArray feeds = db.optJSONArray("feeds");
        for (int i = 0; i < feeds.length(); i++) {
            JSONObject f = feeds.optJSONObject(i);
            if (f.has("url")
                    && (!auto || System.currentTimeMillis() - f.optLong("time") >= 3600000))
                urls.add(f.optString("url"));
        }
        if (!urls.isEmpty()) fetch(urls);
        else if (!auto) toast("Нет URL-подписок");
    }

    void fetch(List<String> urls) {
        if (locked()) return;
        loading = true;
        show();
        io.execute(
                () -> {
                    List<JSONObject> updates = new ArrayList<>();
                    List<String> errors = new ArrayList<>();
                    for (String raw : urls) {
                        if (Thread.currentThread().isInterrupted()) return;
                        try {
                            updates.add(profiles.importFeed(raw));
                        } catch (Profiles.ImportError ex) {
                            errors.add(ex.getMessage());
                        } catch (Exception ignored) {
                            errors.add(
                                    "Не удалось загрузить данные. Проверьте ссылку и подключение.");
                        }
                    }
                    runOnUiThread(
                            () -> {
                                if (isDestroyed()) return;
                                loading = false;
                                JSONArray feeds = db.optJSONArray("feeds");
                                for (JSONObject update : updates) {
                                    int pos = feeds.length();
                                    for (int i = 0; i < feeds.length(); i++) {
                                        JSONObject f = feeds.optJSONObject(i);
                                        if (!update.has("url")
                                                && !f.has("url")
                                                && f.optJSONArray("nodes")
                                                        .toString()
                                                        .equals(
                                                                update.optJSONArray("nodes")
                                                                        .toString())) pos = i;
                                        if (update.has("url")
                                                && update.optString("url")
                                                        .equals(f.optString("url"))) pos = i;
                                    }
                                    if (update.optBoolean("incomplete")) {
                                        if (pos < feeds.length()) {
                                            errors.add(
                                                    "Группы недоступны. Сохранена предыдущая"
                                                        + " подписка.");
                                            continue;
                                        }
                                        errors.add(
                                                "Добавлены отдельные серверы. Для загрузки групп"
                                                    + " обновите подписку.");
                                    }
                                    try {
                                        feeds.put(pos, update);
                                    } catch (JSONException ignored) {
                                    }
                                }
                                if (!errors.isEmpty()) toast(errors.get(0));
                                else toast("Профили обновлены");
                                if (feeds.length() > 0)
                                    try {
                                        db.put("id", Profiles.current(db).optString("id"));
                                    } catch (JSONException ignored) {
                                    }
                                change("feeds", feeds);
                            });
                });
    }

    void ping() {
        if (locked()) return;
        loading = true;
        times.clear();
        show();
        List<JSONObject> all = Profiles.nodes(db);
        io.execute(
                () -> {
                    ExecutorService pool = Executors.newFixedThreadPool(12);
                    for (JSONObject n : all) pool.execute(() -> measure(n));
                    pool.shutdown();
                    try {
                        pool.awaitTermination(25, TimeUnit.SECONDS);
                    } catch (InterruptedException ignored) {
                    }
                    pool.shutdownNow();
                    runOnUiThread(
                            () -> {
                                if (isDestroyed()) return;
                                loading = false;
                                if (times.isEmpty()) {
                                    toast("Нет доступных TCP-серверов");
                                    show();
                                } else {
                                    change(
                                            "id",
                                            Collections.min(
                                                            times.entrySet(),
                                                            Map.Entry.comparingByValue())
                                                    .getKey());
                                    page(0);
                                }
                            });
                });
    }

    void settings() {
        add(ui.text("Настройки", 25, LIGHT, 800));
        hint("Маршрутизация");
        add(
                ui.row(
                        ui.tile(ROUTE, ICE),
                        route(),
                        "Режим подключения",
                        ui.icon(ARROW, 18, MUTED),
                        this::routes));
        add(
                ui.row(
                        ui.tile(APPS, ICE),
                        split(),
                        splitDetail(),
                        ui.icon(ARROW, 18, MUTED),
                        this::apps));
        hint("Приложение");
        add(
                ui.row(
                        ui.tile(LOG, ICE),
                        "Журнал",
                        "События текущего запуска",
                        ui.icon(ARROW, 18, MUTED),
                        this::logs));
        add(
                ui.row(
                        ui.tile(INFO, ICE),
                        "О RestVPN",
                        "Версия 0.3.0   ·   Android",
                        ui.icon(ARROW, 18, MUTED),
                        this::about));
        hint(
                "При остановке VPN трафик может идти напрямую. Чтобы изменить маршрут, сначала"
                        + " отключите VPN.");
    }

    void logs() {
        LinearLayout l = panel("Журнал");
        logView = ui.text(Tunnel.events(), 13, ICE, 550);
        logView.setTypeface(Typeface.MONOSPACE);
        l.addView(
                ui.button(
                        0,
                        "Очистить",
                        false,
                        () -> {
                            Tunnel.clearEvents();
                            logView.setText(Tunnel.events());
                        }));
        l.addView(ui.space(1, 14));
        l.addView(logView);
    }

    void about() {
        LinearLayout l = panel("RestVPN 0.3.0");
        l.addView(ui.text("sing-box 1.14.11  ·  HEV Socks5 Tunnel", 15, LIGHT, 700));
        l.addView(ui.space(1, 12));
        l.addView(
                ui.text(
                        "Профили зашифрованы на устройстве. Идентификатор установки передаётся при"
                            + " обновлении HTTPS-подписок.\n\n"
                            + "Кнопка «Узнать IP» проверяет выходной адрес через api64.ipify.org"
                            + " внутри VPN. Задержка при подключении учитывает весь HTTPS-запрос. В"
                            + " отключённом состоянии измеряется время TCP-подключения к"
                            + " серверу.\n\n"
                            + "Зелёный индикатор показывает работу локального туннеля. Для проверки"
                            + " внешнего доступа нажмите на IP.",
                        14,
                        ICE,
                        550));
        l.addView(ui.space(1, 16));
        l.addView(
                ui.button(
                        0,
                        "Лицензии",
                        false,
                        () -> {
                            LinearLayout content = panel("Лицензии");
                            try {
                                for (String f : getAssets().list("licenses")) {
                                    content.addView(ui.text(f, 15, LIGHT, 750));
                                    content.addView(
                                            ui.text(
                                                    Profiles.read(
                                                            getAssets().open("licenses/" + f),
                                                            262144),
                                                    12,
                                                    MUTED,
                                                    550));
                                    content.addView(ui.space(1, 14));
                                }
                            } catch (java.io.IOException e) {
                                toast("Не удалось открыть лицензии");
                            }
                        }));
    }

    View choice(int icon, String title, String desc, boolean enabled, Runnable r) {
        LinearLayout row =
                ui.row(
                        ui.tile(icon, enabled ? MINT : ICE),
                        title,
                        desc,
                        ui.icon(enabled ? CHECK : ARROW, 19, enabled ? MINT : MUTED),
                        r);
        if (enabled) row.setBackground(ui.surface(SELECTED, 20));
        return row;
    }

    void routes() {
        if (locked()) return;
        LinearLayout l = panel("Маршрутизация");
        boolean smart = db.optBoolean("smart");
        l.addView(
                choice(
                        GLOBE,
                        "Весь трафик",
                        "Через VPN",
                        !smart,
                        () -> {
                            close();
                            change("smart", false);
                        }));
        l.addView(ui.space(1, 10));
        l.addView(
                choice(
                        ROUTE,
                        "Умный обход",
                        "Домены и IP РФ напрямую",
                        smart,
                        () -> {
                            close();
                            change("smart", true);
                        }));
        l.addView(ui.space(1, 14));
        l.addView(
                ui.text(
                        "Локальная сеть доступна напрямую в обоих режимах. Правила применяются к"
                                + " приложениям, выбранным для VPN.",
                        13,
                        MUTED,
                        550));
    }

    void apps() {
        if (locked()) return;
        LinearLayout l = panel("Раздельное туннелирование");
        int mode = db.optInt("split");
        l.addView(
                choice(
                        APPS,
                        "Все приложения",
                        "Без исключений",
                        mode == 0,
                        () -> {
                            close();
                            change("split", 0);
                        }));
        l.addView(ui.space(1, 10));
        l.addView(
                choice(
                        ROUTE,
                        "В обход VPN",
                        "Выбранные идут напрямую",
                        mode == 1,
                        () -> chooseApps(1)));
        l.addView(ui.space(1, 10));
        l.addView(
                choice(
                        SHIELD,
                        "Только в VPN",
                        "Остальные идут напрямую",
                        mode == 2,
                        () -> chooseApps(2)));
    }

    void chooseApps(int mode) {
        PackageManager pm = getPackageManager();
        Map<String, String> labels = new HashMap<>();
        for (ResolveInfo info :
                pm.queryIntentActivities(
                        new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)) {
            String name = info.activityInfo.packageName;
            if (!name.equals(getPackageName())) labels.put(name, info.loadLabel(pm).toString());
        }
        Set<String> selected = new LinkedHashSet<>();
        JSONArray saved = db.optJSONArray("apps");
        for (int j = 0; saved != null && j < saved.length(); j++)
            if (labels.containsKey(saved.optString(j))) selected.add(saved.optString(j));
        ArrayList<String> ids = new ArrayList<>(labels.keySet());
        ids.sort(
                Comparator.comparing((String k) -> !selected.contains(k))
                        .thenComparing(labels::get));
        LinearLayout l = panel(mode == 1 ? "Идут напрямую" : "Используют VPN");
        EditText query = input("Найти приложение", SEARCH);
        l.addView(query);
        l.addView(ui.space(1, 12));
        ListView list = new ListView(this);
        list.setSelector(new ColorDrawable(Color.TRANSPARENT));
        list.setDivider(null);
        int height = getResources().getDisplayMetrics().heightPixels;
        l.addView(list, -1, Math.min(ui.dp(360), (int) (height * .41)));
        l.addView(ui.space(1, 12));
        TextView save =
                ui.button(
                        0,
                        "Сохранить  ·  " + selected.size(),
                        true,
                        () -> {
                            if (selected.isEmpty()) {
                                toast("Выберите хотя бы одно приложение");
                                return;
                            }
                            try {
                                db.put("apps", new JSONArray(selected));
                            } catch (JSONException ignored) {
                            }
                            close();
                            change("split", mode);
                        });
        l.addView(save);
        ArrayList<String> filtered = new ArrayList<>(ids);
        BaseAdapter rows =
                new BaseAdapter() {
                    public int getCount() {
                        return filtered.size();
                    }

                    public String getItem(int i) {
                        return filtered.get(i);
                    }

                    public long getItemId(int i) {
                        return i;
                    }

                    public View getView(int i, View unused, ViewGroup p) {
                        String pkg = getItem(i);
                        boolean on = selected.contains(pkg);
                        ImageView icon = new ImageView(Main.this);
                        icon.setLayoutParams(new LinearLayout.LayoutParams(ui.dp(32), ui.dp(32)));
                        try {
                            icon.setImageDrawable(pm.getApplicationIcon(pkg));
                        } catch (PackageManager.NameNotFoundException ignored) {
                        }
                        LinearLayout row =
                                ui.row(
                                        icon,
                                        labels.get(pkg),
                                        pkg,
                                        on ? ui.icon(CHECK, 20, MINT) : null,
                                        null);
                        row.setBackground(on ? ui.surface(SELECTED, 16) : null);
                        return row;
                    }
                };
        list.setAdapter(rows);
        list.setOnTouchListener(
                (v, e) -> {
                    v.getParent().requestDisallowInterceptTouchEvent(true);
                    return false;
                });
        list.setOnItemClickListener(
                (v, row, i, id) -> {
                    String pkg = filtered.get(i);
                    if (!selected.remove(pkg)) selected.add(pkg);
                    save.setText("Сохранить  ·  " + selected.size());
                    rows.notifyDataSetChanged();
                });
        search(
                query,
                q -> {
                    filtered.clear();
                    for (String pkg : ids)
                        if ((labels.get(pkg) + " " + pkg).toLowerCase(Locale.ROOT).contains(q))
                            filtered.add(pkg);
                    rows.notifyDataSetChanged();
                });
    }
}
