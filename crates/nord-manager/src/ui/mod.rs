//! The manager window: libraries on the left, the eight banks of the base backup in the centre.
//!
//! Every operation lives in the library modules (`plan`, `save`, `bundle`); this module only
//! draws and dispatches. State and file opening are here, the screens and the background jobs
//! are in the submodules.

mod banks;
mod duplicates;
mod jobs;
mod libraries;
mod meters;
mod sound_folder;
mod text;
mod top_bar;

use crate::bundle::Pick;
use crate::library::Library;
use crate::plan::{Plan, SlotId};
use eframe::egui::{self, Color32};
use jobs::Job;
use nord_core::cbin::SoundFolder;
use std::path::{Path, PathBuf};
use text::{count, is_backup, is_openable};

/// Name in the window title.
pub const DISPLAY_NAME: &str = "ND Manager";

/// Changed slots are drawn in this colour (amber).
const CHANGED: Color32 = Color32::from_rgb(234, 179, 8);
/// The selected slot (cyan).
const SELECTED: Color32 = Color32::from_rgb(34, 211, 238);
/// Errors in the status line (red).
const ERROR: Color32 = Color32::from_rgb(248, 113, 113);

/// What the centre of the window shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum View {
    #[default]
    Banks,
    SoundFolder,
    Duplicates,
}

/// The state of the window.
#[derive(Default)]
pub struct ManagerApp {
    libs: Vec<Library>,
    /// The bank layout being edited; `None` until a `.ns4b` is open.
    plan: Option<Plan>,
    /// Library whose programs the left panel lists.
    view_lib: usize,
    /// Bank shown in the centre (`0` = A).
    bank: u16,
    selected: Option<SlotId>,
    /// Slot waiting for a destination click (move / swap).
    moving: Option<SlotId>,
    /// Text of the rename field.
    rename: String,
    /// Search text of the program list.
    filter: String,
    /// Programs ticked for the next bundle export.
    picks: Vec<Pick>,
    status: String,
    error: Option<String>,
    job: Option<Job>,
    /// The sound folder opened last.
    folder: Option<SoundFolder>,
    view: View,
}

impl ManagerApp {
    /// An empty window with the start-up hint.
    pub fn new() -> Self {
        Self {
            status: "Open a .ns4b backup as the base and add .ns4pbundle bundles.".into(),
            ..Self::default()
        }
    }

    /// Opens a backup or bundle (the first `.ns4b` becomes the base of the plan), or a directory
    /// as the sound folder.
    pub fn open_path(&mut self, path: &Path) {
        if path.is_dir() {
            self.start_scan(path);
            return;
        }
        if !is_openable(path) {
            self.error = Some(format!("Unsupported file type: {}", path.display()));
            return;
        }
        if self.libs.iter().any(|l| l.path() == Some(path)) {
            self.status = "That file is already open.".into();
            self.error = None;
            return;
        }
        match Library::open(path) {
            Ok(lib) => {
                let id = self.libs.len();
                let mut status = format!(
                    "Opened {} ({}).",
                    lib.label,
                    count(lib.programs.len(), "program", "programs")
                );
                if lib.skipped_programs > 0 {
                    status.push_str(&format!(
                        " {} could not be read and {} left out.",
                        count(lib.skipped_programs, "program", "programs"),
                        if lib.skipped_programs == 1 {
                            "was"
                        } else {
                            "were"
                        },
                    ));
                }
                if self.plan.is_none() && is_backup(path) {
                    self.plan = Some(Plan::new(id, &lib));
                }
                self.libs.push(lib);
                self.view_lib = id;
                self.status = status;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Could not open it: {e}")),
        }
    }

    fn pick_and_open(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Nord backups and bundles", text::OPEN_EXTS)
            .add_filter("All files", &["*"])
            .pick_files()
        {
            for f in files {
                self.open_path(&f);
            }
        }
    }

    /// Draws one frame of the three panels.
    fn show(&mut self, ctx: &egui::Context) {
        self.poll_job(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for p in dropped {
            self.open_path(&p);
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| self.top_bar(ui));
        egui::SidePanel::left("libs")
            .default_width(380.0)
            .show(ctx, |ui| self.library_panel(ui));
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.view, View::Banks, "Banks");
                ui.selectable_value(&mut self.view, View::SoundFolder, "Sound folder");
                ui.selectable_value(&mut self.view, View::Duplicates, "Duplicates");
            });
            ui.separator();
            egui::ScrollArea::both()
                .id_salt(self.view as u8)
                .show(ui, |ui| match self.view {
                    View::Banks => self.banks(ui),
                    View::SoundFolder => self.sound_folder_view(ui),
                    View::Duplicates => self.duplicates_view(ui),
                });
        });
    }
}

