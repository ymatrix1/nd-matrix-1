//! Editor scale and size on Windows hosts that pass no scale factor (issue #994).
//!
//! NOTE (nd matrix 1): upstream used 1.0 there, so a host that is per-monitor DPI aware (Ableton
//! Live with "Auto-Scale Plug-In Window" off) showed the UI at 100 % on a 150 % screen. The math is
//! portable so it is unit-tested on every OS; the Win32 queries are in [`win32`].

/// VERIFIED: 96 DPI is scale 1.0 = `USER_DEFAULT_SCREEN_DPI` (`winuser.h`), also used by baseview
/// (`src/win/window.rs`).
const BASE_DPI: f32 = 96.0;

/// ASSUMED: room kept for the host's plugin title bar and frame, in logical pixels. A Windows
/// caption is about 31 px; hosts may add their own toolbar. Confirmed by checking hosts on a
/// screen smaller than the editor.
pub const HOST_CHROME: u32 = 64;

/// The scale for a `GetDpiFor*` result. 0 means the query failed. A DPI-unaware caller is told 96,
/// which gives 1.0: Windows then stretches the window itself.
pub fn scale_for_dpi(dpi: u32) -> f32 {
    (dpi as f32 / BASE_DPI).max(1.0)
}

/// Logical `size` in physical pixels at `scale`.
pub fn scaled(size: (u32, u32), scale: f32) -> (u32, u32) {
    (
        (size.0 as f32 * scale).round() as u32,
        (size.1 as f32 * scale).round() as u32,
    )
}

/// Shrink the logical `size` so that, at `scale`, it fits `work_area` (physical pixels) together
/// with the host's title bar. Each axis is limited on its own; an unknown (zero) area is ignored.
pub fn fit_to_work_area(size: (u32, u32), scale: f32, work_area: (u32, u32)) -> (u32, u32) {
    let fit = |want: u32, area: u32, reserve: u32| {
        let room = ((area as f32 / scale) as u32).saturating_sub(reserve);
        if room == 0 {
            want
        } else {
            want.min(room)
        }
    };
    (
        fit(size.0, work_area.0, 0),
        fit(size.1, work_area.1, HOST_CHROME),
    )
}

#[cfg(windows)]
pub(crate) mod win32 {
    use std::ffi::c_void;

    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetDpiForSystem() -> u32;
        fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
        fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    }

    pub fn system_dpi() -> u32 {
        // SAFETY: takes no arguments.
        unsafe { GetDpiForSystem() }
    }

    pub fn window_dpi(hwnd: *mut c_void) -> u32 {
        // SAFETY: returns 0 for a handle that is not a window.
        unsafe { GetDpiForWindow(hwnd) }
    }

    /// Work area (screen minus task bar) of the monitor showing `hwnd`; zero if unknown.
    pub fn work_area(hwnd: *mut c_void) -> (u32, u32) {
        let mut info = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as u32,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
        };
        // SAFETY: `info` is a `MONITORINFO` with its size set; any window handle is accepted.
        let ok = unsafe {
            GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info)
        };
        if ok == 0 {
            return (0, 0);
        }
        (
            (info.work.right - info.work.left).max(0) as u32,
            (info.work.bottom - info.work.top).max(0) as u32,
        )
    }
}
