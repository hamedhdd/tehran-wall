# Tehran Wall (`tehran-wall`)

A lightweight, **portable** Windows system-tray WebView2 wallpaper host built in Rust. It attaches the **Persian Jalali Glass Clock & Tehran Weather** web theme directly behind your Windows desktop icons (`WorkerW`), with zero bloat and built-in GitHub updates for both the theme and the portable executable.

## Features

- **Minimal System-Tray Host**: Lives quietly in the Windows notification area (`Reload Theme`, `Pause / Resume`, `Check for Updates (GitHub)`, `Open Theme Folder`, `Start with Windows`, `Exit`).
- **Truly Portable**: Stores `config.json`, `theme/`, and `webview-cache/` right next to `tehran-wall.exe` (no installer or `.msi` required).
- **Tehran Jalali & Weather Theme** (`theme/`):
  - Persian Jalali calendar with official Iranian Solar & Islamic Lunar holidays, using bundled offline **Vazirmatn** font.
  - Dynamic sky & Alborz mountain horizon aligned to Tehran's real sunrise/sunset (`Asia/Tehran`).
  - Live Tehran weather, 4-day forecast, **AQI air pollution** smog/particle effects, and **visibility** haze from Open-Meteo.
- **GitHub Auto-Updater**:
  - **Theme Updates**: Checks `github_repo` (`theme_branch`) commits and atomically updates `theme/` when new commits are pushed.
  - **Portable App Updates (No MSI)**: Checks GitHub Releases (`releases/latest`) and swaps `tehran-wall.exe` in place from the portable `.zip` / `.exe` release asset.

## Portable Folder Layout

```text
tehran-wall/
├── tehran-wall.exe
├── config.json          # Auto-created on first run
├── webview-cache/       # Portable WebView2 profile
└── theme/
    ├── index.html
    ├── project.json
    ├── preview.svg
    └── assets/
        └── Vazirmatn.woff2
```

## Configuration (`config.json`)

Created automatically next to `tehran-wall.exe` on first launch:

| Key | Default | Description |
| :--- | :--- | :--- |
| `github_repo` | `"hamedhdd/tehran-wall"` | GitHub `owner/repo` for theme & portable app updates |
| `theme_branch` | `"main"` | Branch watched for `theme/` updates |
| `auto_update` | `true` | Check GitHub automatically on startup |
| `start_with_windows` | `false` | Manage `HKCU\...\Run\TehranWall` startup entry |
| `accent_color` | `"0.23 0.51 0.96"` | RGB normalized accent glow color |
| `use24h` | `true` | 24-hour vs 12-hour clock |
| `show_seconds` | `false` | Display seconds |
| `persian_digits` | `true` | Use Persian numerals (`۰-۹`) |
| `show_calendar_grid` | `true` | Show monthly Jalali calendar with Iranian holidays |
| `show_gregorian` | `true` | Show Gregorian date subtitle |
| `show_weather` | `true` | Show live Tehran weather, AQI, visibility, and 4-day forecast |
| `show_sun_moon` | `true` | Show or hide the sun/moon celestial body |
| `show_pollution` | `true` | Show or hide the AQI air pollution smog & visibility haze |
| `media_enabled` | `false` | Enable optional custom image or macOS-style looping video background |
| `media_path` | `""` | Local path to image (`.jpg`/`.png`/`.webp`) or video (`.mp4`/`.webm`/`.mov`) |
| `media_dim` | `25` | Dark vignette scrim opacity (`0–75%`) over background media |
| `enable_animations` | `true` | Enable particle and sky animations |
| `parallax` | `true` | Enable mouse parallax |

## Building from Source

```powershell
cargo build --release
```

The compiled portable binary will be at `target/release/tehran-wall.exe`.
