//! SOUND MEMORY of the Library tab (bean `ns4-3l0e`): the memory meters of the opened backup, and
//! a report of a folder of `.npno` / `.nsmp4` files and of repeated sounds and programs
//! (`docs/specs/library-manager.md` section 7). Read-only: nothing is added, changed or removed.

mod report;

use crate::library::BackupLibraryState;
use crate::modern_ui::state::{ModernUiState, PickTarget};
use crate::modern_ui::theme::{self, ACCENT_ORGAN, TEXT_MUTED};
use egui::{RichText, Ui};
use nord_core::cbin::sound_report::{
    archive_memory, megabytes, meter_text, DuplicateGroup, NameMatch,
};
use nord_core::cbin::SoundKind;
pub use report::SoundReport;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// Most rows of one list: the drawer is not a file manager.
const ROWS: usize = 100;

type Job = Arc<Mutex<Receiver<Result<SoundReport, String>>>>;

/// The folder field, the running scan and its last answer.
#[derive(Clone, Default)]
pub struct SoundLibraryUi {
    pub folder_input: String,
    job: Option<Job>,
    result: Option<Arc<Result<SoundReport, String>>>,
}

impl SoundLibraryUi {
    /// Starts a scan of the typed folder (if any) against the opened backup, off the UI thread.
    pub fn scan(&mut self, library: &BackupLibraryState) {
        if self.job.is_some() {
            return;
        }
        let folder = Some(self.folder_input.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let backup = library.archive.clone().zip(library.backup_path.clone());
        if folder.is_none() && backup.is_none() {
            return;
        }
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("ndm1-sound-report".into())
            .spawn(move || {
                let _ = tx.send(report::build(backup, folder));
            });
        match spawned {
            Ok(_) => {
                self.job = Some(Arc::new(Mutex::new(rx)));
                self.result = None;
            }
            Err(e) => self.result = Some(Arc::new(Err(e.to_string()))),
        }
    }

    /// Takes a finished scan; `true` while one still runs.
    fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        let answer = match job.lock().map(|rx| rx.try_recv()) {
            Ok(Ok(answer)) => answer,
            Ok(Err(TryRecvError::Empty)) => return true,
            _ => Err("the scan stopped".into()),
        };
        self.job = None;
        self.result = Some(Arc::new(answer));
        false
    }
}

fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(10.5).color(TEXT_MUTED));
}

/// Height and corner radius of a sound memory meter track (points).
const METER_H: f32 = 8.0;
const METER_RADIUS: u8 = 4;
const METER_TOOLTIP: &str =
    "Every sound of the backup, by file size. 1 GB = 1024 MB. The instrument's own count \
     may differ slightly.";

fn meter_track_color() -> egui::Color32 {
    if theme::is_light_mode() {
        theme::bg_surface_3()
    } else {
        theme::bg_surface_2()
    }
}

fn meters(ui: &mut Ui, library: &BackupLibraryState) {
    let Some(archive) = &library.archive else {
        note(ui, "Open a .ns4b backup to see the memory its sounds take.");
        return;
    };
    let m = archive_memory(archive);
    let width = ui.available_width().max(0.0);
    let track_bg = meter_track_color();
    let track_stroke = egui::Stroke::new(1.0_f32, theme::border_subtle());
    let radius = egui::CornerRadius::same(METER_RADIUS);
    for (idx, meter) in [m.piano, m.sample].into_iter().enumerate() {
        if idx > 0 {
            ui.add_space(4.0);
        }
        let over = meter.over() > 0;
        let fill = if over {
            ACCENT_ORGAN
        } else {
            theme::border_strong()
        };
        let frac = meter.fraction().clamp(0.0, 1.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(meter_text(&meter))
                    .size(10.5)
                    .color(theme::text_primary()),
            )
            .on_hover_text(METER_TOOLTIP);
            let (track, resp) =
                ui.allocate_exact_size(egui::vec2(width, METER_H), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect(
                track,
                radius,
                track_bg,
                track_stroke,
                egui::StrokeKind::Inside,
            );
            if frac > 0.0 {
                let mut filled = track;
                filled.max.x = track.left() + track.width() * frac;
                painter.rect_filled(filled, radius, fill);
            }
            resp.on_hover_text(METER_TOOLTIP);
            if over {
                note(ui, "Does not fit.");
            }
        });
    }
}

fn groups(ui: &mut Ui, title: &str, groups: &[DuplicateGroup]) {
    ui.label(RichText::new(title).size(11.0).strong());
    if groups.is_empty() {
        note(ui, "No duplicates.");
    }
    for g in groups.iter().take(ROWS) {
        note(ui, g.title.as_str());
        for m in &g.members {
            ui.label(RichText::new(format!("    {m}")).size(10.5));
        }
    }
}

fn status_text(m: Option<NameMatch>) -> &'static str {
    match m {
        Some(NameMatch::Same) => "in the backup",
        Some(NameMatch::OtherContent) => "backup has another version",
        Some(NameMatch::Absent) => "not in the backup",
        None => "no backup open",
    }
}

