//! Window scale and size decisions (portable, so they are unit-tested on every OS).
//!
//! NOTE (nd matrix 1): issue #994. Upstream assumed scale 1.0 on Windows until the host called
//! `setContentScaleFactor` (a tiny UI in hosts that never do, or do it too late), and asked for
//! the default logical size even when, multiplied by the scale, it did not fit on the screen.
//! `nord-plugin` includes this file in its tests, because vendored crates are not tested by CI.

/// VERIFIED: the Windows DPI of 100 % scaling = `USER_DEFAULT_SCREEN_DPI` (winuser.h), checked by
/// `dpi_maps_to_the_windows_scale`.
#[cfg_attr(not(windows), allow(dead_code))]
const BASE_DPI: f32 = 96.0;

/// ASSUMED: share of the monitor work area the editor may cover, so the host's plugin window frame
/// and title bar still fit around it. A check in real hosts would confirm it.
const WORK_AREA_SHARE: f32 = 0.9;

/// The scale factor for a Windows DPI value; `0` means the query failed.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn scale_from_dpi(dpi: u32) -> f32 {
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / BASE_DPI
    }
}

/// How much Windows stretches the editor: the monitor DPI over the DPI of the host's window, or
/// `None` when nothing is stretched (or a query failed, `0`). A DPI-unaware window reads 96, so
/// Windows draws its bitmap enlarged and blurry, and no child window in it can opt out (issue #994).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn host_stretch(window_dpi: u32, monitor_dpi: u32) -> Option<f32> {
    (window_dpi != 0 && monitor_dpi > window_dpi).then_some(monitor_dpi as f32 / window_dpi as f32)
}

/// Whether the GL driver would take the wrong size for the window (issue #994).
///
/// VERIFIED in a user's Live 12 at 300 % and by NVIDIA forum topic 79615: the driver measures the
/// window on threads with the awareness of the process, so it sees `process_dpi`. In a host that
/// makes only its plugin windows DPI aware that is 96, and the picture is enlarged a second time.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn driver_missizes(window_dpi: u32, process_dpi: u32) -> bool {
    window_dpi != 0 && process_dpi != 0 && window_dpi != process_dpi
}

/// The scales in effect: `(window, report)`. `window` is what the window renders at, `report` what
/// `Editor::size()` multiplies the logical size by; the plugin wrapper multiplies `size()` by the
/// factor the host set (or by 1.0 if it set none), so `report * host == window`.
///
/// `system` is the DPI scale of the host's window. A host factor below it is a host that fills in
/// 1.0 on a HiDPI screen, which made the UI tiny next to the standalone app; a larger one is the
/// host's own zoom and wins. In a `stretched` window Windows already enlarges the picture, so the
/// host's factor would enlarge it twice (content larger than its window) and is cancelled.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn scales(host: Option<f32>, system: f32, stretched: bool) -> (f32, f32) {
    let host = host.filter(|f| f.is_finite() && *f > 0.0).unwrap_or(1.0);
    let window = if stretched { system } else { system.max(host) };
    (window, window / host)
}

/// [`scales`] on Linux and macOS, where nothing reports a DPI to compare with: the host's factor
/// as it is, also below 1.0. It is the factor baseview gets, and the wrapper applies it to `size()`.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn host_scales(host: Option<f32>) -> (f32, f32) {
    (host.unwrap_or(1.0), 1.0)
}

/// `logical` shrunk per axis so that at `scale` it fits in `work_area` (physical pixels).
pub(crate) fn fit_logical(
    logical: (u32, u32),
    scale: f32,
    work_area: Option<(u32, u32)>,
) -> (u32, u32) {
    let Some((width, height)) = work_area else {
        return logical;
    };
    if scale <= 0.0 || width == 0 || height == 0 {
        return logical;
    }
    let limit = |pixels: u32| (pixels as f32 * WORK_AREA_SHARE / scale).floor().max(1.0) as u32;
    (logical.0.min(limit(width)), logical.1.min(limit(height)))
}

