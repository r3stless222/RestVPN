package app.restvpn;

import static app.restvpn.Glass.*;

import android.content.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.view.*;
import android.widget.*;

import org.json.JSONObject;

final class Dashboard {
    final Main app;
    final Glass ui;
    final Session session;
    final TextView state, time, address, delay, download, upload;
    final Glass.Chart down, up;
    final JSONObject node;

    Dashboard(Main app) {
        this.app = app;
        ui = app.ui;
        session = Tunnel.session;
        node = Profiles.current(app.db);
        boolean live = session != null;
        LinearLayout card = ui.box(false);
        card.setBackground(ui.surface(HERO, 27));
        int margin = ui.dp(ui.compact ? 14 : 18);
        card.setPadding(
                margin, ui.dp(ui.shortScreen ? 11 : 20), margin, ui.dp(ui.shortScreen ? 1 : 4));
        LinearLayout top = ui.box(true);
        LinearLayout status = ui.box(false);
        LinearLayout label = ui.box(true);
        View led = new View(app);
        GradientDrawable light = new GradientDrawable();
        int col = live ? 0xff31edb2 : Tunnel.busy ? WARN : MUTED;
        light.setColor(col);
        light.setShape(GradientDrawable.OVAL);
        light.setStroke(ui.dp(3), live ? 0xff25766e : 0xff405367);
        led.setBackground(light);
        label.addView(led, ui.dp(15), ui.dp(15));
        label.addView(ui.space(7, 1));
        state = ui.single("", 21, LIGHT, 800);
        ui.fit(state, 12, 22);
        label.addView(state, ui.weight());
        status.addView(label, -1, ui.dp(32));
        time = ui.single("", 13, ICE, 650);
        time.setPadding(ui.dp(2), ui.dp(4), 0, 0);
        status.addView(time);
        top.addView(status, ui.weight());
        top.addView(ui.space(6, 1));
        TextView action =
                ui.button(POWER, Tunnel.busy ? "Отключить" : "Подключить", true, app::connect);
        if (ui.compact) action.setPadding(ui.dp(9), ui.dp(8), ui.dp(9), ui.dp(8));
        ui.fit(action, 11, 14);
        top.addView(action, ui.dp(ui.compact ? 118 : 140), ui.dp(48));
        card.addView(top);
        card.addView(ui.space(1, ui.shortScreen ? 10 : 20));
        card.addView(ui.line());
        LinearLayout meta = ui.box(true);
        LinearLayout ip = ui.box(true);
        address = ui.single("", 13, LIGHT, 700);
        address.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        ip.addView(address, ui.weight());
        ip.addView(ui.icon(COPY, 15, MUTED));
        ip.addView(ui.space(14, 1));
        ui.action(ip, this::ip);
        ip.setContentDescription(
                live
                        ? "Проверить или скопировать выходной IP"
                        : "Проверка IP доступна после подключения");
        meta.addView(ip, new LinearLayout.LayoutParams(0, -1, 1));
        meta.addView(ui.line(), ui.dp(1), ui.dp(18));
        delay = ui.single("", 13, ICE, 700);
        delay.setGravity(Gravity.CENTER);
        delay.setCompoundDrawablesWithIntrinsicBounds(
                ui.new Glyph(SIGNAL, MUTED, 18), null, null, null);
        delay.setCompoundDrawablePadding(ui.dp(7));
        delay.setPadding(ui.dp(14), 0, 0, 0);
        delay.setContentDescription("Проверить задержку");
        ui.action(
                delay,
                () -> {
                    if (session != null) session.check();
                    else app.measureOne(node);
                });
        meta.addView(delay, -2, -1);
        card.addView(meta, -1, ui.dp(ui.shortScreen ? 43 : 53));
        app.add(card);
        if (!Tunnel.busy && !Tunnel.status.equals("Отключено"))
            app.add(ui.text(Tunnel.status, 14, WARN, 650));

        download = ui.single("0.0", ui.compact ? 21 : 25, LIGHT, 800);
        upload = ui.single("0.0", ui.compact ? 21 : 25, LIGHT, 800);
        down = ui.new Chart(live ? session.down : new double[2], BLUE);
        up = ui.new Chart(live ? session.up : new double[2], ICE);
        LinearLayout speed = ui.box(true);
        speed.addView(ui.metric(true, download, down), ui.weight());
        speed.addView(ui.space(12, 1));
        speed.addView(ui.metric(false, upload, up), ui.weight());
        app.add(speed);
        app.add(
                ui.row(
                        app.flag(node),
                        node == null ? "Добавить сервер" : Main.name(node),
                        node == null ? "Подписка или ссылка" : Main.protocol(node),
                        ui.icon(node == null ? ADD : ARROW, 19, MUTED),
                        () -> {
                            if (node == null) app.addSheet();
                            else app.page(1);
                        }));
        app.add(
                ui.row(
                        ui.tile(ROUTE, ICE),
                        app.route(),
                        app.db.optBoolean("smart")
                                ? "РФ и локальная сеть напрямую"
                                : "VPN для внешнего трафика",
                        ui.icon(ARROW, 19, MUTED),
                        app::routes));
        app.add(
                ui.row(
                        ui.tile(APPS, ICE),
                        app.split(),
                        app.splitDetail(),
                        ui.icon(ARROW, 19, MUTED),
                        app::apps));
        update();
    }

    void ip() {
        if (session == null) {
            app.toast("Проверка IP доступна после подключения");
            return;
        }
        if (session.address.isEmpty()) {
            session.check();
            update();
            return;
        }
        app.getSystemService(ClipboardManager.class)
                .setPrimaryClip(ClipData.newPlainText("RestVPN IP", session.address));
        app.toast("IP скопирован");
    }

    private static void set(TextView t, String next) {
        if (!next.contentEquals(t.getText())) t.setText(next);
    }

    void update() {
        boolean live = session != null;
        String title = Tunnel.busy ? Tunnel.status : "Отключено";
        if (live && !session.address.isEmpty() && title.equals("Туннель активен"))
            title = "Подключено";
        set(state, title);
        set(
                time,
                live
                        ? session.timer()
                        : Tunnel.busy
                                ? "Подождите…"
                                : node == null ? "Добавьте сервер" : "Готов к запуску");
        set(
                address,
                !live
                        ? "IP  —"
                        : session.probing
                                ? "Проверка…"
                                : session.failed
                                        ? "IP недоступен"
                                        : session.address.isEmpty()
                                                ? "Узнать IP"
                                                : session.address);
        address.setTextColor(live && session.failed ? WARN : LIGHT);
        Integer ms = node == null ? null : app.times.get(node.optString("id"));
        set(
                delay,
                app.testing || (live && session.probing)
                        ? "…"
                        : live && session.delay > 0
                                ? session.delay + " мс"
                                : ms != null ? ms + " мс" : "— мс");
        if (live) {
            session.sample();
            set(download, Glass.speed(session.down[session.down.length - 1]));
            set(upload, Glass.speed(session.up[session.up.length - 1]));
            down.invalidate();
            up.invalidate();
        }
    }
}