fn show_report(ui: &mut Ui, r: &SoundReport) {
    if let Some(root) = &r.folder {
        ui.label(RichText::new(format!("Folder {}", root.display())).strong());
        note(
            ui,
            format!(
                "{} sound files, {} files or folders could not be used.",
                r.rows.len(),
                r.skipped
            ),
        );
        for row in r.rows.iter().take(ROWS) {
            let kind = match row.kind {
                SoundKind::Piano => "Piano",
                SoundKind::Sample => "Sample",
            };
            ui.label(RichText::new(format!("{kind}  {}", row.name)).size(10.5));
            note(
                ui,
                format!(
                    "    {} · {} · used by {} programs",
                    megabytes(row.size),
                    status_text(row.status),
                    row.users
                ),
            );
        }
        if r.rows.len() > ROWS {
            note(
                ui,
                format!("{} more files not listed.", r.rows.len() - ROWS),
            );
        }
        groups(ui, "Duplicates in the folder", &r.folder_duplicates);
    }
    if r.has_backup {
        groups(ui, "Duplicate sounds in the backup", &r.backup_duplicates);
        ui.label(RichText::new("Programs in the banks").size(11.0).strong());
        if r.program_duplicates.is_empty() {
            note(ui, "No duplicates.");
        }
        for set in r.program_duplicates.iter().take(ROWS) {
            note(ui, format!("Same program in {} slots", set.len()));
            for slot in set {
                ui.label(RichText::new(format!("    {slot}")).size(10.5));
            }
        }
        if r.unread_programs > 0 {
            note(
                ui,
                format!("{} programs could not be read.", r.unread_programs),
            );
        }
    }
}

/// Widths of the folder row's buttons, those of the Library tab's other path rows.
const PICK_W: f32 = 110.0;
const SCAN_W: f32 = 76.0;

fn row_button(ui: &mut Ui, width: f32, label: &str) -> egui::Response {
    let text = egui::RichText::new(label)
        .size(10.0)
        .color(theme::text_primary());
    let button = egui::Button::new(text)
        .fill(theme::bg_surface_2())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_strong()))
        .corner_radius(egui::CornerRadius::same(5));
    ui.add_sized([width, 24.0], button)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The body of the SOUND MEMORY card.
