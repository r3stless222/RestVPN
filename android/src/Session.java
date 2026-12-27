package app.restvpn;

import static java.nio.charset.StandardCharsets.US_ASCII;

import android.os.SystemClock;

import java.io.*;
import java.net.*;
import java.util.*;

import javax.net.ssl.*;

/** Public session data, independent of the Activity and never persisted. */
final class Session {
    final long since = SystemClock.elapsedRealtime();
    final double[] down = new double[30], up = new double[30];
    private long sampleAt = since, rx, tx;
    private final int port;
    private final String pass;
    volatile String address = "";
    volatile boolean probing;
    volatile boolean failed;
    volatile int delay;

    Session(int port, String pass) {
        this.port = port;
        this.pass = pass;
    }

    synchronized void sample() {
        long now = SystemClock.elapsedRealtime(), elapsed = now - sampleAt;
        if (elapsed < 900) return;
        long[] counters = Tunnel.stats();
        if (elapsed > 3500) {
            Arrays.fill(down, 0);
            Arrays.fill(up, 0);
        }
        append(up, counters[1] - tx, elapsed);
        append(down, counters[3] - rx, elapsed);
        tx = counters[1];
        rx = counters[3];
        sampleAt = now;
    }

    private static void append(double[] series, long delta, long ms) {
        System.arraycopy(series, 1, series, 0, series.length - 1);
        series[series.length - 1] = Math.max(0, delta) * .008 / ms;
    }

    String timer() {
        long s = (SystemClock.elapsedRealtime() - since) / 1000;
        return String.format(Locale.ROOT, "%02d:%02d:%02d", s / 3600, s / 60 % 60, s % 60);
    }

    // RestVPN itself is excluded from TUN. Always use authenticated SOCKS5 with
    // remote DNS for this explicit check. Never fall back to a direct request.
    synchronized void check() {
        if (probing || this != Tunnel.session) return;
        probing = true;
        failed = false;
        new Thread(
                        () -> {
                            try {
                                address = lookup();
                                Tunnel.event("Выходной IP проверен через VPN");
                            } catch (IOException | RuntimeException e) {
                                address = "";
                                delay = 0;
                                failed = true;
                                if (Tunnel.session == this)
                                    Tunnel.event("Не удалось проверить IP через VPN");
                            } finally {
                                probing = false;
                            }
                        },
                        "restvpn-ip")
                .start();
    }

    private String lookup() throws IOException {
        String host = "api64.ipify.org";
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress("127.0.0.1", port), 2000);
            s.setSoTimeout(7000);
            DataInputStream in = new DataInputStream(s.getInputStream());
            DataOutputStream out = new DataOutputStream(s.getOutputStream());
            out.write(new byte[] {5, 1, 2});
            if (in.readUnsignedShort() != 0x0502) throw new IOException();
            out.writeByte(1);
            out.writeByte(4);
            out.writeBytes("rest");
            out.writeByte(pass.length());
            out.writeBytes(pass);
            if (in.readUnsignedShort() != 0x0100) throw new IOException();
            long start = SystemClock.elapsedRealtime();
            out.write(new byte[] {5, 1, 0, 3});
            out.writeByte(host.length());
            out.writeBytes(host);
            out.writeShort(443);
            if (in.readUnsignedShort() != 0x0500 || in.readByte() != 0) throw new IOException();
            int type = in.readUnsignedByte();
            int len = type == 1 ? 4 : type == 4 ? 16 : type == 3 ? in.readUnsignedByte() : 0;
            if (len == 0) throw new IOException();
            in.readFully(new byte[len + 2]);
            SSLSocketFactory factory = (SSLSocketFactory) SSLSocketFactory.getDefault();
            try (SSLSocket tls = (SSLSocket) factory.createSocket(s, host, 443, true)) {
                tls.setSoTimeout(7000);
                SSLParameters params = tls.getSSLParameters();
                params.setEndpointIdentificationAlgorithm("HTTPS");
                tls.setSSLParameters(params);
                tls.startHandshake();
                tls.getOutputStream()
                        .write(
                                ("GET / HTTP/1.0\r\nHost: "
                                                + host
                                                + "\r\nConnection: close\r\n\r\n")
                                        .getBytes(US_ASCII));
                String[] parts = Profiles.read(tls.getInputStream(), 16384).split("\r\n\r\n", 2);
                if (parts.length != 2 || !parts[0].matches("(?s)^HTTP/1\\.[01] 200 .*"))
                    throw new IOException();
                String ip = parts[1].trim();
                if (!android.net.InetAddresses.isNumericAddress(ip)) throw new IOException();
                delay = (int) (SystemClock.elapsedRealtime() - start);
                return ip;
            }
        }
    }
}
