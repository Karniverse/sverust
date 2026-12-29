use crate::icon;
use crate::pack::PackedFile;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct AndroidSdk {
    pub build_tools: PathBuf,
    pub platform_jar: PathBuf,
    pub target_api: u32,
}

#[derive(Debug, Clone)]
pub struct AndroidPackConfig<'a> {
    pub bin_name: &'a str,
    pub title: &'a str,
    pub package_id: &'a str,
    pub version_name: &'a str,
    pub version_code: u32,
    pub files: &'a [PackedFile],
    pub remote_url: Option<&'a str>,
    pub spa_fallback: bool,
    pub fullscreen: bool,
    pub cleartext: bool,
    pub open_external_links: bool,
    pub allow_media: bool,
    pub orientation: Option<&'a str>,
    pub bg_color: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub pull_to_refresh: bool,
    pub inject_script: Option<&'a str>,
    pub custom_icon: Option<&'a Path>,
    pub adaptive_icon: bool,
    pub keystore: Option<&'a Path>,
    pub ks_pass: Option<&'a str>,
    pub ks_alias: Option<&'a str>,
}

pub fn default_package_id(bin_name: &str) -> String {
    let mut seg = String::new();
    for ch in bin_name.chars() {
        if ch.is_ascii_alphanumeric() {
            seg.push(ch.to_ascii_lowercase());
        } else {
            seg.push('_');
        }
    }
    let clean = seg.trim_matches('_');
    let final_seg = if clean.is_empty() {
        "app".to_string()
    } else if clean.as_bytes()[0].is_ascii_digit() {
        format!("app_{clean}")
    } else {
        clean.to_string()
    };
    format!("com.sverust.{final_seg}")
}

pub fn validate_package_id(pkg: &str) -> Result<(), String> {
    let parts: Vec<&str> = pkg.split('.').collect();
    if parts.len() < 2 {
        return Err(format!(
            "invalid Android `--package` `{pkg}` (expected at least two dot-separated segments, e.g. `com.sverust.app`)"
        ));
    }
    for part in parts {
        let valid = !part.is_empty()
            && part
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !valid {
            return Err(format!(
                "invalid Android `--package` segment `{part}` in `{pkg}` (use [A-Za-z_][A-Za-z0-9_]*)"
            ));
        }
    }
    Ok(())
}

fn parse_version_tuple(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok())
        .collect()
}

fn tool_name(base: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![format!("{base}.exe"), format!("{base}.bat"), format!("{base}.cmd"), base.to_string()]
    } else {
        vec![base.to_string()]
    }
}

fn find_in_dir(dir: &Path, base: &str) -> Option<PathBuf> {
    tool_name(base)
        .into_iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
}

fn find_jdk_tool(base: &str) -> Option<PathBuf> {
    if let Some(java_home) = std::env::var_os("JAVA_HOME") {
        if let Some(p) = find_in_dir(&PathBuf::from(java_home).join("bin"), base) {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if let Some(p) = find_in_dir(&dir, base) {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_android_sdk() -> Option<AndroidSdk> {
    let mut candidates = Vec::new();
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = std::env::var_os(env_key) {
            candidates.push(PathBuf::from(v));
        }
    }
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join("Android").join("Sdk"));
        }
    } else if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(&home).join("Android").join("Sdk"));
        candidates.push(PathBuf::from(home).join("Library").join("Android").join("sdk"));
    }

    for root in candidates {
        let bt_dir = root.join("build-tools");
        let pl_dir = root.join("platforms");
        if !bt_dir.is_dir() || !pl_dir.is_dir() {
            continue;
        }
        let mut bts: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(&bt_dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| {
                find_in_dir(p, "aapt2").is_some()
                    && find_in_dir(p, "d8").is_some()
                    && find_in_dir(p, "zipalign").is_some()
                    && find_in_dir(p, "apksigner").is_some()
            })
            .map(|p| {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                (parse_version_tuple(name), p)
            })
            .collect();
        bts.sort_by(|a, b| b.0.cmp(&a.0));

        let mut platforms: Vec<(u32, PathBuf)> = std::fs::read_dir(&pl_dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("android.jar").is_file())
            .filter_map(|p| {
                let name = p.file_name().and_then(|n| n.to_str())?;
                let api = name.strip_prefix("android-")?.parse::<u32>().ok()?;
                Some((api, p.join("android.jar")))
            })
            .collect();
        platforms.sort_by(|a, b| b.0.cmp(&a.0));

        if let (Some((_, build_tools)), Some((target_api, platform_jar))) =
            (bts.into_iter().next(), platforms.into_iter().next())
        {
            return Some(AndroidSdk {
                build_tools,
                platform_jar,
                target_api,
            });
        }
    }
    None
}