pub(crate) fn render(ui: &mut Ui, modern: &mut ModernUiState, library: &BackupLibraryState) {
    let scanning = modern.sound_library.poll();
    if scanning {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    meters(ui, library);
    ui.add_space(6.0);
    let pick_busy = modern.is_file_pick_open();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        // As the sound bank row above: the buttons, two gaps and the field's 2 x 8 px margin.
        let picker_w = if cfg!(feature = "picker") {
            PICK_W + 6.0
        } else {
            0.0
        };
        let field_w = (ui.available_width() - picker_w - SCAN_W - 22.0).max(120.0);
        ui.add(
            egui::TextEdit::singleline(&mut modern.sound_library.folder_input)
                .hint_text("Folder of .npno / .nsmp4 files")
                .margin(egui::Margin::symmetric(8, 5))
                .desired_width(field_w),
        );
        #[cfg(feature = "picker")]
        if ui
            .add_enabled_ui(!pick_busy, |ui| row_button(ui, PICK_W, "Select Folder..."))
            .inner
            .clicked()
        {
            modern.start_file_pick(PickTarget::SoundFolder);
        }
        #[cfg(not(feature = "picker"))]
        let _ = (pick_busy, PickTarget::SoundFolder, PICK_W);
        let label = if scanning { "Scanning..." } else { "Scan" };
        if ui
            .add_enabled_ui(!scanning, |ui| row_button(ui, SCAN_W, label))
            .inner
            .on_hover_text("Lists the folder and looks for repeated sounds and programs")
            .clicked()
        {
            modern.sound_library.scan(library);
        }
    });
    match modern.sound_library.result.as_deref() {
        Some(Ok(report)) => show_report(ui, report),
        Some(Err(e)) => note(ui, format!("Error: {e}")),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn texts(modern: &mut ModernUiState, library: &BackupLibraryState) -> Vec<String> {
        let ctx = egui::Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| render(ui, modern, library));
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_folder_scan_is_listed_when_it_finishes() {
        let root = std::env::temp_dir().join(format!("ndm1-sound-ui-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Grand.npno"), b"CBIN\x01\0\0\0npnox").unwrap();
        let library = BackupLibraryState::new();
        let mut modern = ModernUiState::new(false);
        modern.sound_library.scan(&library);
        assert!(modern.sound_library.job.is_none(), "nothing to scan");

        modern.sound_library.folder_input = root.display().to_string();
        modern.sound_library.scan(&library);
        let start = Instant::now();
        while modern.sound_library.poll() {
            assert!(start.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(1));
        }
        let shown = texts(&mut modern, &library);
        let has = |s: &str| shown.iter().any(|t| t.contains(s));
        assert!(
            has("Piano  Grand.npno") && has("no backup open"),
            "{shown:?}"
        );
        assert!(has("Duplicates in the folder") && !has("Programs in the banks"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_folder_that_cannot_be_read_says_so() {
        let library = BackupLibraryState::new();
        let mut modern = ModernUiState::new(false);
        modern.sound_library.folder_input = "/no/such/folder/ndm1".into();
        modern.sound_library.scan(&library);
        while modern.sound_library.poll() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(texts(&mut modern, &library)
            .iter()
            .any(|t| t.starts_with("Error:")));
    }

    #[test]
    fn the_folder_field_and_its_buttons_are_one_height() {
        let mut modern = ModernUiState::new(true);
        let library = BackupLibraryState::new();
        let ctx = egui::Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| render(ui, &mut modern, &library));
        });
        let scan = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Scan" => Some(t.visual_bounding_rect()),
                _ => None,
            })
            .expect("the Scan button");
        let row: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect.y_range().contains(scan.center().y) => Some(r.rect),
                _ => None,
            })
            .filter(|r| r.height() < 40.0)
            .collect();
        assert!(row.len() >= 2, "{row:?}");
        for r in &row {
            assert!((r.height() - row[0].height()).abs() < 1.5, "{row:?}");
            assert!((r.center().y - row[0].center().y).abs() < 1.0, "{row:?}");
        }
    }

    fn library_with_sounds() -> BackupLibraryState {
        let bytes = nord_core::cbin::stored_archive(&[
            ("Piano/Grand/Grand.npno", [0u8; 4096].as_slice()),
            ("Samp Lib/Flute.nsmp4", [0u8; 256].as_slice()),
        ])
        .unwrap();
        let mut library = BackupLibraryState::new();
        library.archive = Some(Arc::new(
            nord_core::cbin::Ns4BackupArchive::from_bytes(&bytes).unwrap(),
        ));
        library
    }

    #[test]
    fn the_memory_meters_share_one_full_width_track_aligned_with_the_folder_row() {
        let mut modern = ModernUiState::new(true);
        let library = library_with_sounds();
        let ctx = egui::Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| render(ui, &mut modern, &library));
        });
        let tracks: Vec<&egui::epaint::RectShape> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if (r.rect.height() - METER_H).abs() < 0.5 && r.stroke.width > 0.0 =>
                {
                    Some(r)
                }
                _ => None,
            })
            .collect();
        assert_eq!(tracks.len(), 2, "{tracks:?}");
        assert!((tracks[0].rect.width() - tracks[1].rect.width()).abs() < 0.5);
        assert!((tracks[0].rect.left() - tracks[1].rect.left()).abs() < 0.5);
        assert_ne!(tracks[0].fill, egui::Color32::TRANSPARENT);
        assert_ne!(tracks[0].fill, theme::bg_inset());

        let scan = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Scan" => Some(t.visual_bounding_rect()),
                _ => None,
            })
            .expect("the Scan button");
        let row_left = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.rect.y_range().contains(scan.center().y) && r.rect.height() < 40.0 =>
                {
                    Some(r.rect.left())
                }
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        assert!(
            (tracks[0].rect.left() - row_left).abs() < 1.0,
            "track left {} != row left {row_left}",
            tracks[0].rect.left()
        );

        let labels: Vec<&egui::epaint::TextShape> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if t.galley.text().starts_with("Piano ")
                        || t.galley.text().starts_with("Sample ") =>
                {
                    Some(t)
                }
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 2, "expected Piano and Sample labels");
        let text_color = theme::text_primary();
        for (label, track) in labels.iter().zip(&tracks) {
            let lrect = label.visual_bounding_rect();
            assert!(
                lrect.bottom() <= track.rect.top() + 0.5,
                "label {lrect:?} should sit above track {:?}",
                track.rect
            );
            assert!(
                lrect.left() >= track.rect.left() - 0.5
                    && lrect.right() <= track.rect.right() + 0.5,
                "label {lrect:?} clipped outside track {:?}",
                track.rect
            );
            assert!(
                label
                    .galley
                    .job
                    .sections
                    .iter()
                    .all(|sec| sec.format.color == text_color),
                "label should use theme::text_primary()"
            );
        }
    }

    #[test]
    fn the_memory_meter_fills_stay_within_their_tracks() {
        let mut modern = ModernUiState::new(true);
        let library = library_with_sounds();
        let ctx = egui::Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| render(ui, &mut modern, &library));
        });
        let tracks: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if (r.rect.height() - METER_H).abs() < 0.5 && r.stroke.width > 0.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        let fills: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if (r.rect.height() - METER_H).abs() < 0.5 && r.stroke.width == 0.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!((tracks.len(), fills.len()), (2, 2));
        for (track, fill) in tracks.iter().zip(&fills) {
            assert!((fill.left() - track.left()).abs() < 0.5);
            assert!(fill.right() <= track.right() + 0.5);
            assert!(fill.width() > 0.0 && fill.width() < track.width());
        }
    }
}