/// The largest logical size that fits in `work_area` at `scale`; `None` when it is unknown.
pub(crate) fn max_logical(scale: f32, work_area: Option<(u32, u32)>) -> Option<(u32, u32)> {
    const UNLIMITED: (u32, u32) = (u32::MAX, u32::MAX);
    Some(fit_logical(UNLIMITED, scale, work_area)).filter(|size| *size != UNLIMITED)
}

/// The logical size `Editor::size()` reports: a pending resize request, else the size the open
/// window has (`shown`), else the size it will open with: the user's `stored` one, shrunk to the
/// work area. The stored size itself never shrinks: it used to, so every switch of Live's
/// auto-scale (which changes the work area Windows reports) left a smaller editor behind.
pub(crate) fn logical_size(
    requested: Option<(u32, u32)>,
    stored: (u32, u32),
    shown: Option<(u32, u32)>,
    scale: f32,
    work_area: Option<(u32, u32)>,
) -> (u32, u32) {
    requested
        .or(shown)
        .unwrap_or_else(|| fit_logical(stored, scale, work_area))
}

/// `logical` in the units of `Editor::size()`.
pub(crate) fn scaled(logical: (u32, u32), report: f32) -> (u32, u32) {
    (
        (logical.0 as f32 * report).round() as u32,
        (logical.1 as f32 * report).round() as u32,
    )
}

