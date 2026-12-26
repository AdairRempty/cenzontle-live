package app.cenzontlelive;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.system.ErrnoException;
import android.system.Os;
import android.view.Gravity;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.window.OnBackInvokedDispatcher;

/** Shows the page for phones. The voice does not depend on this screen: `LiveService` provides it. */
public final class Panel extends Activity {
    /** null if the screen does not exist, not even in the background. */
    static Panel open;

    /** On leaving, it waits a little before closing the page, in case another app was only checked for a moment. */
    private static final long RELEASE_AFTER = 30_000;
    private static final int UPLOAD = 1;
    private static final String START = "/mobile";
    /** The page goes to this address so that this screen shows TikTok's. */
    private static final String VISIT = "/visit-tiktok";
    private static String tiktokPage = "https://www.tiktok.com/";
    private static final long PAUSE = 500;
    /** And to these, to control the app of a computer from here (?to=192.168.1.5:8766#CODE) and to stop doing it. */
    private static final String CONTROL = "/control?", STOP_CONTROL = "/control-stop";
    /** Only addresses of a home network. */
    private static final String HOME = "(10\\.\\d{1,3}|192\\.168|172\\.(1[6-9]|2\\d|3[01]))\\.\\d{1,3}\\.\\d{1,3}:\\d{1,5}";
    private static final String COMPUTER = "computer";

    private final Handler screen = new Handler(Looper.getMainLooper());
    private final Runnable releaseIfPossible = this::releaseIfPossible;
    private final Runnable lookForCookie = this::lookForCookie;
    private FrameLayout frame;
    private WebView web;
    /** TikTok's own page, on top of ours, while it checks that a person is there. */
    private LinearLayout visit;
    private WebView tiktok;
    private String page;
    /** The one this phone controls. Meanwhile, nothing of the app runs here. */
    private String computer;
    private AlertDialog question;
    private ValueCallback<Uri[]> upload;
    private boolean visible;

