use crate::config::Config;
use std::fs;
use std::path::{Path, PathBuf};
use tao::window::Window;
use wry::http::Response;
use wry::{WebContext, WebView, WebViewBuilder};

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

pub fn build_webview(
    window: &Window,
    theme_dir: &Path,
    cache_dir: &Path,
    cfg: &Config,
) -> Result<(WebView, WebContext), String> {
    let _ = fs::create_dir_all(cache_dir);
    let mut web_context = WebContext::new(Some(cache_dir.to_path_buf()));
    let theme_root = theme_dir.to_path_buf();
    let init_script = build_properties_script(cfg);

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_custom_protocol("theme".into(), move |_id, request| {
            let req_path = request.uri().path().trim_start_matches('/');
            let rel = if req_path.is_empty() {
                "index.html"
            } else {
                req_path
            };

            let mut target = PathBuf::from(&theme_root);
            for comp in Path::new(rel).components() {
                if let std::path::Component::Normal(seg) = comp {
                    target.push(seg);
                }
            }

            match fs::read(&target) {
                Ok(bytes) => Response::builder()
                    .status(200)
                    .header("Content-Type", mime_for_path(&target))
                    .header("Access-Control-Allow-Origin", "*")
                    .body(bytes.into())
                    .unwrap(),
                Err(_) => Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(b"Not found".to_vec().into())
                    .unwrap(),
            }
        })
        .with_url("http://theme.localhost/index.html")
        .with_initialization_script(&init_script)
        .with_transparent(false)
        .build(window)
        .map_err(|e| format!("WebView build error: {e}"))?;

    Ok((webview, web_context))
}

pub fn build_properties_json(cfg: &Config) -> serde_json::Value {
    serde_json::json!({
        "schemecolor": { "value": cfg.accent_color },
        "use24h": { "value": cfg.use24h },
        "showseconds": { "value": cfg.show_seconds },
        "persiandigits": { "value": cfg.persian_digits },
        "showcalendargrid": { "value": cfg.show_calendar_grid },
        "showgregorian": { "value": cfg.show_gregorian },
        "showweather": { "value": cfg.show_weather },
        "enableanimations": { "value": cfg.enable_animations },
        "parallax": { "value": cfg.parallax }
    })
}

pub fn build_properties_script(cfg: &Config) -> String {
    let props = build_properties_json(cfg);
    format!(
        "window.addEventListener('DOMContentLoaded', () => {{ \
            if (window.wallpaperPropertyListener && window.wallpaperPropertyListener.applyUserProperties) {{ \
                window.wallpaperPropertyListener.applyUserProperties({}); \
            }} \
        }});",
        props
    )
}

pub fn apply_live_properties(webview: &WebView, cfg: &Config) {
    let props = build_properties_json(cfg);
    let js = format!(
        "if (window.wallpaperPropertyListener && window.wallpaperPropertyListener.applyUserProperties) {{ \
            window.wallpaperPropertyListener.applyUserProperties({}); \
        }}",
        props
    );
    let _ = webview.evaluate_script(&js);
}

pub fn set_paused(webview: &WebView, paused: bool) {
    let js = format!(
        "if (window.wallpaperPropertyListener && window.wallpaperPropertyListener.setPaused) {{ \
            window.wallpaperPropertyListener.setPaused({}); \
        }}",
        paused
    );
    let _ = webview.evaluate_script(&js);
}