/// Whether the window about to open differs from the one the host was told about. `told` is in
/// physical pixels, because the wrapper's multiplier can change between `size()` and the open.
pub(crate) fn needs_resize(told: Option<(u32, u32)>, logical: (u32, u32), scale: f32) -> bool {
    told.is_some_and(|told| told != scaled(logical, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_maps_to_the_windows_scale() {
        assert_eq!(scale_from_dpi(96), 1.0);
        assert_eq!(scale_from_dpi(144), 1.5);
        assert_eq!(scale_from_dpi(288), 3.0);
        assert_eq!(scale_from_dpi(0), 1.0);
    }

    /// Issue #994, still blurry: Ableton Live with auto-scale on, 300 % display.
    #[test]
    fn a_window_below_the_monitor_dpi_is_stretched() {
        assert_eq!(host_stretch(96, 288), Some(3.0));
        assert_eq!(host_stretch(144, 288), Some(2.0));
        assert_eq!(host_stretch(288, 288), None);
        assert_eq!(host_stretch(192, 96), None);
        assert_eq!(host_stretch(0, 288), None);
        assert_eq!(host_stretch(96, 0), None);
    }

    /// Issue #994, Live 12 with auto-scale off at 300 %: only the bottom left corner showed.
    #[test]
    fn the_driver_needs_the_awareness_of_the_process_to_match_the_window() {
        assert!(driver_missizes(288, 96), "Live, Cubase");
        assert!(driver_missizes(96, 288), "auto-scale in an aware process");
        assert!(!driver_missizes(288, 288), "Reaper, the standalone app");
        assert!(!driver_missizes(96, 96));
        assert!(
            !driver_missizes(0, 96) && !driver_missizes(96, 0),
            "unknown"
        );
    }

    /// Issue #994, small UI: a 300 % display and a host that never sets the factor.
    #[test]
    fn without_a_host_factor_the_system_scale_renders_and_sizes_the_window() {
        let (window, report) = scales(None, 3.0, false);
        assert_eq!(window, 3.0);
        assert_eq!(scaled((1000, 600), report), (3000, 1800));
    }

    #[test]
    fn a_larger_host_factor_wins_and_is_not_applied_twice() {
        let (window, report) = scales(Some(3.0), 2.0, false);
        assert_eq!(window, 3.0);
        assert_eq!(scaled((1280, 820), report), (1280, 820));
    }

    /// Issue #994, small UI: the host sets 1.0 on a 200 % screen. The editor still renders at the
    /// screen's scale, and the wrapper's `size() * 1.0` is the size of that window.
    #[test]
    fn a_host_factor_below_the_dpi_does_not_shrink_the_ui() {
        let (window, report) = scales(Some(1.0), 2.0, false);
        assert_eq!((window, report), (2.0, 2.0));
        let (window, report) = scales(Some(1.25), 1.5, false);
        assert_eq!(window, 1.5);
        assert!((report * 1.25 - 1.5).abs() < 1e-6);
        assert_eq!(scales(Some(0.0), 2.0, false), (2.0, 2.0), "unusable factor");
    }

    #[test]
    fn outside_windows_the_host_factor_is_used_as_it_is() {
        assert_eq!(host_scales(Some(0.5)), (0.5, 1.0));
        assert_eq!(host_scales(Some(2.0)), (2.0, 1.0));
        assert_eq!(host_scales(None), (1.0, 1.0));
    }

    /// Issue #994, Ableton Live with auto-scale on: the window is at 96 DPI and enlarged by
    /// Windows, so a factor of 2 from the host would draw twice the size of the window.
    #[test]
    fn a_stretched_window_cancels_the_host_factor() {
        let (window, report) = scales(Some(2.0), 1.0, true);
        assert_eq!((window, report), (1.0, 0.5));
    }

    /// Issue #994, clipped UI: 1280 x 820 at 300 % is 3840 x 2460, larger than a 4K screen.
    #[test]
    fn a_size_larger_than_the_screen_is_shrunk_to_fit() {
        let fitted = fit_logical((1280, 820), 3.0, Some((3840, 2088)));
        assert_eq!(fitted, (1152, 626));
        assert!(fitted.0 * 3 < 3840 && fitted.1 * 3 < 2088);
    }

    /// A drag past the limit is reported as applied; a closed editor reports the size it will
    /// open with.
    #[test]
    fn only_a_closed_editor_shrinks_the_stored_size() {
        let screen = Some((1920, 1040));
        let big = (1850, 1000);
        assert_eq!(logical_size(Some(big), (800, 600), None, 1.0, screen), big);
        assert_eq!(logical_size(None, (800, 600), Some(big), 1.0, screen), big);
        assert_eq!(logical_size(None, big, None, 1.0, screen), (1728, 936));
    }

    /// Switching Live's auto-scale on and off again must come back to the first size.
    #[test]
    fn a_smaller_screen_does_not_change_the_stored_size() {
        let stored = (1280, 820);
        let sharp = Some((3840, 2088)); // 4K at 200 %, a DPI-aware window
        let stretched = Some((1920, 1044)); // the same screen as an unaware window sees it
        let first = logical_size(None, stored, None, 2.0, sharp);
        assert_eq!(first, stored);
        assert_eq!(logical_size(None, stored, None, 1.0, stretched), stored);
        let laptop = logical_size(None, stored, None, 1.5, Some((1920, 1032)));
        assert_eq!(laptop, (1152, 619), "fits a small screen");
        assert_eq!(logical_size(None, stored, None, 2.0, sharp), first);
    }

    #[test]
    fn the_largest_size_is_the_work_area_or_unknown() {
        assert_eq!(max_logical(2.0, Some((3840, 2088))), Some((1728, 939)));
        assert_eq!(max_logical(2.0, None), None);
        assert_eq!(max_logical(2.0, Some((0, 0))), None);
    }

    /// The host asked for the size before it set its factor: the same logical size is now twice as
    /// many pixels, so the host must be asked to resize. An unchanged pixel size needs no request.
    #[test]
    fn a_resize_is_needed_when_the_pixel_size_changed() {
        let logical = (1280, 820);
        let told = scaled(logical, 1.0);
        assert!(needs_resize(Some(told), logical, 2.0));
        assert!(!needs_resize(Some(scaled(logical, 3.0)), logical, 3.0));
        assert!(!needs_resize(None, logical, 2.0));
    }

    #[test]
    fn a_size_that_fits_or_an_unknown_screen_is_left_alone() {
        assert_eq!(
            fit_logical((1280, 820), 1.0, Some((1920, 1040))),
            (1280, 820)
        );
        assert_eq!(fit_logical((1280, 820), 3.0, None), (1280, 820));
        assert_eq!(fit_logical((1280, 820), 3.0, Some((0, 0))), (1280, 820));
    }
}
