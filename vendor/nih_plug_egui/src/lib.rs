//! [egui](https://github.com/emilk/egui) editor support for NIH plug.
//!
//! TODO: Proper usage example, for now check out the gain_gui example

// See the comment in the main `nih_plug` crate
#![allow(clippy::type_complexity)]

use crossbeam::atomic::AtomicCell;
use egui::Context;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::{Editor, ParamSetter};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(not(feature = "opengl"))]
compile_error!("There's currently no software rendering support for egui");

/// Re-export for convenience.
pub use egui_baseview::egui;

mod close_plan;
mod dpi;
mod editor;
#[cfg(windows)]
mod module_pin;
pub mod resizable_window;
pub mod widgets;

/// Create an [`Editor`] instance using an [`egui`][::egui] GUI. Using the user state parameter is
/// optional, but it can be useful for keeping track of some temporary GUI-only settings. See the
/// `gui_gain` example for more information on how to use this. The [`EguiState`] passed to this
/// function contains the GUI's intitial size, and this is kept in sync whenever the GUI gets
/// resized. You can also use this to know if the GUI is open, so you can avoid performing
/// potentially expensive calculations while the GUI is not open. If you want this size to be
/// persisted when restoring a plugin instance, then you can store it in a `#[persist = "key"]`
/// field on your parameters struct.
///
/// See [`EguiState::from_size()`].
pub fn create_egui_editor<T, B, U>(
    egui_state: Arc<EguiState>,
    user_state: T,
    build: B,
    update: U,
) -> Option<Box<dyn Editor>>
where
    T: 'static + Send + Sync,
    B: Fn(&Context, &mut T) + 'static + Send + Sync,
    U: Fn(&Context, &ParamSetter, &mut T) + 'static + Send + Sync,
{
    Some(Box::new(editor::EguiEditor {
        egui_state,
        user_state: Arc::new(RwLock::new(user_state)),
        build: Arc::new(build),
        update: Arc::new(update),

        scaling_factor: Arc::new(AtomicCell::new(editor::UNSET_FACTOR)),
        window_scale: Default::default(),
        work_area: Default::default(),
        reported_size: AtomicCell::new(None),
    }))
}

/// State for an `nih_plug_egui` editor.
#[derive(Debug, Serialize, Deserialize)]
pub struct EguiState {
    /// The window's size in logical pixels before applying `scale_factor`.
    #[serde(with = "nih_plug::params::persist::serialize_atomic_cell")]
    size: AtomicCell<(u32, u32)>,

    /// NOTE (nd matrix 1): the size of the view that is not shown (`nord-plugin` has two), so that
    /// a project opens each at the size it was left with. `None` in older projects.
    #[serde(default, with = "nih_plug::params::persist::serialize_atomic_cell")]
    other_size: AtomicCell<Option<(u32, u32)>>,

    /// What `size` becomes when the requested size is applied, if that one was fitted to the screen.
    #[serde(skip)]
    preferred: AtomicCell<Option<(u32, u32)>>,

    /// The new size of the window, if it was requested to resize by the GUI.
    #[serde(skip)]
    requested_size: AtomicCell<Option<(u32, u32)>>,

    /// The logical size of the open window: `size` shrunk to fit the screen. `None` while closed.
    #[serde(skip)]
    shown: AtomicCell<Option<(u32, u32)>>,

    /// The largest logical size that fits the screen the editor was last opened on.
    #[serde(skip)]
    max_size: AtomicCell<Option<(u32, u32)>>,

    /// Whether the editor's window is currently open.
    #[serde(skip)]
    open: AtomicBool,

    /// How much Windows stretches the window, read when the editor opens (issue #994).
    #[serde(skip)]
    host_stretch: AtomicCell<Option<f32>>,
}

impl<'a> PersistentField<'a, EguiState> for Arc<EguiState> {
    fn set(&self, new_value: EguiState) {
        self.size.store(new_value.size.load());
        self.other_size.store(new_value.other_size.load());
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&EguiState) -> R,
    {
        f(self)
    }
}

impl EguiState {
    /// Initialize the GUI's state. This value can be passed to [`create_egui_editor()`]. The window
    /// size is in logical pixels, so before it is multiplied by the DPI scaling factor.
    pub fn from_size(width: u32, height: u32) -> Arc<EguiState> {
        Arc::new(EguiState {
            size: AtomicCell::new((width, height)),
            other_size: Default::default(),
            preferred: Default::default(),
            requested_size: Default::default(),
            shown: Default::default(),
            max_size: Default::default(),
            open: AtomicBool::new(false),
            host_stretch: Default::default(),
        })
    }

    /// Returns a `(width, height)` pair for the current size of the GUI in logical pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size.load()
    }

    /// The logical size of the open window, smaller than [`size`](Self::size) when the screen is;
    /// `None` while closed.
    pub fn shown_size(&self) -> Option<(u32, u32)> {
        self.shown.load()
    }

    /// Set by the editor when it opens (public so UI tests can stand in for it).
    pub fn set_shown_size(&self, size: Option<(u32, u32)>) {
        self.shown.store(size);
    }

    /// Set by the editor when it opens (public so UI tests can stand in for a small screen).
    pub fn set_max_size(&self, size: Option<(u32, u32)>) {
        self.max_size.store(size);
    }

    /// `size` shrunk per axis to the screen the editor is on; unchanged when that is unknown.
    pub fn fit_screen(&self, size: (u32, u32)) -> (u32, u32) {
        let max = self.max_size.load().unwrap_or((u32::MAX, u32::MAX));
        (size.0.min(max.0), size.1.min(max.1))
    }

    /// Whether the GUI is currently visible.
    // Called `is_open()` instead of `open()` to avoid the ambiguity.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// The factor by which the OS enlarges the editor's bitmap, so it looks blurry; `None` when it
    /// draws at native resolution. Only Windows reports one.
    pub fn host_stretch(&self) -> Option<f32> {
        self.host_stretch.load()
    }

    /// Set by the editor when it opens (public so UI tests can stand in for Windows).
    pub fn set_host_stretch(&self, factor: Option<f32>) {
        self.host_stretch.store(factor);
    }

    /// Set the new size that will be used to resize the window if the host allows.
    pub fn set_requested_size(&self, new_size: (u32, u32)) {
        self.preferred.store(None);
        self.requested_size.store(Some(new_size));
    }

    /// Asks for `shown`, a size fitted to this screen, and keeps `size` as the user's own: it is
    /// what the project saves, so another screen opens the editor at its full size again.
    pub fn request_fitted(&self, shown: (u32, u32), size: (u32, u32)) {
        self.preferred.store(Some(size));
        self.requested_size.store(Some(shown));
    }

    /// The size of the view that is not shown.
    pub fn other_size(&self) -> Option<(u32, u32)> {
        self.other_size.load()
    }

    /// See [`other_size`](Self::other_size).
    pub fn set_other_size(&self, size: Option<(u32, u32)>) {
        self.other_size.store(size);
    }

    /// The size asked for and not yet applied by the editor loop, if any (read-only; for tests).
    pub fn requested_size(&self) -> Option<(u32, u32)> {
        self.requested_size.load()
    }
}