pub fn doctor_summary() -> (bool, String) {
    let sdk = find_android_sdk();
    let has_javac = find_jdk_tool("javac").is_some();
    match (sdk, has_javac) {
        (Some(s), true) => (
            true,
            format!(
                "android pack ready (api={}, build-tools={}, javac=true)",
                s.target_api,
                s.build_tools.file_name().and_then(|n| n.to_str()).unwrap_or("?")
            ),
        ),
        (Some(s), false) => (
            false,
            format!("android SDK found (api={}), missing javac/JDK", s.target_api),
        ),
        (None, has_javac) => (
            false,
            format!("android SDK not found (javac={has_javac}; set ANDROID_HOME)"),
        ),
    }
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn java_string_literal(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn render_manifest(cfg: &AndroidPackConfig<'_>, target_api: u32) -> String {
    let theme = if cfg.fullscreen {
        "@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen"
    } else {
        "@android:style/Theme.DeviceDefault.NoActionBar"
    };
    let cleartext = if cfg.cleartext { "true" } else { "false" };
    let orientation_attr = match cfg.orientation {
        Some("portrait") => "\n            android:screenOrientation=\"portrait\"",
        Some("landscape") => "\n            android:screenOrientation=\"landscape\"",
        _ => "",
    };
    let media_perms = if cfg.allow_media {
        "    <uses-permission android:name=\"android.permission.RECORD_AUDIO\" />\n    <uses-permission android:name=\"android.permission.CAMERA\" />\n    <uses-permission android:name=\"android.permission.MODIFY_AUDIO_SETTINGS\" />\n"
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{pkg}"
    android:versionCode="{code}"
    android:versionName="{ver}">

    <uses-sdk android:minSdkVersion="24" android:targetSdkVersion="{target_api}" />
    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" android:maxSdkVersion="28" />
{media_perms}
    <application
        android:label="@string/app_name"
        android:icon="@mipmap/ic_launcher"
        android:usesCleartextTraffic="{cleartext}"
        android:allowBackup="true"
        android:theme="{theme}">

        <activity
            android:name=".MainActivity"
            android:exported="true"
            android:windowSoftInputMode="adjustResize"{orientation_attr}
            android:configChanges="orientation|screenSize|screenLayout|keyboardHidden">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#,
        pkg = cfg.package_id,
        code = cfg.version_code,
        ver = xml_escape(cfg.version_name),
    )
}

fn render_strings_xml(title: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <string name="app_name">{}</string>
</resources>
"#,
        xml_escape(title)
    )
}

fn render_main_activity_java(cfg: &AndroidPackConfig<'_>) -> String {
    let start_url = cfg
        .remote_url
        .unwrap_or("http://sverust.localhost/");
    let is_remote = cfg.remote_url.is_some();
    let allowed_host_lit = if let Some(u) = cfg.remote_url {
        java_string_literal(extract_host(u))
    } else {
        "\"sverust.localhost\"".to_string()
    };
    let fullscreen_block = if cfg.fullscreen {
        r#"        applyFullscreen();"#
    } else {
        r#"        // Status bar visible (--no-fullscreen)."#
    };
    let focus_block = if cfg.fullscreen {
        r#"    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyFullscreen();
        }
    }

    @SuppressWarnings("deprecation")
    private void applyFullscreen() {
        View decor = getWindow().getDecorView();
        decor.setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN
        );
    }