impl eframe::App for ManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::fixtures::{archive, base, bundle, program};

    fn write_backup(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("nord-manager-{}-{name}", std::process::id()));
        let p = program(0, 0, None, None);
        std::fs::write(&path, archive(&[("Program/Bank A/One.ns4p", &p)])).unwrap();
        path
    }

    #[test]
    fn opening_the_wrong_type_a_missing_file_or_a_file_twice_is_reported() {
        let mut app = ManagerApp::new();
        app.open_path(Path::new("x.txt"));
        assert!(app
            .error
            .as_deref()
            .unwrap()
            .contains("Unsupported file type"));
        app.open_path(Path::new("/does/not/exist.ns4b"));
        assert!(app
            .error
            .as_deref()
            .unwrap()
            .starts_with("Could not open it"));
        assert!(app.plan.is_none());

        let path = write_backup("twice.ns4b");
        app.open_path(&path);
        assert!(app.plan.is_some(), "the first backup becomes the base");
        assert!(app.error.is_none());
        assert!(app.status.starts_with("Opened "));
        app.open_path(&path);
        assert_eq!(app.libs.len(), 1);
        assert_eq!(app.status, "That file is already open.");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_bundle_opened_first_does_not_become_the_base() {
        let path =
            std::env::temp_dir().join(format!("nord-manager-{}.ns4pbundle", std::process::id()));
        let p = program(6, 0, None, None);
        std::fs::write(&path, archive(&[("Program/Bank G/Lo-Fi.ns4p", &p)])).unwrap();
        let mut app = ManagerApp::new();
        app.open_path(&path);
        assert_eq!(app.libs.len(), 1);
        assert!(app.plan.is_none());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn place_never_targets_a_slot_in_a_bank_that_is_not_shown() {
        let mut app = ManagerApp::new();
        app.libs.push(base());
        app.plan = Some(Plan::new(0, &app.libs[0]));
        app.selected = Some((0, 0));
        assert_eq!(app.place_target(), Some((0, 0)));
        app.bank = 1; // the Bank B tab: A:11 stays selected but is off screen
        assert_eq!(app.place_target(), Some((1, 0)));
    }

    #[test]
    fn every_screen_draws_without_panicking() {
        let mut app = ManagerApp::new();
        let ctx = egui::Context::default();
        // Empty window.
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.show(ctx));
        // Base backup, a bundle, a selected slot, a pick, a pending change.
        app.libs.push(base());
        app.libs.push(bundle());
        let mut plan = Plan::new(0, &app.libs[0]);
        plan.clear((0, 1));
        app.plan = Some(plan);
        app.selected = Some((0, 0));
        app.moving = Some((0, 0));
        app.picks
            .push(crate::bundle::pick(1, "Program/Bank G/Lo-Fi.ns4p"));
        for view in 0..2 {
            app.view_lib = view;
            let _ = ctx.run(egui::RawInput::default(), |ctx| app.show(ctx));
        }
        app.selected = Some((3, 3));
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.show(ctx));
        // The other views, without and with a sound folder.
        let pad = crate::sounds::fixtures::sound("nsmp", b"pad");
        let (root, folder) = crate::sounds::fixtures::folder(
            "ui-draw",
            &[("Pad Z.nsmp4", &pad), ("Copy.nsmp4", &pad)],
        );
        for f in [None, Some(folder)] {
            app.folder = f;
            for view in [View::SoundFolder, View::Duplicates] {
                app.view = view;
                let _ = ctx.run(egui::RawInput::default(), |ctx| app.show(ctx));
            }
        }
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_directory_opens_as_the_sound_folder_in_the_background() {
        let pad = crate::sounds::fixtures::sound("nsmp", b"pad");
        let (root, _) = crate::sounds::fixtures::folder("ui-open-dir", &[("Pad.nsmp4", &pad)]);
        let mut app = ManagerApp::new();
        app.open_path(&root);
        let ctx = egui::Context::default();
        while app.job.is_some() {
            app.poll_job(&ctx);
            std::thread::yield_now();
        }
        assert_eq!(app.folder.as_ref().unwrap().sounds.len(), 1);
        assert_eq!(app.view, View::SoundFolder);
        assert!(app.status.starts_with("Sound folder"), "{}", app.status);
        std::fs::remove_dir_all(root).ok();
    }
}
