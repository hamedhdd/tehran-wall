use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetSystemMetrics, GetWindowLongPtrW,
    SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, HWND_BOTTOM, SMTO_NORMAL, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

#[derive(Debug, Clone, Serialize)]
pub struct DisplayInfo {
    pub id: String,
    pub label: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn enum_monitors_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<DisplayInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmon, &mut info.monitorInfo).as_bool() {
        let rc = info.monitorInfo.rcMonitor;
        let is_primary = (info.monitorInfo.dwFlags & 1) != 0; // MONITORINFOF_PRIMARY
        let len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let dev = String::from_utf16_lossy(&info.szDevice[..len]);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let short_name = dev.trim_start_matches("\\\\.\\");
        let label = if is_primary {
            format!("{short_name} — {w}×{h} (Primary)")
        } else {
            format!("{short_name} — {w}×{h}")
        };
        list.push(DisplayInfo {
            id: dev,
            label,
            left: rc.left,
            top: rc.top,
            width: w,
            height: h,
            is_primary,
        });
    }
    BOOL(1)
}

pub fn list_displays() -> Vec<DisplayInfo> {
    let mut list = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut list as *mut Vec<DisplayInfo> as isize),
        );
    }
    list
}

pub fn target_rect_for_display(display: &str) -> RECT {
    let displays = list_displays();
    if display == "all" {
        return virtual_screen_rect();
    }
    if display == "primary" {
        if let Some(d) = displays.iter().find(|d| d.is_primary).or_else(|| displays.first()) {
            return RECT {
                left: d.left,
                top: d.top,
                right: d.left + d.width,
                bottom: d.top + d.height,
            };
        }
    } else if let Some(d) = displays.iter().find(|d| d.id == display) {
        return RECT {
            left: d.left,
            top: d.top,
            right: d.left + d.width,
            bottom: d.top + d.height,
        };
    }
    virtual_screen_rect()
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let defview_cls = to_wide("SHELLDLL_DefView");
    let worker_cls = to_wide("WorkerW");
    if let Ok(defview) =
        FindWindowExW(hwnd, HWND::default(), PCWSTR(defview_cls.as_ptr()), PCWSTR::null())
    {
        if !defview.0.is_null() {
            if let Ok(worker) = FindWindowExW(
                HWND::default(),
                hwnd,
                PCWSTR(worker_cls.as_ptr()),
                PCWSTR::null(),
            ) {
                if !worker.0.is_null() {
                    let out_ptr = lparam.0 as *mut HWND;
                    *out_ptr = worker;
                    return BOOL(0);
                }
            }
        }
    }
    BOOL(1)
}

fn find_worker_w() -> Option<HWND> {
    unsafe {
        let progman_cls = to_wide("Progman");
        let progman = match FindWindowW(PCWSTR(progman_cls.as_ptr()), PCWSTR::null()) {
            Ok(h) if !h.0.is_null() => h,
            _ => return None,
        };

        let mut _result = 0usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(0x1),
            SMTO_NORMAL,
            1000,
            Some(&mut _result),
        );

        let mut worker = HWND::default();
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut worker as *mut HWND as isize),
        );
        if !worker.0.is_null() {
            return Some(worker);
        }

        let worker_cls = to_wide("WorkerW");
        if let Ok(child_worker) = FindWindowExW(
            progman,
            HWND::default(),
            PCWSTR(worker_cls.as_ptr()),
            PCWSTR::null(),
        ) {
            if !child_worker.0.is_null() {
                return Some(child_worker);
            }
        }
    }
    None
}

pub fn virtual_screen_rect() -> RECT {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
}

pub fn attach_to_desktop(hwnd_raw: isize, display: &str) {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_TOOLWINDOW.0 as isize) | (WS_EX_NOACTIVATE.0 as isize),
        );

        let virt = virtual_screen_rect();
        let rect = target_rect_for_display(display);
        if let Some(worker) = find_worker_w() {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (style & !(WS_POPUP.0 as isize)) | (WS_CHILD.0 as isize),
            );
            let _ = SetParent(hwnd, worker);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                rect.left - virt.left,
                rect.top - virt.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

pub fn reposition_wallpaper(hwnd_raw: isize, display: &str) {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let virt = virtual_screen_rect();
        let rect = target_rect_for_display(display);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let is_child = (style & (WS_CHILD.0 as isize)) != 0;
        let (x, y) = if is_child {
            (rect.left - virt.left, rect.top - virt.top)
        } else {
            (rect.left, rect.top)
        };
        let _ = SetWindowPos(
            hwnd,
            if is_child { HWND::default() } else { HWND_BOTTOM },
            x,
            y,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
