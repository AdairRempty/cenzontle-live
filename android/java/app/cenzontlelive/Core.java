package app.cenzontlelive;

import android.content.Context;
import android.system.Os;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import org.json.JSONObject;

/** The part in Rust, which serves the pages and the API on 127.0.0.1, and how to talk to it from Java. */
final class Core {
    /** New on every start: the other apps on the phone can reach 127.0.0.1 too. */
    static String key = UUID.randomUUID().toString();
    static String base;
    /** The cookie that allows everything. */
    static String session;

    private Core() {}

    private static native int start();

    private static native void save();

    /** What is written once a minute, before closing. */
    static void close() {
        if (base != null) save();
    }

    /** Starts only once per process. It must not run on the screen's thread: it uses the network. */
    static synchronized void open(Context c) throws Exception {
        if (session != null) return;
        if (base == null) {
            String folder = c.getFilesDir().getPath();
            Os.setenv("XDG_CONFIG_HOME", folder, true);
            Os.setenv("XDG_DATA_HOME", folder, true);
            Os.setenv("TTS_PASSWORD", key, true);
            System.loadLibrary("cenzontle_live");
            base = "http://127.0.0.1:" + start();
        }
        HttpURLConnection h = send("/login", new JSONObject().put("password", key).toString());
        try {
            String cookie = h.getHeaderField("Set-Cookie");
            if (cookie == null) throw new IOException("HTTP " + h.getResponseCode());
            session = cookie.split(";")[0];
        } finally {
            h.disconnect();
        }
    }

    private static HttpURLConnection connect(String path) throws IOException {
        // No proxy: the wifi's can't reach this phone.
        HttpURLConnection h = (HttpURLConnection) new URL(base + path).openConnection(Proxy.NO_PROXY);
        h.setConnectTimeout(5_000);
        // The app answers within 20 s at most.
        h.setReadTimeout(30_000);
        if (session != null) h.setRequestProperty("Cookie", session);
        return h;
    }

    private static HttpURLConnection send(String path, String body) throws IOException {
        byte[] data = body.getBytes(StandardCharsets.UTF_8);
        HttpURLConnection h = connect(path);
        h.setRequestProperty("X-Panel", "1");
        h.setDoOutput(true);
        h.setFixedLengthStreamingMode(data.length);
        h.getOutputStream().write(data);
        return h;
    }

    static void runCommand(String command) throws IOException {
        read(send("/" + command, ""));
    }

    /** What the user chose for leaving the app: "ask", "background" or "quit". */
    static String onClose() throws Exception {
        return requestJson("/config").getJSONObject("config").getString("on_close");
    }

    /** With a live connected or waited for: what goes on without the screen. */
    static boolean following() throws Exception {
        return !requestJson("/panel").isNull("username");
    }

    static void setOnClose(String what) throws Exception {
        read(send("/config", new JSONObject().put("on_close", what).toString()));
    }

    /** The visitor cookie TikTok gave on its own page. */
    static void visited(String ttwid) throws Exception {
        read(send("/visit-tiktok", new JSONObject().put("ttwid", ttwid).toString()));
    }

    static byte[] request(String path) throws IOException {
        return read(connect(path));
    }

    private static byte[] read(HttpURLConnection h) throws IOException {
        try (InputStream e = h.getInputStream()) {
            ByteArrayOutputStream everything = new ByteArrayOutputStream();
            byte[] chunk = new byte[8192];
            for (int n; (n = e.read(chunk)) >= 0; ) everything.write(chunk, 0, n);
            return everything.toByteArray();
        } finally {
            h.disconnect();
        }
    }

    static JSONObject requestJson(String path) throws Exception {
        return new JSONObject(new String(request(path), StandardCharsets.UTF_8));
    }

    /** Only written after `adb shell setprop log.tag.tts DEBUG`. */
    static void log(String text) {
        if (Log.isLoggable("tts", Log.DEBUG)) Log.d("tts", text);
    }
}
