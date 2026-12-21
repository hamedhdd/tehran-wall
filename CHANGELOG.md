# Changelog

All notable changes to `tehran-wall` will be documented in this file.

## [1.1.1] - 2026-12-21

### Removed
- Removed Milad Tower cutout (`milad-tower.png`) from the Tehran skyline background, keeping the clean Alborz mountain horizon with AQI smog and visibility haze.

## [1.1.0] - 2026-12-21

### Added
- **Settings Page** (`Settings...` in system tray) to choose which display/monitor shows the wallpaper (`Primary Display`, `All Displays`, or any individual monitor) and configure theme options, accent color, GitHub repo/branch, and Windows startup live.
- Multi-monitor enumeration (`EnumDisplayMonitors`) and live wallpaper repositioning (`desktop::reposition_wallpaper`).

### Changed
- Default `display` setting is now `"primary"` so multi-monitor setups center the clock cleanly on the primary display instead of spanning across monitor bezels.

## [1.0.2] - 2026-12-21

### Fixed
- Use `http://theme.localhost/index.html` instead of `https://` for `wry`'s Windows custom protocol handler, resolving `ERR_CONNECTION_REFUSED`.

## [1.0.1] - 2026-12-21

### Fixed
- Initialize WebView2 before attaching the host window to `WorkerW`, resolving `0x80070057` (`E_INVALIDARG`) startup crash.
- Added panic logging to `tehran-wall.log` next to the portable executable for startup diagnostics.

## [1.0.0] - 2026-12-21

### Added
- Minimal Windows system-tray WebView2 wallpaper host (`src/main.rs`, `src/desktop.rs`, `src/webview.rs`, `src/tray.rs`).
- Portable configuration (`config.json`) and Windows startup registry toggle (`src/config.rs`).
- GitHub updater (`src/updater.rs`) supporting atomic `theme/` updates from a GitHub branch and portable `.exe` self-updates from GitHub Releases (without `.msi`).
- Bundled Persian Jalali Glass Clock theme (`theme/`) with offline Vazirmatn font, Iranian official holidays, Tehran live weather & 4-day forecast, real AQI smog & visibility haze, and Milad Tower cutout.