"#
    } else {
        ""
    };
    let mixed_content = if cfg.cleartext {
        "        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_ALWAYS_ALLOW);"
    } else {
        "        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);"
    };

    let intercept_method = if is_remote {
        String::new()
    } else {
        let spa = if cfg.spa_fallback { "true" } else { "false" };
        format!(
            r#"
            private static final boolean SPA_FALLBACK = {spa};

            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {{
                Uri uri = request.getUrl();
                if (uri == null || !"sverust.localhost".equalsIgnoreCase(uri.getHost())) {{
                    return super.shouldInterceptRequest(view, request);
                }}
                String path = uri.getPath();
                if (path == null || path.isEmpty()) path = "/";
                if (path.startsWith("/")) path = path.substring(1);

                String found = resolveAsset(path);
                if (found != null) {{
                    return openAsset(found, 200, "OK");
                }}
                if (SPA_FALLBACK && !hasExtension(path)) {{
                    if (assetExists("www/index.html")) {{
                        return openAsset("www/index.html", 200, "OK");
                    }}
                }}
                if (assetExists("www/404.html")) {{
                    return openAsset("www/404.html", 404, "Not Found");
                }}
                return new WebResourceResponse(
                    "text/plain",
                    "utf-8",
                    404,
                    "Not Found",
                    null,
                    new ByteArrayInputStream("Not Found".getBytes(StandardCharsets.UTF_8))
                );
            }}

            private String resolveAsset(String rel) {{
                if (rel.isEmpty()) {{
                    return assetExists("www/index.html") ? "www/index.html" : null;
                }}
                if (rel.contains("..")) return null;
                if (assetExists("www/" + rel)) return "www/" + rel;
                if (rel.endsWith("/") && assetExists("www/" + rel + "index.html")) return "www/" + rel + "index.html";
                if (assetExists("www/" + rel + "/index.html")) return "www/" + rel + "/index.html";
                if (assetExists("www/" + rel + ".html")) return "www/" + rel + ".html";
                return null;
            }}

            private boolean assetExists(String fullPath) {{
                try (InputStream is = getAssets().open(fullPath)) {{
                    return true;
                }} catch (IOException ignored) {{
                    return false;
                }}
            }}

            private boolean hasExtension(String path) {{
                int slash = path.lastIndexOf('/');
                String seg = slash >= 0 ? path.substring(slash + 1) : path;
                return seg.contains(".");
            }}

            private WebResourceResponse openAsset(String fullPath, int status, String reason) {{
                try {{
                    InputStream is = getAssets().open(fullPath);
                    String mime = mimeFor(fullPath);
                    String enc = isTextMime(mime) ? "utf-8" : null;
                    return new WebResourceResponse(mime, enc, status, reason, null, is);
                }} catch (IOException e) {{
                    return new WebResourceResponse(
                        "text/plain",
                        "utf-8",
                        500,
                        "Internal Server Error",
                        null,
                        new ByteArrayInputStream(e.toString().getBytes(StandardCharsets.UTF_8))
                    );
                }}
            }}
"#
        )
    };

    let nav_handler = if cfg.open_external_links {
        format!(
            r#"
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {{
                Uri uri = request.getUrl();
                if (uri == null) return false;
                String scheme = uri.getScheme();
                if (scheme == null) return false;
                String lower = scheme.toLowerCase(Locale.ROOT);
                if (lower.equals("about") || lower.equals("data") || lower.equals("blob")) {{
                    return false;
                }}
                if (lower.equals("mailto") || lower.equals("tel")) {{
                    openExternal(uri);
                    return true;
                }}
                String host = uri.getHost();
                if (host != null && host.equalsIgnoreCase({allowed_host_lit})) {{
                    return false;
                }}
                if (lower.equals("http") || lower.equals("https")) {{
                    openExternal(uri);
                    return true;
                }}
                return false;
            }}
"#
        )
    } else {
        String::new()
    };

    let inject_imports = if cfg.inject_script.is_some() {
        "import java.io.ByteArrayOutputStream;\n"
    } else {
        ""
    };
    let inject_field = if cfg.inject_script.is_some() {
        "    private String injectJs;\n"
    } else {
        ""
    };
    let inject_load = if cfg.inject_script.is_some() {
        "        injectJs = loadInjectScript();\n"
    } else {
        ""
    };
    let inject_callback = if cfg.inject_script.is_some() {
        r#"
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                if (injectJs != null && !injectJs.isEmpty()) {
                    view.evaluateJavascript(injectJs, null);
                }
            }
"#
    } else {
        ""
    };
    let inject_loader_fn = if cfg.inject_script.is_some() {
        r#"
    private String loadInjectScript() {
        try (InputStream is = getAssets().open("sverust-inject.js");
             ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[4096];
            int n;
            while ((n = is.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (IOException ignored) {
            return null;
        }
    }
"#
    } else {
        ""
    };
    let media_imports = if cfg.allow_media {
        "import android.Manifest;\nimport android.content.pm.PackageManager;\nimport android.webkit.PermissionRequest;\nimport java.util.ArrayList;\n"
    } else {
        ""
    };
    let media_field = if cfg.allow_media {
        "    private static final int MEDIA_PERM_REQ = 1002;\n    private PermissionRequest pendingMediaRequest;\n"
    } else {
        ""
    };
    let media_chrome_cb = if cfg.allow_media {
        r#"
            @Override
            public void onPermissionRequest(PermissionRequest request) {
                ArrayList<String> need = new ArrayList<>();
                for (String res : request.getResources()) {
                    if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(res)
                            && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                        need.add(Manifest.permission.RECORD_AUDIO);
                    } else if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(res)
                            && checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
                        need.add(Manifest.permission.CAMERA);
                    }
                }
                if (need.isEmpty()) {
                    request.grant(request.getResources());
                } else {
                    if (pendingMediaRequest != null) {
                        pendingMediaRequest.deny();
                    }
                    pendingMediaRequest = request;
                    requestPermissions(need.toArray(new String[0]), MEDIA_PERM_REQ);
                }
            }
"#
    } else {
        ""
    };
    let media_perm_result = if cfg.allow_media {
        r#"
    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == MEDIA_PERM_REQ && pendingMediaRequest != null) {
            ArrayList<String> granted = new ArrayList<>();
            for (String res : pendingMediaRequest.getResources()) {
                if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(res)
                        && checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                    granted.add(res);
                } else if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(res)
                        && checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                    granted.add(res);
                } else if (!PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(res)
                        && !PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(res)) {
                    granted.add(res);
                }
            }
            if (granted.isEmpty()) {
                pendingMediaRequest.deny();
            } else {
                pendingMediaRequest.grant(granted.toArray(new String[0]));
            }
            pendingMediaRequest = null;
        }
    }
