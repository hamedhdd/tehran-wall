use crate::config::Config;
use crate::desktop::DisplayInfo;
use crate::AppEvent;
use serde::Deserialize;
use std::path::Path;
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder, WindowId};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use wry::{WebContext, WebView, WebViewBuilder};

pub struct SettingsWindow {
    pub window: Window,
    pub webview: WebView,
    pub _web_context: WebContext,
}

impl SettingsWindow {
    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn set_media_path(&self, path: &str) {
        if let Ok(json_path) = serde_json::to_string(path) {
            let js = format!(
                "document.getElementById('media_path').value = {json_path}; \
                 document.getElementById('media_enabled').checked = true;"
            );
            let _ = self.webview.evaluate_script(&js);
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SettingsIpc {
    Save { config: Config },
    BrowseMedia,
}

pub fn pick_media_file() -> Option<String> {
    let filter: Vec<u16> = "Images & Videos (*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp4;*.webm;*.mov;*.m4v)\0*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp4;*.webm;*.mov;*.m4v\0Images (*.jpg;*.jpeg;*.png;*.webp;*.bmp)\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0Videos (*.mp4;*.webm;*.mov;*.m4v)\0*.mp4;*.webm;*.mov;*.m4v\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Select Background Image or Video\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW::default();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = HWND::default();
    ofn.lpstrFilter = PCWSTR(filter.as_ptr());
    ofn.lpstrFile = PWSTR(file_buf.as_mut_ptr());
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = PCWSTR(title.as_ptr());
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    unsafe {
        if GetOpenFileNameW(&mut ofn).as_bool() {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let s = String::from_utf16_lossy(&file_buf[..len]);
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

pub fn open_settings_window(
    target: &EventLoopWindowTarget<AppEvent>,
    cache_dir: &Path,
    cfg: &Config,
    displays: &[DisplayInfo],
    proxy: EventLoopProxy<AppEvent>,
) -> Result<SettingsWindow, String> {
    let window = WindowBuilder::new()
        .with_title("Tehran Wall Settings")
        .with_inner_size(LogicalSize::new(540.0, 720.0))
        .with_resizable(true)
        .build(target)
        .map_err(|e| format!("Settings window error: {e}"))?;

    let mut web_context = WebContext::new(Some(cache_dir.join("settings")));
    let html = build_settings_html(cfg, displays);

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_html(&html)
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<SettingsIpc>(req.body()) {
                match msg {
                    SettingsIpc::Save { config } => {
                        let _ = proxy.send_event(AppEvent::SaveSettings(config));
                    }
                    SettingsIpc::BrowseMedia => {
                        let _ = proxy.send_event(AppEvent::BrowseMedia);
                    }
                }
            }
        })
        .build(&window)
        .map_err(|e| format!("Settings webview error: {e}"))?;

    Ok(SettingsWindow {
        window,
        webview,
        _web_context: web_context,
    })
}

fn rgb_norm_to_hex(norm: &str) -> String {
    let parts: Vec<f32> = norm.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    if parts.len() >= 3 {
        let r = (parts[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (parts[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (parts[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        return format!("#{r:02x}{g:02x}{b:02x}");
    }
    "#3b82f6".to_string()
}

fn build_settings_html(cfg: &Config, displays: &[DisplayInfo]) -> String {
    let cfg_json = serde_json::to_string(cfg).unwrap_or_else(|_| "{}".to_string());
    let disp_json = serde_json::to_string(displays).unwrap_or_else(|_| "[]".to_string());
    let hex_color = rgb_norm_to_hex(&cfg.accent_color);

    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Tehran Wall Settings</title>
<style>
  :root {{
    --bg: #0f131a;
    --surface: #171c26;
    --border: rgba(248, 250, 252, 0.08);
    --text: #f1f5f9;
    --text-muted: #94a3b8;
    --accent: #3b82f6;
    --accent-hover: #2563eb;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 20px;
    background: var(--bg);
    color: var(--text);
    font-family: "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
    font-size: 13.5px;
    line-height: 1.45;
    user-select: none;
  }}
  h1 {{
    margin: 0 0 4px;
    font-size: 18px;
    font-weight: 600;
  }}
  .sub {{
    margin: 0 0 16px;
    color: var(--text-muted);
    font-size: 12.5px;
  }}
  .section {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 16px;
    margin-bottom: 12px;
  }}
  .section-title {{
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
    margin: 0 0 10px;
  }}
  .row {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 0;
  }}
  .row + .row {{
    border-top: 1px solid rgba(248, 250, 252, 0.05);
  }}
  label {{ color: var(--text); }}
  select, input[type="text"] {{
    background: #0f131a;
    color: var(--text);
    border: 1px solid rgba(248, 250, 252, 0.14);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    font-family: inherit;
    min-width: 210px;
  }}
  select:focus, input:focus {{
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }}
  .file-group {{
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    justify-content: flex-end;
  }}
  .file-group input[type="text"] {{
    min-width: 0;
    flex: 1;
    max-width: 230px;
  }}
  .btn-secondary {{
    background: rgba(248, 250, 252, 0.08);
    color: var(--text);
    border: 1px solid rgba(248, 250, 252, 0.12);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 12.5px;
    font-family: inherit;
    cursor: pointer;
  }}
  .btn-secondary:hover {{
    background: rgba(248, 250, 252, 0.14);
  }}
  .range-group {{
    display: flex;
    align-items: center;
    gap: 8px;
  }}
  .range-val {{
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    min-width: 34px;
    text-align: right;
  }}
  input[type="range"] {{
    width: 140px;
    accent-color: var(--accent);
  }}
  input[type="checkbox"] {{
    width: 16px;
    height: 16px;
    accent-color: var(--accent);
    cursor: pointer;
  }}
  input[type="color"] {{
    width: 40px;
    height: 28px;
    padding: 0;
    border: 1px solid rgba(248, 250, 252, 0.16);
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }}
  .actions {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 14px;
  }}
  .status {{
    font-size: 12.5px;
    color: #34d399;
    min-height: 18px;
  }}
  .btn-primary {{
    background: var(--accent);
    color: #ffffff;
    border: none;
    border-radius: 7px;
    padding: 8px 18px;
    font-size: 13.5px;
    font-weight: 500;
    font-family: inherit;
    cursor: pointer;
  }}
  .btn-primary:hover {{
    background: var(--accent-hover);
  }}
</style>
</head>
<body>
  <h1>Tehran Wall Settings</h1>
  <p class="sub">Choose display, custom image or live video background, and floating widgets.</p>

  <div class="section">
    <div class="section-title">Display &amp; Custom Background</div>
    <div class="row">
      <label for="display">Wallpaper monitor</label>
      <select id="display"></select>
    </div>
    <div class="row">
      <label for="media_enabled">Use custom image or video background</label>
      <input id="media_enabled" type="checkbox">
    </div>
    <div class="row">
      <label for="media_path">Image or video file</label>
      <div class="file-group">
        <input id="media_path" type="text" placeholder="Choose .jpg / .png / .mp4 / .webm">
        <button id="btn_browse" class="btn-secondary" type="button">Browse</button>
        <button id="btn_clear" class="btn-secondary" type="button">Clear</button>
      </div>
    </div>
    <div class="row">
      <label for="media_dim">Background dim scrim</label>
      <div class="range-group">
        <input id="media_dim" type="range" min="0" max="75" step="5">
        <span id="media_dim_val" class="range-val">25%</span>
      </div>
    </div>
  </div>

  <div class="section">
    <div class="section-title">Floating Widgets &amp; Effects</div>
    <div class="row"><label for="accent">Accent glow color</label><input id="accent" type="color" value="{hex_color}"></div>
    <div class="row"><label for="use24h">24-hour clock format</label><input id="use24h" type="checkbox"></div>
    <div class="row"><label for="show_seconds">Show seconds</label><input id="show_seconds" type="checkbox"></div>
    <div class="row"><label for="persian_digits">Persian digits (۰-۹)</label><input id="persian_digits" type="checkbox"></div>
    <div class="row"><label for="show_calendar_grid">Monthly Jalali calendar &amp; holidays</label><input id="show_calendar_grid" type="checkbox"></div>
    <div class="row">
      <label for="hijri_offset">Islamic holiday alignment</label>
      <select id="hijri_offset">
        <option value="-1">Iran Standard (+1 day vs Umm al-Qura)</option>
        <option value="0">Umm al-Qura (No offset)</option>
        <option value="-2">+2 days</option>
        <option value="1">-1 day</option>
      </select>
    </div>
    <div class="row"><label for="show_gregorian">Gregorian date subtitle</label><input id="show_gregorian" type="checkbox"></div>
    <div class="row"><label for="show_weather">Tehran weather &amp; forecast card</label><input id="show_weather" type="checkbox"></div>
    <div class="row">
      <label for="weather_override">Weather effect mode</label>
      <select id="weather_override">
        <option value="auto">Live (Tehran Weather)</option>
        <option value="clear">Clear</option>
        <option value="partly">Partly Cloudy</option>
        <option value="cloudy">Cloudy / Overcast</option>
        <option value="fog">Fog / Mist</option>
        <option value="rain">Rain</option>
        <option value="snow">Snow</option>
        <option value="thunder">Thunderstorm</option>
      </select>
    </div>
    <div class="row"><label for="show_sun_moon">Show sun / moon in sky</label><input id="show_sun_moon" type="checkbox"></div>
    <div class="row"><label for="show_pollution">Show air pollution &amp; haze effect</label><input id="show_pollution" type="checkbox"></div>
    <div class="row"><label for="enable_animations">Weather particle animations</label><input id="enable_animations" type="checkbox"></div>
    <div class="row"><label for="parallax">Interactive mouse parallax</label><input id="parallax" type="checkbox"></div>
  </div>

  <div class="section">
    <div class="section-title">Updates &amp; Startup</div>
    <div class="row"><label for="github_repo">GitHub repository</label><input id="github_repo" type="text"></div>
    <div class="row"><label for="theme_branch">Theme branch</label><input id="theme_branch" type="text"></div>
    <div class="row"><label for="auto_update">Auto-check updates on launch</label><input id="auto_update" type="checkbox"></div>
    <div class="row"><label for="start_with_windows">Start with Windows</label><input id="start_with_windows" type="checkbox"></div>
  </div>

  <div class="actions">
    <span id="status" class="status"></span>
    <button id="save" class="btn-primary" type="button">Apply &amp; Save</button>
  </div>

<script>
  const cfg = {cfg_json};
  const displays = {disp_json};

  const dispSel = document.getElementById("display");
  for (const o of [
    {{ id: "primary", label: "Primary Display" }},
    {{ id: "all", label: "All Displays (Span)" }}
  ]) {{
    const opt = document.createElement("option");
    opt.value = o.id;
    opt.textContent = o.label;
    dispSel.appendChild(opt);
  }}
  for (const d of displays) {{
    const opt = document.createElement("option");
    opt.value = d.id;
    opt.textContent = d.label;
    dispSel.appendChild(opt);
  }}
  dispSel.value = cfg.display || "primary";

  const boolFields = [
    "media_enabled", "use24h", "show_seconds", "persian_digits",
    "show_calendar_grid", "show_gregorian", "show_weather",
    "show_sun_moon", "show_pollution", "enable_animations",
    "parallax", "auto_update", "start_with_windows"
  ];
  for (const f of boolFields) {{
    document.getElementById(f).checked = Boolean(cfg[f]);
  }}
  document.getElementById("media_path").value = cfg.media_path || "";
  const dimInput = document.getElementById("media_dim");
  const dimVal = document.getElementById("media_dim_val");
  dimInput.value = String(cfg.media_dim != null ? cfg.media_dim : 25);
  dimVal.textContent = dimInput.value + "%";
  dimInput.addEventListener("input", () => {{
    dimVal.textContent = dimInput.value + "%";
  }});

  document.getElementById("hijri_offset").value = String(cfg.hijri_offset != null ? cfg.hijri_offset : -1);
  document.getElementById("weather_override").value = cfg.weather_override || "auto";
  document.getElementById("github_repo").value = cfg.github_repo || "hamedhdd/tehran-wall";
  document.getElementById("theme_branch").value = cfg.theme_branch || "main";

  document.getElementById("btn_browse").addEventListener("click", () => {{
    window.ipc.postMessage(JSON.stringify({{ cmd: "browse_media" }}));
  }});

  document.getElementById("btn_clear").addEventListener("click", () => {{
    document.getElementById("media_path").value = "";
    document.getElementById("media_enabled").checked = false;
  }});

  function hexToNorm(hex) {{
    const v = hex.replace("#", "");
    const r = (parseInt(v.slice(0, 2), 16) / 255).toFixed(2);
    const g = (parseInt(v.slice(2, 4), 16) / 255).toFixed(2);
    const b = (parseInt(v.slice(4, 6), 16) / 255).toFixed(2);
    return `${{r}} ${{g}} ${{b}}`;
  }}

  document.getElementById("save").addEventListener("click", () => {{
    const next = {{
      ...cfg,
      display: dispSel.value,
      media_path: document.getElementById("media_path").value.trim(),
      media_dim: Number(dimInput.value),
      hijri_offset: Number(document.getElementById("hijri_offset").value),
      weather_override: document.getElementById("weather_override").value,
      accent_color: hexToNorm(document.getElementById("accent").value),
      github_repo: document.getElementById("github_repo").value.trim(),
      theme_branch: document.getElementById("theme_branch").value.trim() || "main"
    }};
    for (const f of boolFields) {{
      next[f] = document.getElementById(f).checked;
    }}
    window.ipc.postMessage(JSON.stringify({{ cmd: "save", config: next }}));
    const st = document.getElementById("status");
    st.textContent = "Saved and applied.";
    setTimeout(() => {{ st.textContent = ""; }}, 2500);
  }});
</script>
</body>
</html>"##
    )
}
