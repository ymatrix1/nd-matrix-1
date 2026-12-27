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

/// For the stand-alone app, which opens the host window itself: use the factor it sets as it is
/// (`--dpi-scale`), instead of weighing it against the DPI of the screen (issue #994). Windows only
/// behaves differently for it.
pub fn use_host_scale_factor() {
    editor::HOST_SCALE_AS_IS.store(true, Ordering::Relaxed);
}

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
        last_factor: Default::default(),
        view_factor: Default::default(),
        reported_size: AtomicCell::new(None),
    }))
}

/// State for an `nih_plug_egui` editor.
#[derive(Debug, Serialize, Deserialize)]
pub struct EguiState {
    /// The window's size in logical pixels before applying `scale_factor`.
    #[serde(with = "nih_plug::params::persist::serialize_atomic_cell")]
    size: AtomicCell<(u32, u32)>,

    /// The new size of the window, if it was requested to resize by the GUI.
    #[serde(skip)]
    requested_size: AtomicCell<Option<(u32, u32)>>,

    /// The logical size of the open window: `size` shrunk to fit the screen. `None` while closed.
    #[serde(skip)]
    shown: AtomicCell<Option<(u32, u32)>>,

    /// The host restored `size` and the open window has not taken it yet.
    #[serde(skip)]
    restored: AtomicBool,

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
        self.restored.store(true, Ordering::Release);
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
            requested_size: Default::default(),
            shown: Default::default(),
            restored: Default::default(),
            open: AtomicBool::new(false),
            host_stretch: Default::default(),
        })
    }

    /// Whether a restored size is waiting, cleared by asking (public so tests can see it).
    pub fn take_restored(&self) -> bool {
        self.restored.swap(false, Ordering::AcqRel)
    }

    /// Returns a `(width, height)` pair for the current size of the GUI in logical pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size.load()
    }

    /// The window on screen in logical pixels: `size()`, unless the editor fitted a larger stored
    /// size to a smaller screen (nd matrix 1).
    pub fn shown_size(&self) -> (u32, u32) {
        self.shown.load().unwrap_or_else(|| self.size())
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
        self.requested_size.store(Some(new_size));
    }

    /// The size asked for and not yet applied by the editor loop, if any (read-only; for tests).
    pub fn requested_size(&self) -> Option<(u32, u32)> {
        self.requested_size.load()
    }
}