"#
    } else {
        ""
    };
    let media_destroy = if cfg.allow_media {
        "        if (pendingMediaRequest != null) {\n            pendingMediaRequest.deny();\n            pendingMediaRequest = null;\n        }\n"
    } else {
        ""
    };
    let bg_hex = cfg.bg_color.unwrap_or("#FFFFFF");
    let bg_setup = format!(
        "        int bgColor = Color.parseColor(\"{bg_hex}\");\n        webView.setBackgroundColor(bgColor);\n        getWindow().getDecorView().setBackgroundColor(bgColor);"
    );
    let bar_colors = if !cfg.fullscreen && cfg.bg_color.is_some() {
        format!(
            "\n        getWindow().setStatusBarColor(bgColor);\n        getWindow().setNavigationBarColor(bgColor);"
        )
    } else {
        String::new()
    };
    let user_agent_line = match cfg.user_agent {
        Some(ua) => format!(
            "\n        settings.setUserAgentString({});",
            java_string_literal(ua)
        ),
        None => String::new(),
    };
    let ptr_import = if cfg.pull_to_refresh {
        "import android.view.MotionEvent;\nimport android.widget.Toast;\n"
    } else {
        ""
    };
    let ptr_block = if cfg.pull_to_refresh {
        r#"
        final float[] ptrStartY = new float[] { -1f };
        final float ptrThreshold = 150f * getResources().getDisplayMetrics().density;
        webView.setOnTouchListener((v, ev) -> {
            int action = ev.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN) {
                ptrStartY[0] = v.getScrollY() == 0 ? ev.getY() : -1f;
            } else if (action == MotionEvent.ACTION_UP && ptrStartY[0] >= 0f) {
                float delta = ev.getY() - ptrStartY[0];
                ptrStartY[0] = -1f;
                if (delta >= ptrThreshold && v.getScrollY() == 0) {
                    Toast.makeText(this, "Refreshing...", Toast.LENGTH_SHORT).show();
                    webView.reload();
                }
            } else if (action == MotionEvent.ACTION_CANCEL) {
                ptrStartY[0] = -1f;
            }
            return false;
        });
