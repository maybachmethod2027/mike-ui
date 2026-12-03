use winit::window::Window;

#[cfg(windows)]
fn handle_of(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(window: isize, attribute: u32, value: *const core::ffi::c_void, size: u32) -> i32;
    fn DwmGetWindowAttribute(window: isize, attribute: u32, value: *mut core::ffi::c_void, size: u32) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> i32;
    fn SetProcessDpiAwarenessContext(value: *mut core::ffi::c_void) -> i32;
}

#[cfg(windows)]
const CLOAK: u32 = 13;
#[cfg(windows)]
const CLOAKED: u32 = 14;
#[cfg(windows)]
const DARK_TITLE: [u32; 2] = [20, 19];
#[cfg(windows)]
const CORNERS: u32 = 33;
#[cfg(windows)]
const ROUND: i32 = 2;

pub fn set_cloaked(window: &Window, cloaked: bool) {
    #[cfg(windows)]
    if let Some(handle) = handle_of(window) {
        let value = cloaked as i32;
        unsafe { DwmSetWindowAttribute(handle, CLOAK, (&value as *const i32).cast(), 4) };
    }
    #[cfg(not(windows))]
    let _ = (window, cloaked);
}

pub fn cloaked_by_shell(window: &Window) -> bool {
    #[cfg(windows)]
    if let Some(handle) = handle_of(window) {
        let mut value = 0u32;
        let ok = unsafe { DwmGetWindowAttribute(handle, CLOAKED, (&mut value as *mut u32).cast(), 4) } == 0;
        return ok && value != 0;
    }
    #[cfg(not(windows))]
    let _ = window;
    false
}

pub fn animation_period(window: &Window) -> std::time::Duration {
    let millihertz = window.current_monitor().and_then(|monitor| monitor.refresh_rate_millihertz()).unwrap_or(60_000).clamp(30_000, 360_000);
    let divisor = ((millihertz + 30_000) / 60_000).max(1);
    let rate = (millihertz / divisor).max(30_000);
    std::time::Duration::from_micros((1_000_000_000u64 / rate as u64).clamp(12_000, 33_000))
}

pub fn dark_mode(window: &Window, dark: bool) {
    #[cfg(windows)]
    if let Some(handle) = handle_of(window) {
        let on = dark as i32;
        unsafe {
            for attribute in DARK_TITLE {
                if DwmSetWindowAttribute(handle, attribute, (&on as *const i32).cast(), 4) == 0 {
                    break;
                }
            }
            DwmSetWindowAttribute(handle, CORNERS, (&ROUND as *const i32).cast(), 4);
        }
    }
    #[cfg(not(windows))]
    let _ = (window, dark);
}

pub fn dpi_aware() {
    #[cfg(windows)]
    unsafe {
        if SetProcessDpiAwarenessContext((-4isize) as *mut core::ffi::c_void) == 0 {
            SetProcessDPIAware();
        }
    }
}

#[cfg(windows)]
pub mod frameless {
    use std::ffi::c_void;

    type Hwnd = *mut c_void;
    type Subclass = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;

    const WM_NCHITTEST: u32 = 0x0084;
    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;
    const BORDER: i32 = 7;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(window: Hwnd, procedure: Subclass, id: usize, data: usize) -> i32;
        fn DefSubclassProc(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetClientRect(window: Hwnd, rect: *mut Rect) -> i32;
        fn IsZoomed(window: Hwnd) -> i32;
        fn ScreenToClient(window: Hwnd, point: *mut Point) -> i32;
        fn GetDpiForWindow(window: Hwnd) -> u32;
    }

    pub fn install(window: &winit::window::Window) {
        if let Some(handle) = super::handle_of(window) {
            unsafe { SetWindowSubclass(handle as Hwnd, subclass, 1, 0) };
        }
    }

    unsafe extern "system" fn subclass(window: Hwnd, message: u32, wparam: usize, lparam: isize, _id: usize, _data: usize) -> isize {
        let hit = DefSubclassProc(window, message, wparam, lparam);
        if message == WM_NCHITTEST && hit == HTCLIENT {
            if let Some(border) = border_at(window, lparam) {
                return border;
            }
        }
        hit
    }

    unsafe fn border_at(window: Hwnd, lparam: isize) -> Option<isize> {
        if IsZoomed(window) != 0 {
            return None;
        }
        let packed = lparam as u32;
        let mut point = Point { x: (packed & 0xffff) as u16 as i16 as i32, y: (packed >> 16) as u16 as i16 as i32 };
        let mut rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        if ScreenToClient(window, &mut point) == 0 || GetClientRect(window, &mut rect) == 0 {
            return None;
        }
        let border = (BORDER * GetDpiForWindow(window) as i32 / 96).max(4);
        let (left, right) = (point.x < border, point.x >= rect.right - border);
        let (top, bottom) = (point.y < border, point.y >= rect.bottom - border);
        Some(match (left, right, top, bottom) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, ..) => HTLEFT,
            (_, true, ..) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => return None,
        })
    }
}

#[cfg(not(windows))]
pub mod frameless {
    pub fn install(_window: &winit::window::Window) {}
}
