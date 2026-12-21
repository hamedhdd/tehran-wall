use crate::config::Config;
use crate::desktop::DisplayInfo;
use crate::AppEvent;
use std::path::Path;
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder, WindowId};
use wry::{WebContext, WebView, WebViewBuilder};

pub struct SettingsWindow {
    pub window: Window,
    pub _webview: WebView,
    pub _web_context: WebContext,
}

impl SettingsWindow {
    pub fn id(&self) -> WindowId {
        self.window.id()
    }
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
        .with_inner_size(LogicalSize::new(500.0, 620.0))
        .with_resizable(true)
        .build(target)
        .map_err(|e| format!("Settings window error: {e}"))?;

    let mut web_context = WebContext::new(Some(cache_dir.join("settings")));
    let html = build_settings_html(cfg, displays);

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_html(&html)
        .with_ipc_handler(move |req| {
            let body = req.body();
            if let Ok(new_cfg) = serde_json::from_str::<Config>(body) {
                let _ = proxy.send_event(AppEvent::SaveSettings(new_cfg));
            }
        })
        .build(&window)
        .map_err(|e| format!("Settings webview error: {e}"))?;

    Ok(SettingsWindow {
        window,
        _webview: webview,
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
    margin: 0 0 18px;
    color: var(--text-muted);
    font-size: 12.5px;
  }}
  .section {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 14px 16px;
    margin-bottom: 14px;
  }}
  .section-title {{
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
    margin: 0 0 12px;
  }}
  .row {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 7px 0;
  }}
  .row + .row {{
    border-top: 1px solid rgba(248, 250, 252, 0.05);
  }}
  label {{
    color: var(--text);
  }}
  select, input[type="text"] {{
    background: #0f131a;
    color: var(--text);
    border: 1px solid rgba(248, 250, 252, 0.14);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    font-family: inherit;
    min-width: 220px;
  }}
  select:focus, input:focus {{
    outline: 2px solid var(--accent);
    outline-offset: 1px;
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
    margin-top: 16px;
  }}
  .status {{
    font-size: 12.5px;
    color: #34d399;
    min-height: 18px;
  }}
  button {{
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
  button:hover {{
    background: var(--accent-hover);
  }}
</style>
</head>
<body>
  <h1>Tehran Wall Settings</h1>
  <p class="sub">Choose target display, theme preferences, and GitHub update source.</p>

  <div class="section">
    <div class="section-title">Display</div>
    <div class="row">
      <label for="display">Wallpaper monitor</label>
      <select id="display"></select>
    </div>
  </div>

  <div class="section">
    <div class="section-title">Theme &amp; Appearance</div>
    <div class="row"><label for="accent">Accent glow color</label><input id="accent" type="color" value="{hex_color}"></div>
    <div class="row"><label for="use24h">24-hour clock format</label><input id="use24h" type="checkbox"></div>
    <div class="row"><label for="show_seconds">Show seconds</label><input id="show_seconds" type="checkbox"></div>
    <div class="row"><label for="persian_digits">Persian digits (۰-۹)</label><input id="persian_digits" type="checkbox"></div>
    <div class="row"><label for="show_calendar_grid">Monthly Jalali calendar &amp; holidays</label><input id="show_calendar_grid" type="checkbox"></div>
    <div class="row"><label for="show_gregorian">Gregorian date subtitle</label><input id="show_gregorian" type="checkbox"></div>
    <div class="row"><label for="show_weather">Tehran weather, AQI &amp; visibility</label><input id="show_weather" type="checkbox"></div>
    <div class="row"><label for="enable_animations">Sky &amp; weather animations</label><input id="enable_animations" type="checkbox"></div>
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
    <button id="save">Apply &amp; Save</button>
  </div>

<script>
  const cfg = {cfg_json};
  const displays = {disp_json};

  const dispSel = document.getElementById("display");
  const baseOpts = [
    {{ id: "primary", label: "Primary Display" }},
    {{ id: "all", label: "All Displays (Span)" }}
  ];
  for (const o of baseOpts) {{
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
    "use24h", "show_seconds", "persian_digits", "show_calendar_grid",
    "show_gregorian", "show_weather", "enable_animations", "parallax",
    "auto_update", "start_with_windows"
  ];
  for (const f of boolFields) {{
    document.getElementById(f).checked = Boolean(cfg[f]);
  }}
  document.getElementById("github_repo").value = cfg.github_repo || "hamedhdd/tehran-wall";
  document.getElementById("theme_branch").value = cfg.theme_branch || "main";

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
      accent_color: hexToNorm(document.getElementById("accent").value),
      github_repo: document.getElementById("github_repo").value.trim(),
      theme_branch: document.getElementById("theme_branch").value.trim() || "main"
    }};
    for (const f of boolFields) {{
      next[f] = document.getElementById(f).checked;
    }}
    window.ipc.postMessage(JSON.stringify(next));
    const st = document.getElementById("status");
    st.textContent = "Saved and applied.";
    setTimeout(() => {{ st.textContent = ""; }}, 2500);
  }});
</script>
</body>
</html>"##
    )
}