"#
    } else {
        ""
    };
    let sys_bottom_expr = if cfg.fullscreen {
        "0"
    } else {
        "rootInsets.getInsets(WindowInsets.Type.systemBars()).bottom"
    };
    let insets_body = if cfg.fullscreen {
        r#"            int bottom = 0;
            if (Build.VERSION.SDK_INT >= 30) {
                bottom = insets.getInsets(WindowInsets.Type.ime()).bottom;
            } else {
                android.graphics.Rect r = new android.graphics.Rect();
                v.getWindowVisibleDisplayFrame(r);
                int keypad = v.getRootView().getHeight() - r.bottom;
                bottom = keypad > v.getRootView().getHeight() * 0.15 ? keypad : 0;
            }
            applyWebViewMargins(0, 0, 0, bottom);
            return Build.VERSION.SDK_INT >= 30 ? WindowInsets.CONSUMED : insets.consumeSystemWindowInsets();"#
    } else {
        r#"            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets sys = insets.getInsets(WindowInsets.Type.systemBars());
                int imeBottom = insets.getInsets(WindowInsets.Type.ime()).bottom;
                applyWebViewMargins(sys.left, sys.top, sys.right, Math.max(sys.bottom, imeBottom));
                return WindowInsets.CONSUMED;
            } else {
                android.graphics.Rect r = new android.graphics.Rect();
                v.getWindowVisibleDisplayFrame(r);
                int keypad = v.getRootView().getHeight() - r.bottom;
                int bottom = keypad > v.getRootView().getHeight() * 0.15
                    ? keypad
                    : insets.getSystemWindowInsetBottom();
                applyWebViewMargins(
                    insets.getSystemWindowInsetLeft(),
                    insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(),
                    bottom
                );
                return insets.consumeSystemWindowInsets();
            }"#
    };

    format!(
        r#"package {pkg};

import android.app.Activity;
import android.app.DownloadManager;
import android.content.ClipData;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.view.View;
import android.view.WindowInsets;
{ptr_import}import android.webkit.CookieManager;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
{media_imports}import java.io.ByteArrayInputStream;
{inject_imports}import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

public class MainActivity extends Activity {{
    private static final int FILE_CHOOSER_REQ = 1001;
    private WebView webView;
    private ValueCallback<Uri[]> filePathCallback;
{media_field}{inject_field}
    @Override
    protected void onCreate(Bundle savedInstanceState) {{
        super.onCreate(savedInstanceState);
        webView = new WebView(this);
{bg_setup}{bar_colors}
{inject_load}
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setDatabaseEnabled(true);
        settings.setMediaPlaybackRequiresUserGesture(false);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);{user_agent_line}
{mixed_content}

        webView.setWebViewClient(new WebViewClient() {{{intercept_method}{nav_handler}{inject_callback}
        }});

        webView.setWebChromeClient(new WebChromeClient() {{
            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {{
                if (filePathCallback != null) {{
                    filePathCallback.onReceiveValue(null);
                    filePathCallback = null;
                }}
                filePathCallback = callback;
                Intent intent;
                try {{
                    intent = params.createIntent();
                }} catch (Exception e) {{
                    intent = new Intent(Intent.ACTION_GET_CONTENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("*/*");
                }}
                if (params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) {{
                    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                }}
                try {{
                    startActivityForResult(intent, FILE_CHOOSER_REQ);
                    return true;
                }} catch (Exception e) {{
                    filePathCallback = null;
                    return false;
                }}
            }}
{media_chrome_cb}        }});

        webView.setDownloadListener((url, userAgent, contentDisposition, mimeType, contentLength) -> {{
            if (url == null) return;
            Uri uri = Uri.parse(url);
            String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.ROOT);
            if (!scheme.equals("http") && !scheme.equals("https")) {{
                openExternal(uri);
                return;
            }}
            try {{
                DownloadManager.Request req = new DownloadManager.Request(uri);
                String cookie = CookieManager.getInstance().getCookie(url);
                if (cookie != null) req.addRequestHeader("Cookie", cookie);
                if (userAgent != null) req.addRequestHeader("User-Agent", userAgent);
                String filename = URLUtil.guessFileName(url, contentDisposition, mimeType);
                req.setMimeType(mimeType);
                req.setTitle(filename);
                req.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                req.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, filename);
                DownloadManager dm = (DownloadManager) getSystemService(DOWNLOAD_SERVICE);
                if (dm != null) dm.enqueue(req);
            }} catch (Exception e) {{
                openExternal(uri);
            }}
        }});

        setContentView(webView);
{ptr_block}        if (Build.VERSION.SDK_INT >= 30) {{
            getWindow().setDecorFitsSystemWindows(false);
        }}
        View contentParent = (View) webView.getParent();
        contentParent.setOnApplyWindowInsetsListener((v, insets) -> {{
{insets_body}
        }});
        // Fallback for OEM skins where fullscreen suppresses OnApplyWindowInsetsListener on keyboard open.
        final View decorRoot = getWindow().getDecorView();
        decorRoot.getViewTreeObserver().addOnGlobalLayoutListener(() -> {{
            if (webView == null) return;
            android.graphics.Rect r = new android.graphics.Rect();
            decorRoot.getWindowVisibleDisplayFrame(r);
            int totalH = decorRoot.getHeight();
            int keypad = totalH - r.bottom;
            boolean imeOpen = keypad > totalH * 0.15;
            int targetBottom = imeOpen ? keypad : 0;
            if (Build.VERSION.SDK_INT >= 30) {{
                WindowInsets rootInsets = decorRoot.getRootWindowInsets();
                if (rootInsets != null) {{
                    int imeB = rootInsets.getInsets(WindowInsets.Type.ime()).bottom;
                    int sysB = {sys_bottom_expr};
                    targetBottom = Math.max(sysB, imeB > 0 ? imeB : targetBottom);
                }}
            }}
            android.view.ViewGroup.MarginLayoutParams cur =
                (android.view.ViewGroup.MarginLayoutParams) webView.getLayoutParams();
            if (cur != null && cur.bottomMargin != targetBottom) {{
                cur.bottomMargin = targetBottom;
                webView.setLayoutParams(cur);
            }}
        }});
        contentParent.requestApplyInsets();
{fullscreen_block}
        if (savedInstanceState != null) {{
            webView.restoreState(savedInstanceState);
        }} else {{
            webView.loadUrl({start_url_lit});
        }}
    }}

    private void applyWebViewMargins(int left, int top, int right, int bottom) {{
        if (webView == null) return;
        android.view.ViewGroup.MarginLayoutParams lp =
            (android.view.ViewGroup.MarginLayoutParams) webView.getLayoutParams();
        if (lp == null) return;
        if (lp.leftMargin != left || lp.topMargin != top || lp.rightMargin != right || lp.bottomMargin != bottom) {{
            lp.setMargins(left, top, right, bottom);
            webView.setLayoutParams(lp);
        }}
    }}

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {{
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != FILE_CHOOSER_REQ || filePathCallback == null) {{
            return;
        }}
        Uri[] results = null;
        if (resultCode == RESULT_OK && data != null) {{
            ClipData clip = data.getClipData();
            if (clip != null && clip.getItemCount() > 0) {{
                results = new Uri[clip.getItemCount()];
                for (int i = 0; i < clip.getItemCount(); i++) {{
                    results[i] = clip.getItemAt(i).getUri();
                }}
            }} else {{
                results = WebChromeClient.FileChooserParams.parseResult(resultCode, data);
            }}
        }}
        filePathCallback.onReceiveValue(results);
        filePathCallback = null;
    }}
{media_perm_result}{inject_loader_fn}
    private void openExternal(Uri uri) {{
        try {{
            Intent intent = new Intent(Intent.ACTION_VIEW, uri);
            startActivity(intent);
        }} catch (Exception ignored) {{}}
    }}

    private static String mimeFor(String path) {{
        String lower = path.toLowerCase(Locale.ROOT);
        if (lower.endsWith(".html") || lower.endsWith(".htm")) return "text/html";
        if (lower.endsWith(".js") || lower.endsWith(".mjs")) return "text/javascript";
        if (lower.endsWith(".css")) return "text/css";
        if (lower.endsWith(".json")) return "application/json";
        if (lower.endsWith(".webmanifest")) return "application/manifest+json";
        if (lower.endsWith(".svg")) return "image/svg+xml";
        if (lower.endsWith(".png")) return "image/png";
        if (lower.endsWith(".jpg") || lower.endsWith(".jpeg")) return "image/jpeg";
        if (lower.endsWith(".gif")) return "image/gif";
        if (lower.endsWith(".webp")) return "image/webp";
        if (lower.endsWith(".ico")) return "image/x-icon";
        if (lower.endsWith(".woff2")) return "font/woff2";
        if (lower.endsWith(".woff")) return "font/woff";
        if (lower.endsWith(".ttf")) return "font/ttf";
        if (lower.endsWith(".wasm")) return "application/wasm";
        if (lower.endsWith(".txt")) return "text/plain";
        if (lower.endsWith(".xml")) return "application/xml";
        if (lower.endsWith(".pdf")) return "application/pdf";
        if (lower.endsWith(".mp4")) return "video/mp4";
        if (lower.endsWith(".webm")) return "video/webm";
        if (lower.endsWith(".mp3")) return "audio/mpeg";
        return "application/octet-stream";
    }}

    private static boolean isTextMime(String mime) {{
        return mime.startsWith("text/")
            || mime.equals("application/json")
            || mime.equals("application/xml")
            || mime.equals("application/manifest+json")
            || mime.equals("image/svg+xml");
    }}

