# Project Codebase Map (`tehran-wall`)

## 1. Directory Tree & Component Index

```text
tehran-wall/
├── Cargo.toml                 # Crate manifest & release profile (LTO, size-optimized)
├── README.md                  # Usage, portable layout, and configuration docs
├── CHANGELOG.md               # Keep a Changelog version history
├── PROJECT_MAP.md             # Architecture & module index
├── src/
│   ├── main.rs                # Single-instance mutex, event loop, tray/updater wiring
│   ├── config.rs              # Portable config.json I/O & HKCU Run startup toggle
│   ├── desktop.rs             # Progman/WorkerW attachment & multi-monitor enumeration
│   ├── settings.rs            # Settings WebView2 window (display selector & live config)
│   ├── webview.rs             # Wry WebView2 host & http://theme.localhost/ protocol
│   ├── tray.rs                # System tray icon & context menu actions
│   └── updater.rs             # GitHub branch theme updater & portable .exe release swapper
└── theme/
    ├── index.html             # Jalali clock, Iranian holidays, Tehran weather/AQI/sky
    ├── project.json           # Theme metadata & property definitions
    ├── preview.svg            # Thumbnail preview
    └── assets/
        ├── Vazirmatn.woff2    # Offline Persian variable font
        └── milad-tower.png    # Transparent Milad Tower skyline cutout
```

## 2. Data & Execution Flow

1. **Startup**: `main.rs` acquires `Local\tehran-wall-single-instance-v1`, resolves `PortablePaths` relative to `tehran-wall.exe`, and loads `config.json`.
2. **Desktop Host**: `desktop.rs` queries `Progman` (`0x052C`) and parents the borderless `tao` window to the background `WorkerW`.
3. **WebView2**: `webview.rs` serves `theme/` over `https://theme.localhost/` using a portable `webview-cache/` directory and injects `config.json` properties via `window.wallpaperPropertyListener`.
4. **System Tray & Updates**: `tray.rs` dispatches menu actions to `main.rs`; `updater.rs` checks GitHub Releases for newer portable `.exe` assets and GitHub branch commits for `theme/` updates.
