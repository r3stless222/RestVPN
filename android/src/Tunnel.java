package app.restvpn;

import static java.nio.charset.StandardCharsets.UTF_8;

import android.app.*;
import android.content.*;
import android.net.VpnService;
import android.os.ParcelFileDescriptor;

import hev.htproxy.TProxyService;

import org.json.*;

import java.io.*;
import java.net.*;
import java.nio.file.Files;
import java.util.*;
import java.util.concurrent.*;

public final class Tunnel extends VpnService {
    static volatile boolean busy, active;
    static volatile Session session;
    static volatile String status = "Отключено";
    private static final ArrayDeque<String> history = new ArrayDeque<>();

    static synchronized void event(String msg) {
        if (history.size() == 64) history.removeFirst();
        history.addLast(
                new java.text.SimpleDateFormat("HH:mm:ss", Locale.ROOT).format(new Date())
                        + "  "
                        + msg);
    }

    static synchronized String events() {
        return history.isEmpty() ? "Пока нет событий" : String.join("\n\n", history);
    }

    static synchronized void clearEvents() {
        history.clear();
    }

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private volatile boolean stop;
    private Process core;
    private ParcelFileDescriptor tun;
    private File config;

    static long[] stats() {
        return active ? TProxyService.TProxyGetStats() : new long[4];
    }

