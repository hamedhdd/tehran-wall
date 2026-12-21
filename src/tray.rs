use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct TrayHandles {
    pub _tray: TrayIcon,
    pub settings_item: MenuItem,
    pub reload_item: MenuItem,
    pub pause_item: MenuItem,
    pub update_item: MenuItem,
    pub open_theme_item: MenuItem,
    pub startup_item: CheckMenuItem,
    pub exit_item: MenuItem,
}

fn build_procedural_icon() -> Icon {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = (y * size + x) * 4;
            if dist <= 14.5 {
                let t = y as f32 / (size as f32 - 1.0);
                let mut r = (29.0 * (1.0 - t) + 140.0 * t) as u8;
                let mut g = (95.0 * (1.0 - t) + 194.0 * t) as u8;
                let mut b = (163.0 * (1.0 - t) + 232.0 * t) as u8;

                // Subtle white Milad-style spire silhouette in center
                let in_spire = (x == 15 || x == 16) && (4..=28).contains(&y);
                let in_pod = (12..=19).contains(&x) && (11..=14).contains(&y);
                if in_spire || in_pod {
                    r = 248;
                    g = 250;
                    b = 252;
                }

                let alpha = if dist > 13.5 {
                    ((14.5 - dist).clamp(0.0, 1.0) * 255.0) as u8
                } else {
                    255
                };
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = alpha;
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("valid icon")
}

pub fn build_tray(start_with_windows: bool) -> Result<TrayHandles, String> {
    let menu = Menu::new();
    let settings_item = MenuItem::new("Settings...", true, None);
    let reload_item = MenuItem::new("Reload Theme", true, None);
    let pause_item = MenuItem::new("Pause", true, None);
    let update_item = MenuItem::new("Check for Updates (GitHub)", true, None);
    let open_theme_item = MenuItem::new("Open Theme Folder", true, None);
    let startup_item = CheckMenuItem::new("Start with Windows", true, start_with_windows, None);
    let exit_item = MenuItem::new("Exit", true, None);

    menu.append(&settings_item).map_err(|e| e.to_string())?;
    menu.append(&reload_item).map_err(|e| e.to_string())?;
    menu.append(&pause_item).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    menu.append(&update_item).map_err(|e| e.to_string())?;
    menu.append(&open_theme_item).map_err(|e| e.to_string())?;
    menu.append(&startup_item).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    menu.append(&exit_item).map_err(|e| e.to_string())?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Tehran Wall — Jalali & Weather")
        .with_icon(build_procedural_icon())
        .build()
        .map_err(|e| e.to_string())?;

    Ok(TrayHandles {
        _tray: tray,
        settings_item,
        reload_item,
        pause_item,
        update_item,
        open_theme_item,
        startup_item,
        exit_item,
    })
}
