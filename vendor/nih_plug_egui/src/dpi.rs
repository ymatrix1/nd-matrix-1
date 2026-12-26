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

/// The DPI a thread reads on a monitor at `monitor` DPI. `awareness` is a `DPI_AWARENESS` value:
/// 0 unaware, 1 system aware (reads `system`), 2 per monitor aware.
#[cfg_attr(not(windows), allow(dead_code))]
fn dpi_seen(awareness: i32, monitor: u32, system: u32) -> u32 {
    match awareness {
        0 => BASE_DPI as u32,
        1 => system,
        _ => monitor,
    }
}

/// Whether the GL driver would take the wrong size for a window of awareness `window` in a process
/// of awareness `process`, on any of the `monitors` (their DPI), so that dragging the editor to
/// another screen needs no second choice (issue #994).
///
/// VERIFIED in a user's Live 12 at 300 % and by NVIDIA forum topic 79615: the driver measures the
/// window on threads with the awareness of the process. In a host that makes only its plugin
/// windows DPI aware that is unaware, and the picture is enlarged a second time.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn driver_missizes(window: i32, process: i32, system: u32, monitors: &[u32]) -> bool {
    let known = |awareness: i32| (0..=2).contains(&awareness);
    known(window)
        && known(process)
        && monitors.iter().any(|&monitor| {
            let (window, process) = (
                dpi_seen(window, monitor, system),
                dpi_seen(process, monitor, system),
            );
            window != 0 && process != 0 && window != process
        })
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

/// [`scales`] where the host's factor is used as it is, also below 1.0: on Linux and macOS, where
/// nothing reports a DPI to compare with, and in the stand-alone app, whose factor is the user's
/// `--dpi-scale`. It is the factor baseview gets, and the wrapper applies it to `size()`.
pub(crate) fn host_scales(host: Option<f32>) -> (f32, f32) {
    (host.unwrap_or(1.0), 1.0)
}

/// [`scales`] for Windows; `standalone` is the app that opens the host window itself, from the
/// same factor, so nothing there is enlarged a second time.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn windows_scales(
    standalone: bool,
    host: Option<f32>,
    system: f32,
    stretched: bool,
) -> (f32, f32) {
    if standalone {
        host_scales(host)
    } else {
        scales(host, system, stretched)
    }
}

/// The scales for a VST3 view found to multiply by `view` although the editor was not told so
/// ([`reused_view_factor`]): the window stays at the DPI scale and `size() * view` is its size.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn view_scales(view: f32, system: f32) -> (f32, f32) {
    (system, system / view)
}

/// Whether a host window of `got` pixels is `told * factor`, up to the rounding of `size()`.
///
/// ASSUMED: 2 pixels. A host's frame that is off by more would need to be measured in that host.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn frame_fits(told: (u32, u32), factor: f32, got: (u32, u32)) -> bool {
    let fits = |told: u32, got: u32| (told as f32 * factor - got as f32).abs() <= 2.0;
    fits(told.0, got.0) && fits(told.1, got.1)
}

