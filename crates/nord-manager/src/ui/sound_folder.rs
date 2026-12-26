//! The "Sound folder" view: the pianos and samples of the opened folder, their size, whether the
//! base backup has them and how many programs use them.

use super::text::{count, megabytes};
use super::{ManagerApp, CHANGED};
use crate::sounds::{self, FolderStatus};
use eframe::egui::{self, RichText};
use nord_core::cbin::SoundKind;

fn status_text(s: FolderStatus) -> &'static str {
    match s {
        FolderStatus::InBase => "in the backup",
        FolderStatus::Differs => "backup has another version",
        FolderStatus::WillBeAdded => "added on save",
        FolderStatus::NotInBase => "not in the backup",
    }
}

fn kind_text(k: SoundKind) -> &'static str {
    match k {
        SoundKind::Piano => "Piano",
        SoundKind::Sample => "Sample",
    }
}

impl ManagerApp {
    /// Forgets the sound folder: meters and later saves no longer use it.
    fn close_folder(&mut self) {
        if self.folder.take().is_some() {
            self.status = "Sound folder closed.".into();
            self.error = None;
        }
    }

    pub(super) fn sound_folder_view(&mut self, ui: &mut egui::Ui) {
        let Some(folder) = &self.folder else {
            ui.label("Open a sound folder, or drop one on this window.");
            return;
        };
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(folder.root.display().to_string()).strong());
            close = ui
                .button("Close folder")
                .on_hover_text("A save no longer copies files from it")
                .clicked();
        });
        if close {
            self.close_folder();
            return;
        }
        ui.label(
            RichText::new(
                "A save copies a file from here when a placed program needs it and no open \
                 library has it.",
            )
            .small(),
        );
        if folder.skipped > 0 {
            ui.label(format!(
                "{} could not be used.",
                count(folder.skipped, "file or folder", "files or folders")
            ));
        }
        let plan = self.plan.as_ref();
        let status = plan.map(|p| sounds::folder_status(p, &self.libs, folder));
        let users = plan.map(|p| sounds::folder_users(p, &self.libs, folder));
        egui::Grid::new("folder")
            .striped(true)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for head in ["Kind", "File", "Size", "Backup", "Programs"] {
                    ui.label(RichText::new(head).strong());
                }
                ui.end_row();
                for (i, f) in folder.sounds.iter().enumerate() {
                    ui.label(kind_text(f.kind));
                    ui.label(&f.relative);
                    ui.label(megabytes(f.size));
                    match status.as_ref().map(|s| s[i]) {
                        Some(s @ (FolderStatus::Differs | FolderStatus::WillBeAdded)) => {
                            ui.label(RichText::new(status_text(s)).color(CHANGED));
                        }
                        Some(s) => {
                            ui.label(status_text(s));
                        }
                        None => {
                            ui.label("no backup open");
                        }
                    }
                    ui.label(
                        users
                            .as_ref()
                            .map_or(String::from("-"), |u| u[i].to_string()),
                    );
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_folder_forgets_it() {
        let mut app = ManagerApp::new();
        app.folder = Some(Default::default());
        app.close_folder();
        assert!(app.folder.is_none());
        assert_eq!(app.status, "Sound folder closed.");
    }

    #[test]
    fn every_status_and_kind_has_its_own_words() {
        use FolderStatus::*;
        let words: std::collections::HashSet<_> = [InBase, Differs, WillBeAdded, NotInBase]
            .map(status_text)
            .into();
        assert_eq!(words.len(), 4);
        assert_ne!(kind_text(SoundKind::Piano), kind_text(SoundKind::Sample));
    }
}