    private Notification notification(String title) {
        PendingIntent open =
                PendingIntent.getActivity(
                        this, 0, new Intent(this, Main.class), PendingIntent.FLAG_IMMUTABLE);
        PendingIntent end =
                PendingIntent.getService(
                        this,
                        1,
                        new Intent(this, Tunnel.class).setAction("stop"),
                        PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this, "vpn")
                .setSmallIcon(R.drawable.icon)
                .setContentTitle("RestVPN")
                .setContentText(title)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .addAction(new Notification.Action.Builder(null, "Отключить", end).build())
                .build();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || "stop".equals(intent.getAction())) {
            stop = true;
            if (busy) status = "Отключение…";
            if (!busy) stopSelf();
            return START_NOT_STICKY;
        }
        if (busy) return START_NOT_STICKY;
        getSystemService(NotificationManager.class)
                .createNotificationChannel(
                        new NotificationChannel("vpn", "VPN", NotificationManager.IMPORTANCE_LOW));
        stop = false;
        status = "Подключение…";
        event("Запуск VPN");
        try {
            startForeground(1, notification(status));
        } catch (SecurityException e) {
            status = "Проверьте разрешение на VPN";
            event(status);
            stopSelf();
            return START_NOT_STICKY;
        }
        busy = true;
        worker.execute(this::runTunnel);
        return START_NOT_STICKY;
    }

    @Override
    public void onRevoke() {
        stop = true;
    }

    @Override
    public void onDestroy() {
        stop = true;
        worker.shutdown();
        super.onDestroy();
    }

    private Builder builder(JSONObject db) throws Exception {
        Builder b =
                new Builder()
                        .setSession("RestVPN")
                        .setMtu(1400)
                        .setMetered(false)
                        .addAddress("172.22.0.1", 30)
                        .addAddress("fd11:22::1", 126)
                        .addRoute("0.0.0.0", 0)
                        .addRoute("::", 0)
                        .addDnsServer("172.22.0.2");
        // The core runs under this app's UID. Never route it back into our TUN.
        int mode = db.optInt("split");
        if (mode != 2) b.addDisallowedApplication(getPackageName());
        if (mode != 0) {
            JSONArray apps = db.getJSONArray("apps");
            int count = 0;
            for (int i = 0; i < apps.length(); i++) {
                String pkg = apps.getString(i);
                if (getPackageName().equals(pkg)) continue;
                try {
                    if (mode == 2) b.addAllowedApplication(pkg);
                    else b.addDisallowedApplication(pkg);
                    count++;
                } catch (android.content.pm.PackageManager.NameNotFoundException ignored) {
                }
            }
            if (count == 0) throw new IOException();
        }
        return b;
    }

    private static JSONObject obj(String template) throws JSONException {
        return new JSONObject(template);
    }

    private JSONObject build(JSONObject node, boolean smart, int port, String pass)
            throws Exception {
        JSONObject root =
                obj(
                        "{log:{level:'warn'},dns:{servers:[{type:'https',tag:'bootstrap',server:'77.88.8.8',tls:{enabled:true,server_name:'common.dot.dns.yandex.net'}},{type:'https',tag:'remote',server:'1.1.1.1',detour:'proxy'}],final:'remote'},route:{default_domain_resolver:'remote',final:'proxy'}}");
        JSONObject inbound = obj("{type:'socks',listen:'127.0.0.1'}").put("listen_port", port);
        inbound.put("users", new JSONArray().put(obj("{username:'rest'}").put("password", pass)));
        root.put("inbounds", new JSONArray().put(inbound));
        JSONArray out =
                new JSONArray()
                        .put(obj("{type:'direct',tag:'direct',domain_resolver:'bootstrap'}"));
        JSONArray group = node.optJSONArray("members");
        if (group == null || group.length() == 0) {
            out.put(node.getJSONObject("outbound").put("domain_resolver", "bootstrap"));
        } else {
            JSONArray tags = new JSONArray();
            for (int i = 0; i < group.length(); i++) {
                tags.put("node" + i);
                out.put(
                        group.getJSONObject(i)
                                .getJSONObject("outbound")
                                .put("tag", "node" + i)
                                .put("domain_resolver", "bootstrap"));
            }
            out.put(
                    obj("{type:'urltest',tag:'proxy',url:'https://www.gstatic.com/generate_204',interval:'3m'}")
                            .put("outbounds", tags));
        }
        root.put("outbounds", out);
        JSONObject route = root.getJSONObject("route");
        JSONArray rules =
                new JSONArray()
                        .put(obj("{port:53,action:'hijack-dns'}"))
                        .put(obj("{domain:['api64.ipify.org'],action:'route',outbound:'proxy'}"))
                        .put(obj("{action:'sniff'}"))
                        .put(obj("{ip_is_private:true,action:'route',outbound:'direct'}"));
        if (smart) {
            JSONArray sets = new JSONArray();
            for (String tag : new String[] {"geoip-ru", "geosite-category-ru"}) {
                File f = new File(getFilesDir(), tag + ".srs");
                try (InputStream in = getAssets().open(f.getName())) {
                    Files.copy(in, f.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                }
                sets.put(
                        obj("{type:'local',format:'binary'}")
                                .put("tag", tag)
                                .put("path", f.getAbsolutePath()));
            }
            route.put("rule_set", sets);
            JSONArray dns = new JSONArray();
            for (String match :
                    new String[] {
                        "{domain_suffix:['ru','su','xn--p1ai','xn--p1acf','xn--80adxhks','moscow']}",
                        "{rule_set:'geosite-category-ru'}"
                    }) {
                dns.put(obj(match).put("action", "route").put("server", "bootstrap"));
                rules.put(obj(match).put("action", "route").put("outbound", "direct"));
            }
            root.getJSONObject("dns").put("rules", dns);
            rules.put(obj("{action:'resolve',server:'remote'}"))
                    .put(obj("{rule_set:'geoip-ru',action:'route',outbound:'direct'}"));
        }
        route.put("rules", rules);
        return root;
    }

    private void startCore(JSONObject cfg, int port) throws Exception {
        String binary = getApplicationInfo().nativeLibraryDir + "/libboxexec.so";
        core =
                new ProcessBuilder(binary, "run", "-c", "stdin")
                        .directory(getFilesDir())
                        .redirectErrorStream(true)
                        .start();
        Process p = core;
        new Thread(
                        () -> {
                            // Never send raw provider data or browsing destinations to logcat.
                            try (InputStream s = p.getInputStream()) {
                                byte[] buf = new byte[4096];
                                while (s.read(buf) != -1) {}
                            } catch (IOException ignored) {
                            }
                        })
                .start();
        try (OutputStream stream = p.getOutputStream()) {
            stream.write(cfg.toString().getBytes(UTF_8));
        }
        for (int i = 0; i < 120 && !stop && p.isAlive(); i++) {
            try (Socket test = new Socket("127.0.0.1", port)) {
                test.setSoTimeout(500);
                test.getOutputStream().write(new byte[] {5, 1, 2});
                InputStream r = test.getInputStream();
                if (r.read() == 5 && r.read() == 2) return;
            } catch (IOException ignored) {
            }
            Thread.sleep(60);
        }
        throw new IOException();
    }

    private void runTunnel() {
        String failure = "Ошибка чтения профиля";
        boolean started = false;
        try {
            JSONObject db = new Profiles(this).load();
            JSONObject node = Profiles.current(db);
            failure = "Проверьте выбранные приложения";
            Builder b = builder(db);
            int port;
            try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
                port = s.getLocalPort();
            }
            String pass = UUID.randomUUID().toString();
            failure = "Не удалось запустить sing-box";
            JSONObject cfg = build(node, db.optBoolean("smart"), port, pass);
            startCore(cfg, port);
            event("sing-box готов · " + (db.optBoolean("smart") ? "умный обход" : "весь трафик"));
            if (stop) return;
            failure = "Нет разрешения на VPN";
            tun = b.establish();
            if (tun == null) throw new IOException();
            failure = "Ошибка сетевого адаптера";
            config = new File(getCacheDir(), "tunnel.yml");
            String yaml =
                    "tunnel:\n"
                            + "  mtu: 1400\n"
                            + "  ipv4: 172.22.0.1\n"
                            + "  ipv6: 'fd11:22::1'\n"
                            + "socks5:\n"
                            + "  address: 127.0.0.1\n"
                            + "  port: "
                            + port
                            + "\n  udp: udp\n  username: rest\n  password: '"
                            + pass
                            + "'\n";
            Files.write(config.toPath(), yaml.getBytes(UTF_8));
            started = TProxyService.TProxyStartService(config.getPath(), tun.getFd());
            Thread.sleep(200);
            if (!started || !TProxyService.TProxyIsRunning()) throw new IOException();
            if (stop) return;
            active = true;
            session = new Session(port, pass);
            status = "Туннель активен";
            event(status);
            getSystemService(NotificationManager.class).notify(1, notification(status));
            int retries = 0;
            failure = "Соединение прервано";
            long stableSince = android.os.SystemClock.elapsedRealtime();
            while (!stop && TProxyService.TProxyIsRunning()) {
                if (!core.isAlive()) {
                    if (android.os.SystemClock.elapsedRealtime() - stableSince > 60000) retries = 0;
                    if (++retries > 3) break;
                    status = "Восстановление…";
                    event("Перезапуск sing-box · " + retries + "/3");
                    session.address = "";
                    session.delay = 0;
                    getSystemService(NotificationManager.class).notify(1, notification(status));
                    Thread.sleep(900);
                    if (stop) break;
                    startCore(cfg, port);
                    stableSince = android.os.SystemClock.elapsedRealtime();
                    status = "Туннель активен";
                    event("Ядро восстановлено");
                    getSystemService(NotificationManager.class).notify(1, notification(status));
                }
                Thread.sleep(250);
            }
        } catch (Exception | LinkageError ignored) {
            // Report the stage only. Configuration contains credentials.
        } finally {
            session = null;
            active = false;
            if (started) TProxyService.TProxyStopService();
            if (tun != null)
                try {
                    tun.close();
                } catch (IOException ignored) {
                }
            if (core != null) core.destroyForcibly();
            if (config != null) config.delete();
            status = stop ? "Отключено" : failure;
            event(status);
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
            busy = false;
        }
    }
}
