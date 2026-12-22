use crate::config::Config;
use std::collections::hash_map::DefaultHasher;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tao::window::Window;
use wry::http::Response;
use wry::{WebContext, WebView, WebViewBuilder};

const MAX_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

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
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogg" | "ogv" => "video/ogg",
        _ => "application/octet-stream",
    }
}

fn serve_video_with_range(video_path: &Path, range_header: Option<&str>) -> Response<std::borrow::Cow<'static, [u8]>> {
    let mut file = match File::open(video_path) {
        Ok(f) => f,
        Err(_) => {
            return Response::builder()
                .status(404)
                .header("Content-Type", "text/plain; charset=utf-8")
                .body(b"Video not found".to_vec().into())
                .unwrap();
        }
    };

    let total_len = match file.metadata() {
        Ok(m) => m.len(),
        Err(_) => 0,
    };
    if total_len == 0 {
        return Response::builder()
            .status(404)
            .body(b"Empty video".to_vec().into())
            .unwrap();
    }

    let mime = mime_for_path(video_path);

    if let Some(rh) = range_header {
        if let Some(spec) = rh.strip_prefix("bytes=") {
            let first_range = spec.split(',').next().unwrap_or("").trim();
            let mut parts = first_range.split('-');
            let start_str = parts.next().unwrap_or("");
            let end_str = parts.next().unwrap_or("");

            let start: u64 = start_str.parse().unwrap_or(0).min(total_len.saturating_sub(1));
            let requested_end: u64 = if end_str.is_empty() {
                (start + MAX_CHUNK_BYTES - 1).min(total_len - 1)
            } else {
                end_str
                    .parse::<u64>()
                    .unwrap_or(total_len - 1)
                    .min(start + MAX_CHUNK_BYTES - 1)
                    .min(total_len - 1)
            };

            let chunk_len = requested_end.saturating_sub(start) + 1;
            let mut buf = vec![0u8; chunk_len as usize];
            if file.seek(SeekFrom::Start(start)).is_ok() && file.read_exact(&mut buf).is_ok() {
                return Response::builder()
                    .status(206)
                    .header("Content-Type", mime)
                    .header("Accept-Ranges", "bytes")
                    .header("Content-Range", format!("bytes {start}-{requested_end}/{total_len}"))
                    .header("Content-Length", chunk_len.to_string())
                    .header("Cache-Control", "no-store")
                    .body(buf.into())
                    .unwrap();
            }
        }
    }

    // Fallback: return first chunk or whole file if small
    let read_len = total_len.min(MAX_CHUNK_BYTES);
    let mut buf = vec![0u8; read_len as usize];
    let _ = file.read_exact(&mut buf);
    if read_len < total_len {
        Response::builder()
            .status(206)
            .header("Content-Type", mime)
            .header("Accept-Ranges", "bytes")
            .header("Content-Range", format!("bytes 0-{}/{total_len}", read_len - 1))
            .header("Content-Length", read_len.to_string())
            .header("Cache-Control", "no-store")
            .body(buf.into())
            .unwrap()
    } else {
        Response::builder()
            .status(200)
            .header("Content-Type", mime)
            .header("Accept-Ranges", "bytes")
            .header("Content-Length", total_len.to_string())
            .header("Cache-Control", "no-store")
            .body(buf.into())
            .unwrap()
    }
}

fn media_kind_for_path(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" | "webm" | "mov" | "ogg" | "ogv" => "video",
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif" | "avif" => "image",
        _ => "",
    }
}

fn serve_image(image_path: &Path) -> Response<std::borrow::Cow<'static, [u8]>> {
    match fs::read(image_path) {
        Ok(bytes) => Response::builder()
            .status(200)
            .header("Content-Type", mime_for_path(image_path))
            .header("Cache-Control", "no-store")
            .body(bytes.into())
            .unwrap(),
        Err(_) => Response::builder()
            .status(404)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(b"Image not found".to_vec().into())
            .unwrap(),
    }
}

pub fn build_webview(
    window: &Window,
    theme_dir: &Path,
    cache_dir: &Path,
    cfg: &Config,
    media_path_shared: Arc<RwLock<String>>,
) -> Result<(WebView, WebContext), String> {
    let _ = fs::create_dir_all(cache_dir);
    let mut web_context = WebContext::new(Some(cache_dir.to_path_buf()));
    let theme_root = theme_dir.to_path_buf();
    let init_script = build_properties_script(cfg);

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_custom_protocol("theme".into(), move |_id, request| {
            let req_path = request.uri().path().trim_start_matches('/');
            if req_path == "__bg_media" || req_path == "__bg_video" {
                let path_str = media_path_shared
                    .read()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                if media_kind_for_path(&path_str) == "image" {
                    return serve_image(Path::new(&path_str));
                }
                let range_hdr = request
                    .headers()
                    .get("range")
                    .and_then(|v| v.to_str().ok());
                return serve_video_with_range(Path::new(&path_str), range_hdr);
            }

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

fn media_url_for_config(cfg: &Config) -> String {
    if !cfg.media_enabled || cfg.media_path.trim().is_empty() {
        return String::new();
    }
    let mut hasher = DefaultHasher::new();
    cfg.media_path.hash(&mut hasher);
    format!("http://theme.localhost/__bg_media?v={:x}", hasher.finish())
}

pub fn build_properties_json(cfg: &Config) -> serde_json::Value {
    let kind = if cfg.media_enabled && !cfg.media_path.trim().is_empty() {
        media_kind_for_path(&cfg.media_path)
    } else {
        ""
    };
    serde_json::json!({
        "schemecolor": { "value": cfg.accent_color },
        "use24h": { "value": cfg.use24h },
        "showseconds": { "value": cfg.show_seconds },
        "persiandigits": { "value": cfg.persian_digits },
        "showcalendargrid": { "value": cfg.show_calendar_grid },
        "hijrioffset": { "value": cfg.hijri_offset },
        "showgregorian": { "value": cfg.show_gregorian },
        "showweather": { "value": cfg.show_weather },
        "weatheroverride": { "value": cfg.weather_override },
        "showsunmoon": { "value": cfg.show_sun_moon },
        "showpollution": { "value": cfg.show_pollution },
        "enableanimations": { "value": cfg.enable_animations },
        "parallax": { "value": cfg.parallax },
        "mediaenabled": { "value": !kind.is_empty() },
        "mediakind": { "value": kind },
        "mediaurl": { "value": media_url_for_config(cfg) },
        "mediadim": { "value": cfg.media_dim }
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