/// The factor of a VST3 view the editor is attached to again. The editor forgot `last` on close,
/// because a new view starts at 1.0, but the same view keeps it. After a resize request the host's
/// window (`parent`) is `reported`, the `size()` it was given, times the view's factor.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn reused_view_factor(
    last: Option<f32>,
    reported: (u32, u32),
    parent: (u32, u32),
) -> Option<f32> {
    let factor = last.filter(|f| f.is_finite() && *f > 0.0 && (*f - 1.0).abs() > 0.01)?;
    frame_fits(reported, factor, parent).then_some(factor)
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

/// The resize an open window needs after the host restored a `stored` size, `None` if it already
/// has the size it would open with.
pub(crate) fn restore_request(
    stored: (u32, u32),
    shown: Option<(u32, u32)>,
    scale: f32,
    work_area: Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    let fitted = fit_logical(stored, scale, work_area);
    (shown != Some(fitted)).then_some(fitted)
}

/// The size to store once the window took `applied`. The stored size fitted to the screen is what
/// `spawn` and a restore ask for, not the user's choice, so it leaves the stored one alone.
pub(crate) fn stored_after_resize(
    applied: (u32, u32),
    stored: (u32, u32),
    scale: f32,
    work_area: Option<(u32, u32)>,
) -> (u32, u32) {
    if applied == fit_logical(stored, scale, work_area) {
        stored
    } else {
        applied
    }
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
        assert!(driver_missizes(2, 0, 96, &[288]), "Live, Cubase");
        assert!(
            driver_missizes(0, 2, 96, &[288]),
            "auto-scale in an aware process"
        );
        assert!(!driver_missizes(2, 2, 288, &[288, 96]), "Reaper");
        assert!(
            !driver_missizes(0, 0, 96, &[288, 96]),
            "auto-scale on, stand-alone"
        );
        assert!(!driver_missizes(2, 0, 96, &[96, 96]), "no HiDPI screen");
        assert!(!driver_missizes(2, 1, 192, &[192]), "system aware host");
        assert!(!driver_missizes(-1, 0, 96, &[288]), "unknown");
        assert!(!driver_missizes(2, 0, 96, &[]) && !driver_missizes(2, 0, 96, &[0]));
    }

    /// Opened on the 100 % screen and dragged to the HiDPI one: the choice is made for both.
    #[test]
    fn any_connected_screen_decides_the_choice() {
        assert!(driver_missizes(2, 0, 96, &[96, 192]));
        assert!(driver_missizes(2, 1, 192, &[192, 96]));
    }

    #[test]
    fn the_stand_alone_app_keeps_its_scale_argument() {
        assert_eq!(windows_scales(true, Some(2.0), 1.0, true), (2.0, 1.0));
        assert_eq!(windows_scales(true, Some(0.5), 2.0, false), (0.5, 1.0));
        assert_eq!(windows_scales(false, Some(2.0), 1.0, true), (1.0, 0.5));
    }

    /// The same view attached again keeps multiplying by the factor the editor forgot.
    #[test]
    fn a_view_attached_again_is_found_by_the_size_of_its_window() {
        let told = (800, 600);
        assert_eq!(reused_view_factor(Some(2.0), told, (1600, 1200)), Some(2.0));
        assert_eq!(reused_view_factor(Some(1.5), told, (1201, 899)), Some(1.5));
        let (window, report) = view_scales(2.0, 2.0);
        assert_eq!((window, report), (2.0, 1.0));
        assert_eq!(scaled((400, 300), report), (400, 300), "x 2 is the window");
    }

    /// After the correction the host's window has to be the editor's, or it is taken back.
    #[test]
    fn a_frame_that_did_not_follow_does_not_fit() {
        assert!(frame_fits((800, 600), 1.0, (801, 600)), "rounding");
        assert!(!frame_fits((800, 600), 1.0, (1600, 1200)), "kept");
    }

    /// The shrink bug must stay fixed: a new view multiplies by 1.
    #[test]
    fn a_new_view_is_not_taken_for_the_old_one() {
        let told = (800, 600);
        assert_eq!(reused_view_factor(Some(2.0), told, told), None);
        assert_eq!(reused_view_factor(Some(2.0), told, (1600, 900)), None);
        assert_eq!(reused_view_factor(Some(1.0), told, told), None);
        assert_eq!(reused_view_factor(None, told, (1600, 1200)), None);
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
    fn a_size_restored_into_an_open_window_is_fitted_and_kept() {
        let screen = Some((1920, 1040));
        let restored = (2000, 1200);
        let request = restore_request(restored, Some((1280, 820)), 1.0, screen);
        assert_eq!(request, Some((1728, 936)));
        assert_eq!(
            stored_after_resize((1728, 936), restored, 1.0, screen),
            restored
        );
        assert_eq!(restore_request(restored, request, 1.0, screen), None);
        let small = restore_request((900, 600), request, 1.0, screen);
        assert_eq!(small, Some((900, 600)));
    }

    #[test]
    fn a_size_the_user_dragged_to_is_stored() {
        let screen = Some((1920, 1040));
        let dragged = stored_after_resize((1000, 700), (1280, 820), 1.0, screen);
        assert_eq!(dragged, (1000, 700));
        let from_big = stored_after_resize((1500, 900), (2000, 1200), 1.0, screen);
        assert_eq!(from_big, (1500, 900));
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