{focus_block}
    @Override
    protected void onSaveInstanceState(Bundle outState) {{
        super.onSaveInstanceState(outState);
        if (webView != null) webView.saveState(outState);
    }}

    @Override
    protected void onResume() {{
        super.onResume();
        if (webView != null) webView.onResume();
    }}

    @Override
    protected void onPause() {{
        if (webView != null) webView.onPause();
        super.onPause();
    }}

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {{
        if (webView != null && webView.canGoBack()) {{
            webView.goBack();
        }} else {{
            super.onBackPressed();
        }}
    }}

    @Override
    protected void onDestroy() {{
{media_destroy}        if (filePathCallback != null) {{
            filePathCallback.onReceiveValue(null);
            filePathCallback = null;
        }}
        if (webView != null) {{
            webView.destroy();
            webView = null;
        }}
        super.onDestroy();
    }}
}}
"#,
        pkg = cfg.package_id,
        start_url_lit = java_string_literal(start_url),
    )
}

fn extract_host(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    }
}

fn ensure_debug_keystore() -> Result<(PathBuf, String, String), String> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir)
    };
    let dir = base.join("sverust-android");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create `{}`: {e}", dir.display()))?;
    let ks = dir.join("debug.keystore");
    if !ks.is_file() {
        let keytool = find_jdk_tool("keytool")
            .ok_or_else(|| "missing `keytool` (install JDK 17+ or set JAVA_HOME)".to_string())?;
        let status = Command::new(&keytool)
            .args([
                "-genkeypair",
                "-v",
                "-keystore",
                &ks.to_string_lossy(),
                "-storepass",
                "android",
                "-alias",
                "androiddebugkey",
                "-keypass",
                "android",
                "-keyalg",
                "RSA",
                "-keysize",
                "2048",
                "-validity",
                "10000",
                "-dname",
                "CN=Sverust Debug,O=Sverust,C=US",
            ])
            .status()
            .map_err(|e| format!("failed to run keytool: {e}"))?;
        if !status.success() {
            return Err(format!("`keytool -genkeypair` exited with {status}"));
        }
    }
    Ok((ks, "android".to_string(), "androiddebugkey".to_string()))
}

fn run_checked(mut cmd: Command, label: &str) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("failed to launch `{label}`: {e}"))?;
    if !status.success() {
        return Err(format!("`{label}` exited with {status}"));
    }
    Ok(())
}

fn collect_class_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_class_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("class") {
            out.push(p);
        }
    }
}

