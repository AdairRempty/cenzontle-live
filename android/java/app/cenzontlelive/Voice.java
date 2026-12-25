package app.cenzontlelive;

import android.content.Context;
import android.media.MediaDataSource;
import android.media.MediaPlayer;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.widget.Toast;
import java.util.Locale;
import org.json.JSONObject;

/**
 * Says what the app sends: reads a text with the phone's voice or plays a sound that is already made.
 * Everything happens in a single thread, so nothing needs locks.
 */
final class Voice extends UtteranceProgressListener implements TextToSpeech.OnInitListener {
    /** With nothing to say for this long, the voice engine is released: it uses far more RAM than the app. */
    private static final long IDLE = 45_000;
    /** A slow phone takes several seconds to open the engine; longer than this, it got stuck. */
    private static final long OPENING = 20_000;

    private final Context context;
    private final Handler thread;
    private final Runnable releaseEngine = this::releaseEngine;
    private final Runnable giveUp = this::giveUp;
    private TextToSpeech engine;
    private boolean ready;
    private MediaPlayer sound;
    /** Number of what is being said; 0 if nothing. */
    private long current;
    /** Text waiting for the engine to be ready. */
    private JSONObject pending;
    private String language;
    private String languageSet;
    private float volume;
    private boolean notified;

    Voice(Context context) {
        this.context = context;
        HandlerThread h = new HandlerThread("voice");
        h.start();
        thread = new Handler(h.getLooper());
    }

    /** A response from /state?m=audio. */
    void receive(JSONObject state) {
        thread.post(() -> handle(state));
    }

    void close() {
        thread.post(() -> {
            silence();
            releaseEngine();
            thread.getLooper().quit();
        });
    }

    private void handle(JSONObject state) {
        JSONObject data = state.optJSONObject("data");
        JSONObject speech = data.optJSONObject("speech");
        long n = speech == null ? 0 : speech.optLong("n");
        // Something else changed: what is being said is still the same.
        if (n == current) return;
        silence();
        current = n;
        if (speech == null) {
            thread.postDelayed(releaseEngine, IDLE);
            return;
        }
        thread.removeCallbacks(releaseEngine);
        JSONObject read = speech.optJSONObject("read");
        if (read != null) {
            language = state.optString("language");
            volume = data.optInt("volume", 100) / 100f;
            read(read);
        } else if (data.optBoolean("play")) {
            play(n);
        }
    }

    /** The app moved on, or someone tapped skip or mute. */
    private void silence() {
        if (ready) {
            thread.removeCallbacks(giveUp);
            engine.stop();
        }
        pending = null;
        if (sound != null) sound.release();
        sound = null;
    }

    private void read(JSONObject what) {
        if (!ready) {
            pending = what;
            if (engine == null) {
                engine = new TextToSpeech(context, this);
                thread.postDelayed(giveUp, OPENING);
            }
            return;
        }
        pending = null;
        setLanguage();
        double speed = what.optDouble("speed", 1);
        engine.setSpeechRate((float) speed);
        Bundle extras = new Bundle();
        extras.putFloat(TextToSpeech.Engine.KEY_PARAM_VOLUME, volume);
        String text = what.optString("text");
        text = text.substring(0, Math.min(text.length(), TextToSpeech.getMaxSpeechInputLength() - 1));
        if (engine.speak(text, TextToSpeech.QUEUE_FLUSH, extras, String.valueOf(current)) != TextToSpeech.SUCCESS) {
            // The engine closed on its own. With the next message it is opened again.
            releaseEngine();
            finish(current, "the engine does not answer");
            return;
        }
        // A little before read_on_device, in Rust, moves on to the next message.
        thread.postDelayed(giveUp, 4_000 + (long) (text.length() * 150 / speed));
    }

    private void setLanguage() {
        if (language.equals(languageSet)) return;
        languageSet = language;
        // The phone's accent if it is the same language. Android knows Norwegian as "nb".
        Locale phone = Locale.getDefault();
        boolean same = phone.getLanguage().equals(language);
        if (same && engine.setLanguage(phone) >= TextToSpeech.LANG_AVAILABLE) return;
        if (engine.setLanguage(new Locale(language.equals("no") ? "nb" : language)) >= TextToSpeech.LANG_AVAILABLE) return;
        notify(context.getString(R.string.no_language, new Locale(language).getDisplayLanguage()));
    }

    @Override
    public void onInit(int result) {
        thread.post(() -> {
            if (result != TextToSpeech.SUCCESS) {
                boolean expected = pending != null;
                pending = null;
                releaseEngine();
                if (!expected) return;
                notify(context.getString(R.string.no_voice));
                finish(current, "no voice engine");
            } else if (engine != null) {
                thread.removeCallbacks(giveUp);
                ready = true;
                engine.setOnUtteranceProgressListener(this);
                if (pending != null) read(pending);
            }
        });
    }

    /** Engines sometimes never say that they finished, nor speak again until they are reopened. */
    private void giveUp() {
        releaseEngine();
        finish(current, "the engine got stuck");
    }

    private void releaseEngine() {
        thread.removeCallbacks(giveUp);
        ready = false;
        languageSet = null;
        if (engine != null) engine.shutdown();
        engine = null;
    }

    private void play(long n) {
        try {
            byte[] wav = Core.request("/audio/" + n + ".wav");
            sound = new MediaPlayer();
            sound.setDataSource(new InMemory(wav));
            sound.prepare();
            sound.start();
            Core.log("playing " + n);
        } catch (Exception e) {
            Core.log("not playing " + n + ": " + e);
        }
    }

    /** Tells the app to send the next one. */
    private void finish(long n, String failure) {
        // What was cut also notifies, and the app has already moved on.
        if (n != current) return;
        if (ready) thread.removeCallbacks(giveUp);
        Core.log(failure == null ? "read " + n : "not read " + n + ": " + failure);
        try {
            Core.request("/state?m=audio&said=" + n);
        } catch (Exception e) {
            // The app has its own time limit and will carry on by itself.
            Core.log("not reported " + n + ": " + e);
        }
    }

    @Override
    public void onStart(String n) {
        Core.log("starts " + n);
    }

    @Override
    public void onStop(String n, boolean begun) {
        Core.log("cut " + n);
    }

    @Override
    public void onDone(String n) {
        thread.post(() -> finish(Long.parseLong(n), null));
    }

    @Override
    public void onError(String n) {
        onError(n, TextToSpeech.ERROR);
    }

    @Override
    public void onError(String n, int code) {
        thread.post(() -> finish(Long.parseLong(n), "error " + code));
    }

    /** Once is enough: the failure would be repeated with every message. */
    private void notify(String text) {
        if (notified) return;
        notified = true;
        new Handler(Looper.getMainLooper()).post(() -> Toast.makeText(context, text, Toast.LENGTH_LONG).show());
    }

    private static final class InMemory extends MediaDataSource {
        private final byte[] data;

        InMemory(byte[] data) {
            this.data = data;
        }

        @Override
        public int readAt(long from, byte[] destination, int at, int howMany) {
            if (from >= data.length) return -1;
            int n = (int) Math.min(howMany, data.length - from);
            System.arraycopy(data, (int) from, destination, at, n);
            return n;
        }

        @Override
        public long getSize() {
            return data.length;
        }

        @Override
        public void close() {}
    }
}
