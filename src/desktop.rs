use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetSystemMetrics, GetWindowLongPtrW,
    SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, HWND_BOTTOM, SMTO_NORMAL, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let defview_cls = to_wide("SHELLDLL_DefView");
    let worker_cls = to_wide("WorkerW");
    if let Ok(defview) = FindWindowExW(hwnd, HWND::default(), PCWSTR(defview_cls.as_ptr()), PCWSTR::null()) {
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
        let _ = EnumWindows(Some(enum_windows_proc), LPARAM(&mut worker as *mut HWND as isize));
        if !worker.0.is_null() {
            return Some(worker);
        }

        // Fallback for Windows 11 24H2 where WorkerW may be a child of Progman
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

pub fn attach_to_desktop(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_TOOLWINDOW.0 as isize) | (WS_EX_NOACTIVATE.0 as isize),
        );

        let rect = virtual_screen_rect();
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
                0,
                0,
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
