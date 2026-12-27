package app.restvpn;

import static java.nio.charset.StandardCharsets.UTF_8;

import android.content.*;
import android.os.Build;
import android.security.keystore.*;
import android.util.Base64;

import org.json.*;

import java.io.*;
import java.net.*;
import java.security.*;
import java.util.*;

import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import javax.net.ssl.HttpsURLConnection;

final class Profiles {
    static {
        System.loadLibrary("restparser");
    }

    private static native String parse(String raw, String extra, String url, String headers);

    static final class ImportError extends IOException {
        ImportError(String safeMessage) {
            super(safeMessage);
        }
    }

    private final SharedPreferences store;
    private static final String KEY = "restvpn-v1";

    Profiles(Context ctx) {
        store = ctx.getSharedPreferences("private", 0);
    }

    private SecretKey key() throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        if (ks.containsAlias(KEY)) return (SecretKey) ks.getKey(KEY, null);
        KeyGenerator g = KeyGenerator.getInstance("AES", "AndroidKeyStore");
        g.init(
                new KeyGenParameterSpec.Builder(
                                KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                        .setBlockModes("GCM")
                        .setEncryptionPaddings("NoPadding")
                        .build());
        return g.generateKey();
    }

    JSONObject load() throws Exception {
        String data = store.getString("catalog", null);
        if (data == null) return new JSONObject().put("feeds", new JSONArray());
        byte[] all = Base64.decode(data, Base64.NO_WRAP);
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, all, 0, 12));
        return new JSONObject(new String(c.doFinal(all, 12, all.length - 12), UTF_8));
    }

    void save(JSONObject db) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.ENCRYPT_MODE, key());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(c.getIV());
        out.write(c.doFinal(db.toString().getBytes(UTF_8)));
        if (!store.edit()
                .putString("catalog", Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP))
                .commit()) throw new IOException();
    }

    static String read(InputStream stream, int limit) throws IOException {
        try (InputStream in = stream;
                ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[16384];
            for (int n; (n = in.read(buf)) != -1; ) {
                if (out.size() + n > limit) throw new IOException();
                out.write(buf, 0, n);
            }
            return out.toString("UTF-8");
        }
    }

    private String fetch(URL url, JSONObject headers, boolean groups) throws Exception {
        if (!url.getProtocol().equals("https")
                || url.getUserInfo() != null
                || url.getHost().isEmpty()) throw new IOException();
        String id = store.getString("device", null);
        if (id == null) {
            id = UUID.randomUUID().toString().replace("-", "");
            store.edit().putString("device", id).apply();
        }
        for (int i = 0; i < 4; i++) {
            HttpsURLConnection c = (HttpsURLConnection) url.openConnection();
            try {
                c.setInstanceFollowRedirects(false);
                c.setUseCaches(false);
                c.setConnectTimeout(8000);
                c.setReadTimeout(15000);
                c.setRequestProperty(
                        "User-Agent",
                        groups
                                ? "Happ/2.18.3 (Android; compatible; RestVPN/0.3.0)"
                                : "RestVPN/0.3.0 (Android)");
                c.setRequestProperty("Accept", groups ? "application/json, */*" : "*/*");
                c.setRequestProperty("x-hwid", id);
                c.setRequestProperty("x-device-os", "Android");
                c.setRequestProperty("x-device-model", Build.MODEL.replaceAll("[^ -~]", ""));
                c.setRequestProperty("x-ver-os", Build.VERSION.RELEASE);
                int code = c.getResponseCode();
                if (code >= 300 && code < 400) {
                    URL next = new URL(url, c.getHeaderField("Location"));
                    if (!next.getProtocol().equals("https")
                            || !next.getHost().equalsIgnoreCase(url.getHost())
                            || next.getUserInfo() != null
                            || next.getPort() != url.getPort()) throw new IOException();
                    url = next;
                    continue;
                }
                for (String header : new String[] {"x-hwid-max-devices-reached", "x-hwid-limit"}) {
                    String field = c.getHeaderField(header);
                    if ("1".equals(field) || "true".equalsIgnoreCase(field))
                        throw new ImportError("Провайдер сообщил о лимите устройств");
                }
                if (code != 200) throw new ImportError("Ответ провайдера HTTP " + code);
                if (!groups) {
                    for (String key :
                            new String[] {
                                "profile-title",
                                "title",
                                "announce",
                                "profile-description",
                                "description",
                                "support-url",
                                "profile-web-page-url",
                                "subscription-userinfo",
                                "content-disposition"
                            }) {
                        String value = c.getHeaderField(key);
                        if (value != null && value.length() <= 8192) headers.put(key, value);
                    }
                }
                return read(c.getInputStream(), groups ? 8388608 : 2097152);
            } finally {
                c.disconnect();
            }
        }
        throw new IOException();
    }

    JSONObject importFeed(String raw) throws Exception {
        JSONObject feed = new JSONObject().put("name", "Ручной импорт");
        JSONObject headers = new JSONObject();
        URL url = null;
        if (raw.regionMatches(true, 0, "https://", 0, 8)) {
            if (raw.contains("\n") || raw.contains("\r")) throw new IOException();
            url = new URL(raw);
            feed.put("url", raw);
            raw = fetch(url, headers, false);
        }
        String source = feed.optString("url");
        JSONObject parsed = new JSONObject(parse(raw, "", source, headers.toString()));
        if (!parsed.optBoolean("complete", true) && url != null) {
            try {
                JSONObject expanded =
                        new JSONObject(
                                parse(raw, fetch(url, headers, true), source, headers.toString()));
                if (expanded.has("nodes")) parsed = expanded;
            } catch (IOException ignored) {
            }
        }
        if (parsed.has("error")) {
            if (parsed.optString("error").contains("HWID"))
                throw new ImportError("Провайдер требует регистрацию устройства (HWID)");
            throw new ImportError("Ссылка не распознана или протокол не поддерживается");
        }
        if (parsed.getJSONArray("nodes").length() == 0)
            throw new ImportError("Не удалось получить группы серверов");
        if (url != null && !parsed.optBoolean("complete", true)) feed.put("incomplete", true);
        JSONObject meta = parsed.optJSONObject("metadata");
        if (meta != null && url != null) {
            feed.put("name", meta.isNull("title") ? url.getHost() : meta.optString("title"));
            if (!meta.isNull("description")) feed.put("info", meta.optString("description"));
            feed.put("meta", meta);
        }
        return feed.put("nodes", parsed.getJSONArray("nodes"))
                .put("time", System.currentTimeMillis());
    }

    static ArrayList<JSONObject> nodes(JSONObject db) {
        ArrayList<JSONObject> all = new ArrayList<>();
        JSONArray feeds = db.optJSONArray("feeds");
        for (int i = 0; i < feeds.length(); i++) {
            JSONArray nodes = feeds.optJSONObject(i).optJSONArray("nodes");
            for (int j = 0; j < nodes.length(); j++) all.add(nodes.optJSONObject(j));
        }
        return all;
    }

    static JSONObject current(JSONObject db) {
        List<JSONObject> all = nodes(db);
        for (JSONObject n : all) if (n.optString("id").equals(db.optString("id"))) return n;
        return all.isEmpty() ? null : all.get(0);
    }
}
