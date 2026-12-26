//! Which way a frame reaches the window (nd matrix 1, issue #994). No GL and no window, so
//! `nord-plugin` runs these tests on every platform.

/// How frames are shown. Only Windows can copy them; elsewhere the GL driver presents them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CopyPresent {
    /// The driver presents; copy only if it sized the window wrongly.
    #[default]
    Auto,
    /// Copy (`copy_present.rs`); the driver presents if that path cannot be set up.
    Always,
    /// The driver presents, whatever it shows.
    Never,
}

impl CopyPresent {
    /// The mode for `value`, the content of `ND_MATRIX_1_COPY_PRESENT`: `0` never copies, `1`
    /// always does, and otherwise `missized` decides whether to copy from the start.
    pub fn choose(value: Option<&str>, missized: impl FnOnce() -> bool) -> Self {
        match value {
            Some("0") => Self::Never,
            Some("1") => Self::Always,
            _ if missized() => Self::Always,
            _ => Self::Auto,
        }
    }

    /// Whether to switch to copying after the driver gave a window `client` pixels wide a first
    /// viewport only `viewport` pixels wide.
    ///
    /// ASSUMED: below 90 % is the driver error of `copy_present.rs`, not rounding. A log of both
    /// numbers on an affected machine would confirm it.
    pub fn switches(self, viewport: i32, client: i32) -> bool {
        self == Self::Auto && viewport > 0 && i64::from(viewport) * 10 < i64::from(client) * 9
    }
}

/// Sets up an optional backend. A failure, or a panic (`glow` panics on a missing GL function),
/// gives `None`, so the caller keeps the driver's path instead of taking the host down.
#[cfg(any(windows, test))]
pub fn try_setup<T>(setup: impl FnOnce() -> Option<T>) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(setup))
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::{try_setup, CopyPresent};

    #[test]
    fn the_override_wins_over_what_was_measured() {
        let asked = || panic!("measured");
        assert_eq!(CopyPresent::choose(Some("0"), asked), CopyPresent::Never);
        assert_eq!(CopyPresent::choose(Some("1"), asked), CopyPresent::Always);
        assert_eq!(CopyPresent::choose(None, || true), CopyPresent::Always);
        assert_eq!(CopyPresent::choose(Some(""), || false), CopyPresent::Auto);
    }

    #[test]
    fn only_auto_switches_and_only_for_a_small_viewport() {
        assert!(CopyPresent::Auto.switches(1280, 3840));
        assert!(!CopyPresent::Auto.switches(3840, 3840));
        assert!(!CopyPresent::Auto.switches(0, 3840), "unknown");
        assert!(!CopyPresent::Never.switches(1280, 3840), "0 means never");
        assert!(!CopyPresent::Always.switches(1280, 3840), "already tried");
    }

    #[test]
    fn a_setup_that_fails_or_panics_gives_nothing() {
        assert_eq!(try_setup(|| Some(1)), Some(1));
        assert_eq!(try_setup(|| None::<u8>), None);
        assert_eq!(try_setup(|| -> Option<u8> { panic!("no GL") }), None);
    }
}
