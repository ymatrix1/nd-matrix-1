//! Editor scale and size on Windows hosts that pass no scale factor (issue #994).
//!
//! NOTE (nd matrix 1): upstream used 1.0 there, so a host that is per-monitor DPI aware (Ableton
//! Live with "Auto-Scale Plug-In Window" off) showed the UI at 100 % on a 150 % screen. The math is
//! portable so it is unit-tested on every OS; the Win32 queries are in [`win32`].

/// VERIFIED: 96 DPI is scale 1.0 = baseview 9a0b42c `src/win/window.rs`, checked by
/// `grep -n "/ 96.0"` on that file (the value of `USER_DEFAULT_SCREEN_DPI`), max err 0.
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

/// The largest logical size that, at `scale`, fits `work_area` (physical pixels) together with
/// the host's title bar. A zero axis means no limit (unknown work area).
pub fn work_area_limit(scale: f32, work_area: (u32, u32)) -> (u32, u32) {
    let room = |area: u32, reserve: u32| ((area as f32 / scale) as u32).saturating_sub(reserve);
    (room(work_area.0, 0), room(work_area.1, HOST_CHROME))
}

/// `size` shrunk to `limit`, each axis on its own; a zero limit leaves the axis alone.
pub fn limit_size(size: (u32, u32), limit: (u32, u32)) -> (u32, u32) {
    let fit = |want: u32, room: u32| if room == 0 { want } else { want.min(room) };
    (fit(size.0, limit.0), fit(size.1, limit.1))
}

/// The scale the editor applies itself: 1.0 when the host scales (NIH-plug then multiplies the
/// sizes) or before a DPI was read (`stored` is 0.0).
pub fn own_scale(host_scaled: bool, stored: f32) -> f32 {
    if host_scaled || stored <= 0.0 {
        1.0
    } else {
        stored
    }
}

#[cfg(windows)]
pub(crate) mod win32 {
    use std::ffi::c_void;

    /// VERIFIED: `MONITOR_DEFAULTTONEAREST` = winapi 0.3 `src/um/winuser.rs`, checked by
    /// `grep -n MONITOR_DEFAULTTONEAREST` on that file, max err 0.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_maps_to_a_scale_of_at_least_one() {
        assert_eq!(scale_for_dpi(192), 2.0);
        assert_eq!(scale_for_dpi(96), 1.0);
        assert_eq!(scale_for_dpi(0), 1.0);
    }

    #[test]
    fn the_limit_leaves_room_for_the_host_title_bar() {
        assert_eq!(
            work_area_limit(1.5, (1920, 1032)),
            (1280, 688 - HOST_CHROME)
        );
        assert_eq!(work_area_limit(1.5, (0, 0)), (0, 0));
    }

    #[test]
    fn a_zero_limit_leaves_an_axis_alone() {
        assert_eq!(limit_size((900, 600), (0, 500)), (900, 500));
        assert_eq!(limit_size((900, 600), (800, 0)), (800, 600));
    }

    #[test]
    fn the_editor_does_not_scale_twice() {
        assert_eq!(own_scale(false, 1.5), 1.5);
        assert_eq!(own_scale(true, 1.5), 1.0);
        assert_eq!(own_scale(false, 0.0), 1.0);
    }
}
