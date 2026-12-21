#![windows_subsystem = "windows"]

mod config;
mod desktop;
mod settings;
mod tray;
mod updater;
mod webview;

use crate::config::{apply_start_with_windows, Config, PortablePaths};
use crate::settings::SettingsWindow;
use crate::updater::UpdateOutcome;
use std::process::Command;
use std::sync::{mpsc, Arc, RwLock};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use tray_icon::menu::MenuEvent;
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows::Win32::System::Threading::CreateMutexW;

pub enum AppEvent {
    UpdateResult(Result<UpdateOutcome, String>),
    SaveSettings(Config),
    BrowseMedia,
    MediaPicked(String),
}

fn ensure_single_instance() -> bool {
    let name: Vec<u16> = "Local\\tehran-wall-single-instance-v1"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if handle.is_err() {
            return false;
        }
        windows::Win32::Foundation::GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn main() {
    let paths = PortablePaths::resolve();
    let log_path = paths.config_path.with_file_name("tehran-wall.log");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log_path, format!("PANIC: {info}\n"));
    }));

    if !ensure_single_instance() {
        return;
    }

    let mut cfg = Config::load_or_create(&paths.config_path);
    let media_path_shared = Arc::new(RwLock::new(cfg.media_path.clone()));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let rect = desktop::target_rect_for_display(&cfg.display);
    let window = WindowBuilder::new()
        .with_title("Tehran Wall")
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_position(tao::dpi::PhysicalPosition::new(rect.left, rect.top))
        .with_inner_size(tao::dpi::PhysicalSize::new(
            (rect.right - rect.left).max(800) as u32,
            (rect.bottom - rect.top).max(600) as u32,
        ))
        .build(&event_loop)
        .expect("window build failed");

    let wallpaper_hwnd = window.hwnd();
    let wallpaper_win_id = window.id();

    let (webview, _web_context) = webview::build_webview(
        &window,
        &paths.theme_dir,
        &paths.webview_cache_dir,
        &cfg,
        media_path_shared.clone(),
    )
    .expect("webview build failed");

    desktop::attach_to_desktop(wallpaper_hwnd, &cfg.display);

    let tray = tray::build_tray(cfg.start_with_windows).expect("tray build failed");
    let mut paused = false;
    let mut settings_win: Option<SettingsWindow> = None;

    let (menu_tx, menu_rx) = mpsc::channel();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let _ = menu_tx.send(event);
    }));

    if cfg.auto_update {
        let mut bg_cfg = cfg.clone();
        let bg_paths = PortablePaths::resolve();
        let bg_proxy = proxy.clone();
        std::thread::spawn(move || {
            let res = updater::check_and_apply_updates(&mut bg_cfg, &bg_paths);
            let _ = bg_proxy.send_event(AppEvent::UpdateResult(res));
        });
    }

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::WaitUntil(
            std::time::Instant::now() + std::time::Duration::from_millis(150),
        );

        while let Ok(menu_ev) = menu_rx.try_recv() {
            if menu_ev.id == tray.settings_item.id() {
                if let Some(ref sw) = settings_win {
                    sw.window.set_focus();
                } else {
                    let displays = desktop::list_displays();
                    if let Ok(sw) = settings::open_settings_window(
                        target,
                        &paths.webview_cache_dir,
                        &cfg,
                        &displays,
                        proxy.clone(),
                    ) {
                        settings_win = Some(sw);
                    }
                }
            } else if menu_ev.id == tray.reload_item.id() {
                let _ = webview.load_url("http://theme.localhost/index.html");
            } else if menu_ev.id == tray.pause_item.id() {
                paused = !paused;
                tray.pause_item
                    .set_text(if paused { "Resume" } else { "Pause" });
                webview::set_paused(&webview, paused);
            } else if menu_ev.id == tray.update_item.id() {
                tray.update_item.set_text("Checking GitHub...");
                let mut bg_cfg = cfg.clone();
                let bg_paths = PortablePaths::resolve();
                let bg_proxy = proxy.clone();
                std::thread::spawn(move || {
                    let res = updater::check_and_apply_updates(&mut bg_cfg, &bg_paths);
                    let _ = bg_proxy.send_event(AppEvent::UpdateResult(res));
                });
            } else if menu_ev.id == tray.open_theme_item.id() {
                let _ = Command::new("explorer.exe").arg(&paths.theme_dir).spawn();
            } else if menu_ev.id == tray.startup_item.id() {
                cfg.start_with_windows = !cfg.start_with_windows;
                tray.startup_item.set_checked(cfg.start_with_windows);
                let _ = apply_start_with_windows(cfg.start_with_windows, &paths.exe_path);
                let _ = cfg.save(&paths.config_path);
            } else if menu_ev.id == tray.exit_item.id() {
                *control_flow = ControlFlow::Exit;
            }
        }

        match event {
            Event::UserEvent(AppEvent::UpdateResult(res)) => {
                tray.update_item.set_text("Check for Updates (GitHub)");
                match res {
                    Ok(UpdateOutcome::ThemeUpdated(sha)) => {
                        cfg.theme_sha = Some(sha);
                        let _ = webview.load_url("http://theme.localhost/index.html");
                    }
                    Ok(UpdateOutcome::AppUpdated(_tag)) => {
                        *control_flow = ControlFlow::Exit;
                    }
                    Ok(UpdateOutcome::UpToDate) | Err(_) => {}
                }
            }
            Event::UserEvent(AppEvent::BrowseMedia) => {
                let bg_proxy = proxy.clone();
                std::thread::spawn(move || {
                    if let Some(picked) = settings::pick_media_file() {
                        let _ = bg_proxy.send_event(AppEvent::MediaPicked(picked));
                    }
                });
            }
            Event::UserEvent(AppEvent::MediaPicked(path)) => {
                if let Some(ref sw) = settings_win {
                    sw.set_media_path(&path);
                }
            }
            Event::UserEvent(AppEvent::SaveSettings(new_cfg)) => {
                let display_changed = cfg.display != new_cfg.display;
                let startup_changed = cfg.start_with_windows != new_cfg.start_with_windows;
                if let Ok(mut guard) = media_path_shared.write() {
                    *guard = new_cfg.media_path.clone();
                }
                cfg = new_cfg;
                let _ = cfg.save(&paths.config_path);
                if startup_changed {
                    tray.startup_item.set_checked(cfg.start_with_windows);
                    let _ = apply_start_with_windows(cfg.start_with_windows, &paths.exe_path);
                }
                if display_changed {
                    desktop::reposition_wallpaper(wallpaper_hwnd, &cfg.display);
                }
                webview::apply_live_properties(&webview, &cfg);
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if settings_win.as_ref().map(|s| s.id()) == Some(window_id) {
                    settings_win = None;
                } else if window_id == wallpaper_win_id {
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}
