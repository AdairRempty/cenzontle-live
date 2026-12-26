package app.cenzontlelive;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.Process;
import org.json.JSONObject;

/** Keeps the app alive with the screen off or while streaming, and says the messages. */
public final class LiveService extends Service {
    private static final String CHANNEL = "voice";
    private static final int NOTICE = 1;
    private static final String CLOSE = "close";
    /** With the chat going, something changes all the time, and the notification does not need that much. */
    private static final long BETWEEN_LOOKS = 2_000;

    private final Handler screen = new Handler(Looper.getMainLooper());
    private final Object pause = new Object();
    private volatile boolean enabled = true;
    private Voice voice;
    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock wifi;
    private String text;
    private boolean paused;
    private boolean closing;

    @Override
    public void onCreate() {
        voice = new Voice(this);
        text = getString(R.string.disconnected);
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "tts:live");
        awake.setReferenceCounted(false);
        // Since Android 10 it is not needed and does nothing; before, the wifi turned off with the screen.
        wifi = getApplicationContext().getSystemService(WifiManager.class).createWifiLock(WifiManager.WIFI_MODE_FULL, "tts:live");
        wifi.setReferenceCounted(false);
        if (Build.VERSION.SDK_INT >= 26) {
            NotificationChannel channel = new NotificationChannel(CHANNEL, getString(R.string.channel), NotificationManager.IMPORTANCE_LOW);
            channel.setShowBadge(false);
            getSystemService(NotificationManager.class).createNotificationChannel(channel);
        }
        new Thread(this::listen, "listen").start();
        new Thread(this::look, "look").start();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        String command = intent == null ? null : intent.getAction();
        if (command == null) {
            startForeground(NOTICE, notification());
        } else if (command.equals(CLOSE)) {
            quit();
        } else {
            new Thread(() -> runCommand(command)).start();
        }
        // If the system kills it, it can't come back by itself: starting sound from the background is not
        // allowed.
        return START_NOT_STICKY;
    }

    /** Nothing stays open. */
    private void quit() {
        closing = true;
        if (Panel.open != null) Panel.open.finishAndRemoveTask();
        stopSelf();
    }

    static void quit(Context c) {
        c.startService(new Intent(c, LiveService.class).setAction(CLOSE));
    }

    /** The app was swiped away. Android leaves no room for a question here: without an answer, it goes on. */
    @Override
    public void onTaskRemoved(Intent intent) {
        new Thread(() -> {
            try {
                if (Core.onClose().equals("quit")) screen.post(this::quit);
            } catch (Exception | LinkageError e) {
                Core.log("swiped away: " + e);
            }
        }).start();
    }

    @Override
    public void onDestroy() {
        enabled = false;
        lookNow();
        voice.close();
        awake.release();
        wifi.release();
        // Without the service or the screen there is nothing left to do: give back all the RAM.
        if (closing || Panel.open == null) {
            Core.close();
            Process.killProcess(Process.myPid());
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void runCommand(String command) {
        try {
            Core.open(this);
            Core.runCommand(command);
            lookNow();
        } catch (Exception | LinkageError e) {
            Core.log(command + ": " + e);
        }
    }

    /** The same as the "Audio" page does: the app answers when there is something to say or to silence. */
    private void listen() {
        String version = "";
        while (enabled) {
            try {
                Core.open(this);
                JSONObject state = Core.requestJson("/state?m=audio&v=" + version);
                version = state.optString("v");
                voice.receive(state);
            } catch (Exception | LinkageError e) {
                Core.log("listen: " + e);
                version = "";
                rest(1_000);
            }
        }
    }

    /** Follows the state of the live for the notification and to let the phone sleep. */
    private void look() {
        String version = "";
        long from = 0;
        while (enabled) {
            try {
                Core.open(this);
                JSONObject panel = Core.requestJson("/panel?v=" + version + "&from=" + from);
                version = panel.optString("v");
                from = panel.optLong("counter");
                screen.post(() -> refresh(panel));
            } catch (Exception | LinkageError e) {
                version = "";
            }
            rest(BETWEEN_LOOKS);
        }
    }

    private void rest(long ms) {
        synchronized (pause) {
            try {
                if (enabled) pause.wait(ms);
            } catch (InterruptedException e) {
                // Nobody interrupts these threads; carrying on is the right thing.
            }
        }
    }

    private void lookNow() {
        synchronized (pause) {
            pause.notifyAll();
        }
    }

    private void refresh(JSONObject panel) {
        if (!enabled) return;
        String username = panel.isNull("username") ? null : panel.optString("username");
        if (username == null) {
            awake.release();
            wifi.release();
            // With the page in front it is needed to test the voice; otherwise, it is in the way.
            if (!Panel.isVisible()) stopSelf();
        } else {
            // Also while it waits for the live: asleep, it would not find out that it started.
            awake.acquire();
            wifi.acquire();
        }
        int what = username == null ? R.string.disconnected
            : panel.optBoolean("connected") ? R.string.live
            : panel.optBoolean("waiting") ? R.string.waiting
            : R.string.connecting;
        String now = getString(what, username);
        if (now.equals(text) && paused == panel.optBoolean("paused")) return;
        text = now;
        paused = panel.optBoolean("paused");
        getSystemService(NotificationManager.class).notify(NOTICE, notification());
    }

    private Notification notification() {
        Notification.Builder n = Build.VERSION.SDK_INT >= 26 ? new Notification.Builder(this, CHANNEL) : new Notification.Builder(this);
        if (Build.VERSION.SDK_INT >= 31) n.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        n.addAction(paused ? android.R.drawable.ic_media_play : android.R.drawable.ic_media_pause, getString(paused ? R.string.resume : R.string.pause), onTap("pause"));
        n.addAction(android.R.drawable.ic_media_next, getString(R.string.skip), onTap("skip"));
        n.addAction(android.R.drawable.ic_menu_close_clear_cancel, getString(R.string.close), onTap(CLOSE));
        return n.setSmallIcon(R.drawable.notice)
            .setColor(getColor(R.color.accent))
            .setContentTitle(text)
            .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, Panel.class), PendingIntent.FLAG_IMMUTABLE))
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setShowWhen(false)
            .setOngoing(true)
            .build();
    }

    private PendingIntent onTap(String command) {
        return PendingIntent.getService(this, 0, new Intent(this, LiveService.class).setAction(command), PendingIntent.FLAG_IMMUTABLE);
    }
}