pub fn build_apk(cfg: &AndroidPackConfig<'_>, out_dir: Option<&Path>) -> Result<PathBuf, String> {
    validate_package_id(cfg.package_id)?;
    let sdk = find_android_sdk().ok_or_else(|| {
        "Android SDK with build-tools (`aapt2`, `d8`, `zipalign`, `apksigner`) and `platforms/android-*/android.jar` not found; set `ANDROID_HOME` or install Android SDK.".to_string()
    })?;
    let javac = find_jdk_tool("javac")
        .ok_or_else(|| "missing `javac` (install JDK 17+ or set JAVA_HOME)".to_string())?;
    let jar_tool = find_jdk_tool("jar")
        .ok_or_else(|| "missing `jar` (install JDK 17+ or set JAVA_HOME)".to_string())?;

    let aapt2 = find_in_dir(&sdk.build_tools, "aapt2").unwrap();
    let d8 = find_in_dir(&sdk.build_tools, "d8").unwrap();
    let zipalign = find_in_dir(&sdk.build_tools, "zipalign").unwrap();
    let apksigner = find_in_dir(&sdk.build_tools, "apksigner").unwrap();

    let work_dir = std::env::temp_dir()
        .join("sverust-pack")
        .join(format!("{}-android", cfg.bin_name));
    if work_dir.exists() {
        let _ = std::fs::remove_dir_all(&work_dir);
    }

    let res_dir = work_dir.join("res");
    let values_dir = res_dir.join("values");
    let assets_dir = work_dir.join("assets");
    let gen_dir = work_dir.join("gen");
    let classes_dir = work_dir.join("classes");
    let dex_dir = work_dir.join("dex");
    let pkg_rel = cfg.package_id.replace('.', "/");
    let src_dir = work_dir.join("src").join(&pkg_rel);

    for d in [&values_dir, &assets_dir, &gen_dir, &classes_dir, &dex_dir, &src_dir] {
        std::fs::create_dir_all(d)
            .map_err(|e| format!("failed to create `{}`: {e}", d.display()))?;
    }

    // 1. Icons, manifest, strings, Java source, and web assets
    icon::write_android_icon_assets(
        &res_dir,
        cfg.custom_icon,
        cfg.bg_color.unwrap_or("#181A20"),
        cfg.adaptive_icon,
    )?;
    let manifest_path = work_dir.join("AndroidManifest.xml");
    std::fs::write(&manifest_path, render_manifest(cfg, sdk.target_api))
        .map_err(|e| format!("failed to write AndroidManifest.xml: {e}"))?;
    std::fs::write(values_dir.join("strings.xml"), render_strings_xml(cfg.title))
        .map_err(|e| format!("failed to write strings.xml: {e}"))?;
    let java_path = src_dir.join("MainActivity.java");
    std::fs::write(&java_path, render_main_activity_java(cfg))
        .map_err(|e| format!("failed to write MainActivity.java: {e}"))?;

    if cfg.remote_url.is_none() {
        let www_dir = assets_dir.join("www");
        for f in cfg.files {
            let rel = f.url_path.trim_start_matches('/');
            let dest = www_dir.join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create `{}`: {e}", parent.display()))?;
            }
            std::fs::copy(&f.abs_path, &dest).map_err(|e| {
                format!("failed to copy `{}` to `{}`: {e}", f.abs_path, dest.display())
            })?;
        }
    }
    let has_assets_dir = (cfg.remote_url.is_none() && !cfg.files.is_empty()) || cfg.inject_script.is_some();
    if let Some(script) = cfg.inject_script {
        std::fs::write(assets_dir.join("sverust-inject.js"), script)
            .map_err(|e| format!("failed to write assets/sverust-inject.js: {e}"))?;
    }

    // 2. Compile & link resources with aapt2
    let compiled_res = work_dir.join("compiled_res.zip");
    let mut cmd = Command::new(&aapt2);
    cmd.args(["compile", "--dir"])
        .arg(&res_dir)
        .arg("-o")
        .arg(&compiled_res);
    run_checked(cmd, "aapt2 compile")?;

    let unsigned_apk = work_dir.join("unsigned.apk");
    let mut cmd = Command::new(&aapt2);
    cmd.arg("link")
        .arg("-o")
        .arg(&unsigned_apk)
        .arg("-I")
        .arg(&sdk.platform_jar)
        .arg("--manifest")
        .arg(&manifest_path)
        .arg("--java")
        .arg(&gen_dir);
    // Note: assets/ is added via `jar uf` below instead of `aapt2 -A` because
    // Windows `aapt2` writes backslash separators (`assets/www\index.html`)
    // that Android's AssetManager cannot open.
    cmd.arg(&compiled_res).arg("--auto-add-overlay");
    run_checked(cmd, "aapt2 link")?;

    // 3. Compile Java sources
    let r_java = gen_dir.join(&pkg_rel).join("R.java");
    let mut cmd = Command::new(&javac);
    cmd.args(["-source", "8", "-target", "8", "-Xlint:-options", "-cp"])
        .arg(&sdk.platform_jar)
        .arg("-d")
        .arg(&classes_dir)
        .arg(&r_java)
        .arg(&java_path);
    run_checked(cmd, "javac")?;

    // 4. Convert .class files to classes.dex via d8
    let mut class_files = Vec::new();
    collect_class_files(&classes_dir, &mut class_files);
    if class_files.is_empty() {
        return Err("javac produced no `.class` files".into());
    }
    let mut cmd = Command::new(&d8);
    cmd.arg("--lib")
        .arg(&sdk.platform_jar)
        .args(["--min-api", "24", "--output"])
        .arg(&dex_dir);
    for cf in &class_files {
        cmd.arg(cf);
    }
    run_checked(cmd, "d8")?;

    // 5. Add classes.dex (and assets/ with POSIX `/` separators) into unsigned.apk via JDK `jar`
    let mut cmd = Command::new(&jar_tool);
    cmd.arg("uf")
        .arg(&unsigned_apk)
        .arg("-C")
        .arg(&dex_dir)
        .arg("classes.dex");
    if has_assets_dir {
        cmd.arg("-C").arg(&work_dir).arg("assets");
    }
    run_checked(cmd, "jar uf")?;

    // 6. Zipalign (4-byte page alignment)
    let aligned_apk = work_dir.join("aligned.apk");
    let mut cmd = Command::new(&zipalign);
    cmd.args(["-f", "-p", "4"])
        .arg(&unsigned_apk)
        .arg(&aligned_apk);
    run_checked(cmd, "zipalign")?;

    // 7. Sign APK
    let (ks_path, ks_pass, ks_alias) = if let Some(custom_ks) = cfg.keystore {
        if !custom_ks.is_file() {
            return Err(format!("keystore `{}` does not exist", custom_ks.display()));
        }
        let pass = cfg
            .ks_pass
            .map(str::to_string)
            .or_else(|| std::env::var("SVERUST_KS_PASS").ok().filter(|s| !s.is_empty()))
            .ok_or_else(|| {
                "`--ks-pass <PASS>` (or `SVERUST_KS_PASS` env var) is required with `--keystore`"
                    .to_string()
            })?;
        let alias = cfg.ks_alias.unwrap_or("key0");
        (custom_ks.to_path_buf(), pass, alias.to_string())
    } else {
        ensure_debug_keystore()?
    };

    let signed_apk = work_dir.join(format!("{}.apk", cfg.bin_name));
    let mut cmd = Command::new(&apksigner);
    cmd.arg("sign")
        .arg("--ks")
        .arg(&ks_path)
        .arg("--ks-pass")
        .arg(format!("pass:{ks_pass}"))
        .arg("--ks-key-alias")
        .arg(&ks_alias)
        .arg("--out")
        .arg(&signed_apk)
        .arg(&aligned_apk);
    run_checked(cmd, "apksigner sign")?;

    if let Some(dir) = out_dir {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create `--out` directory `{}`: {e}", dir.display()))?;
        let dest = dir.join(format!("{}.apk", cfg.bin_name));
        std::fs::copy(&signed_apk, &dest)
            .map_err(|e| format!("failed to copy APK to `{}`: {e}", dest.display()))?;
        return Ok(dest);
    }
    Ok(signed_apk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_validates_package_ids() {
        assert_eq!(default_package_id("AriaNg"), "com.sverust.ariang");
        assert_eq!(default_package_id("123-app"), "com.sverust.app_123_app");
        assert!(validate_package_id("com.sverust.ariang").is_ok());
        assert!(validate_package_id("in.karmukil.my_app").is_ok());
        assert!(validate_package_id("invalid").is_err());
        assert!(validate_package_id("com.1bad.app").is_err());
    }

    #[test]
    fn renders_fullscreen_and_cleartext_manifest() {
        let cfg = AndroidPackConfig {
            bin_name: "ariang",
            title: "AriaNg & Co",
            package_id: "com.sverust.ariang",
            version_name: "1.0.0",
            version_code: 1,
            files: &[],
            remote_url: None,
            spa_fallback: false,
            fullscreen: true,
            cleartext: true,
            open_external_links: true,
            allow_media: false,
            orientation: None,
            bg_color: None,
            user_agent: None,
            pull_to_refresh: false,
            inject_script: None,
            custom_icon: None,
            adaptive_icon: true,
            keystore: None,
            ks_pass: None,
            ks_alias: None,
        };
        let manifest = render_manifest(&cfg, 35);
        assert!(manifest.contains("Theme.DeviceDefault.NoActionBar.Fullscreen"));
        assert!(manifest.contains("usesCleartextTraffic=\"true\""));
        assert!(manifest.contains("windowSoftInputMode=\"adjustResize\""));
        assert!(!manifest.contains("RECORD_AUDIO"));
        assert!(!manifest.contains("screenOrientation"));
        let java = render_main_activity_java(&cfg);
        assert!(java.contains("onShowFileChooser"));
        assert!(java.contains("setDownloadListener"));
        assert!(java.contains("applyWebViewMargins"));
        assert!(java.contains("setDecorFitsSystemWindows"));
        assert!(!java.contains("loadInjectScript"));
        assert!(!java.contains("onPermissionRequest"));
        assert!(!java.contains("setUserAgentString"));
        assert!(!java.contains("setOnTouchListener"));
        let mut with_opts = cfg;
        with_opts.inject_script = Some("console.log('hi');");
        with_opts.allow_media = true;
        with_opts.orientation = Some("portrait");
        with_opts.bg_color = Some("#0E1015");
        with_opts.user_agent = Some("SverustBot/1.0");
        with_opts.pull_to_refresh = true;
        let manifest_opts = render_manifest(&with_opts, 35);
        assert!(manifest_opts.contains("RECORD_AUDIO"));
        assert!(manifest_opts.contains("screenOrientation=\"portrait\""));
        let java_inj = render_main_activity_java(&with_opts);
        assert!(java_inj.contains("loadInjectScript"));
        assert!(java_inj.contains("onPageFinished"));
        assert!(java_inj.contains("onPermissionRequest"));
        assert!(java_inj.contains("#0E1015"));
        assert!(java_inj.contains("SverustBot/1.0"));
        assert!(java_inj.contains("setOnTouchListener"));
        assert_eq!(
            render_strings_xml("AriaNg & Co"),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <string name=\"app_name\">AriaNg &amp; Co</string>\n</resources>\n"
        );
    }
}