    static boolean isVisible() {
        return open != null && open.visible;
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        open = this;
        computer = getPreferences(MODE_PRIVATE).getString(COMPUTER, null);
        if ((getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0) prepareTest();
        frame = new FrameLayout(this);
        if (Build.VERSION.SDK_INT >= 30) {
            // Since Android 15 the app also takes up the space of the bars and the keyboard.
            frame.setOnApplyWindowInsetsListener((v, i) -> {
                Insets b = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(b.left, b.top, b.right, b.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(frame);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    /** For android/test.py. Public versions don't go through here. */
    private void prepareTest() {
        String server = getIntent().getStringExtra("server"), key = getIntent().getStringExtra("password");
        if (key != null) Core.key = key;
        try {
            if (server != null) {
                Os.setenv("TTS_TEST_SERVER", server, true);
                tiktokPage = "http://" + server + "/";
            }
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
        // The same as pressing the button, which a test can't find on the screen.
        long after = getIntent().getIntExtra("visit", 0);
        if (after > 0) screen.postDelayed(() -> web.evaluateJavascript("visitTikTok()", null), after * 1000);
        String control = getIntent().getStringExtra("control");
        if (control != null) control(control);
    }

    /** As soon as the page is there to ask for it. */
    private void control(String to) {
        if (web != null && web.getProgress() == 100) web.evaluateJavascript("location.href = '" + CONTROL + "to=" + to + "'", null);
        if (computer == null) screen.postDelayed(() -> control(to), 2_000);
    }

    @Override
    protected void onStart() {
        super.onStart();
        visible = true;
        screen.removeCallbacks(releaseIfPossible);
        if (computer == null) startService();
        open();
    }

    private void startService() {
        // It has to start with the screen in view: from the background, Android does not allow sound.
        Intent service = new Intent(this, LiveService.class);
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(service);
        else startService(service);
    }

    private String origin() {
        return computer == null ? Core.base : "http://" + computer;
    }

    /** From here on, this screen is the page of that computer, and the phone stops following its own live. */
    private void control(String address, String code) {
        if (!address.matches(HOME)) return;
        computer = address;
        getPreferences(MODE_PRIVATE).edit().putString(COMPUTER, address).apply();
        new Thread(() -> {
            try {
                Core.runCommand("disconnect");
            } catch (Exception e) {
                Core.log("control: " + e);
            }
            runOnUiThread(() -> {
                if (computer != null) stopService(new Intent(this, LiveService.class));
            });
        }).start();
        release();
        page = origin() + "/remote#" + Uri.encode(code);
        show();
    }

    private void stopControlling() {
        computer = null;
        getPreferences(MODE_PRIVATE).edit().remove(COMPUTER).apply();
        release();
        page = null;
        startService();
        open();
    }

    /** The computer is off, on another network, or its remote control is not on. */
    private void explainUnreachable(String failed) {
        if (computer == null || web == null) return;
        release();
        page = failed;
        int side = (int) (24 * getResources().getDisplayMetrics().density);
        TextView text = new TextView(this);
        text.setText(R.string.unreachable);
        text.setTextSize(17);
        text.setPadding(0, 0, 0, side);
        Button again = new Button(this), alone = new Button(this);
        again.setText(R.string.again);
        again.setOnClickListener(v -> show());
        alone.setText(R.string.only_phone);
        alone.setOnClickListener(v -> stopControlling());
        LinearLayout all = new LinearLayout(this);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setGravity(Gravity.CENTER);
        all.setPadding(side, side, side, side);
        all.addView(text);
        all.addView(again);
        all.addView(alone);
        frame.removeAllViews();
        frame.addView(all);
        text.announceForAccessibility(text.getText());
    }

    @Override
    protected void onStop() {
        super.onStop();
        visible = false;
        screen.postDelayed(releaseIfPossible, RELEASE_AFTER);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        screen.removeCallbacks(releaseIfPossible);
        if (question != null) question.dismiss();
        release();
        if (open == this) open = null;
    }

    private void open() {
        if (web != null) return;
        if (computer != null) {
            show();
            return;
        }
        new Thread(() -> {
            try {
                Core.open(getApplicationContext());
                runOnUiThread(this::show);
            } catch (Exception | LinkageError e) {
                runOnUiThread(() -> explain(e));
            }
        }).start();
    }

    private void explain(Throwable e) {
        TextView t = new TextView(this);
        t.setText(getString(R.string.does_not_open, e.getMessage()));
        t.setPadding(48, 48, 48, 48);
        frame.removeAllViews();
        frame.addView(t);
    }

    private void show() {
        if (web != null || !visible) return;
        web = new WebView(this);
        web.setBackgroundColor(getColor(R.color.background));
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.getSettings().setAllowFileAccess(false);
        // The page of a computer offers the way back only here.
        web.getSettings().setUserAgentString(web.getSettings().getUserAgentString() + " CenzontleLive");
        web.setWebViewClient(new Navigation());
        web.setWebChromeClient(new Dialogs());
        if (computer == null) signIn();
        frame.removeAllViews();
        frame.addView(web);
        web.loadUrl(page == null ? origin() + START : page);
    }

    /** In our own page. Without a date: that way it is not saved to disk. */
    private void signIn() {
        CookieManager.getInstance().setCookie(Core.base, Core.session + "; Path=/; HttpOnly; SameSite=Lax");
    }

    /**
     * Shows TikTok's page so that, if it asks for something, the person does it. It closes by itself as soon as TikTok
     * gives its visitor cookie, the only thing that is taken from there. Nobody has to sign in.
     */
    private void visitTikTok() {
        if (visit != null) return;
        TextView note = new TextView(this);
        note.setText(R.string.visit);
        note.setTextColor(Color.WHITE);
        note.setPadding(48, 32, 48, 32);
        tiktok = new WebView(this);
        tiktok.getSettings().setJavaScriptEnabled(true);
        tiktok.getSettings().setDomStorageEnabled(true);
        tiktok.getSettings().setAllowFileAccess(false);
        tiktok.setWebViewClient(new Visit());
        visit = new LinearLayout(this);
        visit.setOrientation(LinearLayout.VERTICAL);
        visit.setBackgroundColor(getColor(R.color.background));
        visit.setClickable(true); // what is underneath gets no taps
        visit.addView(note);
        visit.addView(tiktok, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        frame.addView(visit);
        note.announceForAccessibility(note.getText());
        // If the system closed the app halfway through another visit, its cookie is still here.
        CookieManager.getInstance().removeAllCookies(done -> {
            signIn();
            if (visit == null) return;
            tiktok.loadUrl(tiktokPage);
            screen.postDelayed(lookForCookie, PAUSE);
        });
    }

    private void lookForCookie() {
        String all = CookieManager.getInstance().getCookie(tiktokPage);
        for (String cookie : all == null ? new String[0] : all.split("; ")) {
            if (!cookie.startsWith("ttwid=") || cookie.length() == 6) continue;
            leaveTikTok();
            new Thread(() -> {
                try {
                    Core.visited(cookie.substring(6));
                } catch (Exception e) {
                    Core.log("visit: " + e.getMessage());
                }
            }).start();
            return;
        }
        screen.postDelayed(lookForCookie, PAUSE);
    }

    /** Nothing of that visit stays on the phone. */
    private void leaveTikTok() {
        if (visit == null) return;
        screen.removeCallbacks(lookForCookie);
        frame.removeView(visit);
        tiktok.clearCache(true);
        tiktok.destroy();
        visit = null;
        tiktok = null;
        WebStorage.getInstance().deleteOrigin("https://www.tiktok.com");
        CookieManager.getInstance().removeAllCookies(done -> signIn());
    }

    private void releaseIfPossible() {
        // With the file picker in front, the page has to stay in order to receive them.
        if (upload == null) release();
    }

    /** The page uses far more RAM than everything else. */
    private void release() {
        leaveTikTok();
        if (web == null) return;
        page = web.getUrl();
        CookieManager.getInstance().flush(); // so that the computer does not ask for its code again
        frame.removeView(web);
        web.destroy();
        web = null;
    }

    private void back() {
        if (visit != null) leaveTikTok();
        else if (web != null && web.canGoBack()) web.goBack();
        else if (web != null && !String.valueOf(web.getUrl()).startsWith(origin() + START)) web.loadUrl(origin() + START);
        else if (computer != null) moveTaskToBack(true);
        else leave();
    }

    /** In the middle of a live, what the user chose; the first time, it is asked. Otherwise there is nothing to go on with. */
    private void leave() {
        new Thread(() -> {
            String chosen;
            try {
                chosen = Core.following() ? Core.onClose() : "background";
            } catch (Exception | LinkageError e) {
                Core.log("leave: " + e);
                chosen = "background";
            }
            String what = chosen;
            runOnUiThread(() -> {
                if (!visible) return;
                if (what.equals("ask")) ask();
                else leave(what);
            });
        }).start();
    }

    private void leave(String what) {
        if (what.equals("quit")) LiveService.quit(this);
        else moveTaskToBack(true);
    }

    /** “Back” again, or a tap outside, stays in the app. */
    private void ask() {
        if (question != null && question.isShowing()) return;
        CheckBox always = new CheckBox(this);
        always.setText(R.string.always);
        FrameLayout margins = new FrameLayout(this);
        int side = (int) (20 * getResources().getDisplayMetrics().density);
        margins.setPadding(side, side / 2, side, 0);
        margins.addView(always);
        question = new AlertDialog.Builder(this)
            .setTitle(R.string.keep_reading)
            .setView(margins)
            .setPositiveButton(R.string.keep, (d, b) -> answer("background", always.isChecked()))
            .setNegativeButton(R.string.quit, (d, b) -> answer("quit", always.isChecked()))
            .show();
    }

    private void answer(String what, boolean always) {
        if (!always) {
            leave(what);
            return;
        }
        new Thread(() -> {
            try {
                Core.setOnClose(what);
            } catch (Exception e) {
                Core.log("answer: " + e);
            }
            runOnUiThread(() -> leave(what));
        }).start();
    }

    @Override
    public void onBackPressed() {
        // Up to Android 12 this is how it is notified.
        back();
    }

    @Override
    protected void onActivityResult(int what, int result, Intent data) {
        if (what != UPLOAD || upload == null) return;
        Uri[] chosen = null;
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            if (many != null) {
                chosen = new Uri[many.getItemCount()];
                for (int i = 0; i < chosen.length; i++) chosen[i] = many.getItemAt(i).getUri();
            } else if (data.getData() != null) {
                chosen = new Uri[] {data.getData()};
            }
        }
        upload.onReceiveValue(chosen);
        upload = null;
    }

    private final class Navigation extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
            Uri destination = request.getUrl();
            String where = destination.toString();
            // After this method ends: they close the page that is asking.
            if (computer == null && where.startsWith(Core.base + CONTROL)) {
                String address = String.valueOf(destination.getQueryParameter("to")), code = String.valueOf(destination.getFragment());
                screen.post(() -> control(address, code));
                return true;
            }
            if (computer != null && where.equals(origin() + STOP_CONTROL)) {
                screen.post(Panel.this::stopControlling);
                return true;
            }
            if (computer == null && where.equals(Core.base + VISIT)) {
                visitTikTok();
                return true;
            }
            if (where.startsWith(origin() + "/")) return false;
            // Nothing external opens here, where the session is.
            if ("https".equals(destination.getScheme()) || "http".equals(destination.getScheme())) {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, destination));
                } catch (ActivityNotFoundException e) {
                    Core.log("no browser");
                }
            }
            return true;
        }

        @Override
        public void onReceivedError(WebView v, WebResourceRequest request, WebResourceError error) {
            if (computer == null || !request.isForMainFrame()) return;
            String failed = request.getUrl().toString();
            screen.post(() -> explainUnreachable(failed));
        }

        /** Without this, if Android closes the page for lack of RAM it would take the voice with it. */
        @Override
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail detail) {
            release();
            if (visible) open();
            return true;
        }
    }

    /** TikTok's page can only go to other web pages: it opens no apps. */
    private final class Visit extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
            return !"https".equals(request.getUrl().getScheme()) && !request.getUrl().toString().startsWith(tiktokPage);
        }

        @Override
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail detail) {
            leaveTikTok();
            return true;
        }
    }

    private final class Dialogs extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> onChoose, FileChooserParams parameters) {
            if (upload != null) upload.onReceiveValue(null);
            upload = onChoose;
            Intent choose = new Intent(Intent.ACTION_GET_CONTENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .putExtra(Intent.EXTRA_MIME_TYPES, parameters.getAcceptTypes())
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, parameters.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
            try {
                startActivityForResult(choose, UPLOAD);
            } catch (ActivityNotFoundException e) {
                upload = null;
                return false;
            }
            return true;
        }
    }
}
