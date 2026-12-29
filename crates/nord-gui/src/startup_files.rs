//! What the windowed app opens at start: the backups, then the program file of the command line.

use crate::{app_log, show_opened_backup};
use nord_gui::audio::AudioHandle;
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::ModernUiState;
use nord_gui::panel::Stage4PanelState;
use std::path::{Path, PathBuf};

/// Opens `backups` in order, then `program` (`--program <file>` or a positional `.ns4p`). The
/// program goes last: its piano and sample names resolve against the open banks, and with no
/// bank open it loads without sounds. `explicit` is true for banks named on the command line.
pub(crate) fn open_startup_files(
    library: &mut BackupLibraryState,
    modern: &mut ModernUiState,
    panel: &mut Stage4PanelState,
    audio: &AudioHandle,
    backups: Vec<PathBuf>,
    explicit: bool,
    program: Option<PathBuf>,
) {
    for path in backups {
        match library.add_backup_path(&path) {
            Ok(report) if explicit => {
                if report.primary {
                    modern.bank_path_input = path.display().to_string();
                }
                show_opened_backup(modern);
            }
            Ok(report) => {
                if report.primary {
                    modern.bank_path_input = path.display().to_string();
                }
                println!("[GUI] Opened/merged library: {}", path.display());
                app_log(&format!(
                    "opened library {} ({} programs)",
                    path.display(),
                    library.programs.len()
                ));
            }
            Err(e) => {
                eprintln!("[GUI] Could not open backup '{}': {e}", path.display());
                app_log(&format!("could not open library {}: {e}", path.display()));
                library.error_message = Some(e);
            }
        }
    }
    if let Some(path) = program {
        open_startup_program(library, &path, panel, audio);
    }
}

/// Opens one program file with the loader of a dropped CBIN file.
fn open_startup_program(
    library: &mut BackupLibraryState,
    path: &Path,
    panel: &mut Stage4PanelState,
    audio: &AudioHandle,
) {
    match library.open_cbin_file(path, panel, audio) {
        Ok(opened) => println!("[GUI] Opened {}: {opened:?}", path.display()),
        Err(e) => {
            eprintln!("[GUI] Could not open program file: {e}");
            app_log(&format!("could not open program file: {e}"));
            library.error_message = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::{nord_name_hash, stored_archive, ProgramDecoded};
    use nord_core::synth::SynthOscMode;
    use nord_gui::audio::AudioCommand;
    use std::time::{Duration, Instant};

    const PIANO: &str = "Demo Grand";
    const SAMPLE: &str = "Demo Strings";

    /// The smallest `.npno` that decodes: the headers, one channel and no strokes.
    fn npno() -> Vec<u8> {
        let mut d = vec![0u8; 0x800];
        d[0..4].copy_from_slice(b"CBIN");
        d[4] = 1;
        d[8..12].copy_from_slice(b"npno");
        d[0x2C..0x30].copy_from_slice(b"CNSP");
        d[0x064B] = 1;
        d
    }

    fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], version: u32, payload: &[u8]) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&version.to_be_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
    }

    /// A `.nsmp4` of one zone and one mono stroke of two silent frames.
    fn nsmp4() -> Vec<u8> {
        let mut d = vec![0u8; 0x3C];
        d[0..4].copy_from_slice(b"CBIN");
        d[4] = 1;
        d[8..12].copy_from_slice(b"nsmp");
        d[0x2C..0x30].copy_from_slice(b"NSMP");
        let mut hdr = [0u8; 112];
        hdr[10..10 + SAMPLE.len()].copy_from_slice(SAMPLE.as_bytes());
        chunk(&mut d, b"\0hdr", 11, &hdr);
        chunk(&mut d, b"\0sty", 1, &[1; 108]);
        let mut map = vec![0u8; 0x536];
        map[0x525] = 1;
        map[0x527] = 127;
        chunk(&mut d, b"\0map", 21, &map);
        let mut stk = vec![0u8; 0x44];
        stk[8] = 1;
        stk[0x15] = 1;
        stk[0x1E] = 2;
        stk[0x27] = 3;
        for _ in 0..2 {
            // 32 samples of 16 bits, order 4
            stk.extend_from_slice(&(32u32 | 4 << 14 | 15 << 19).to_be_bytes());
            stk.extend_from_slice(&[0; 64]);
        }
        stk.extend_from_slice(&0x0080_0020u32.to_be_bytes());
        chunk(&mut d, b"\0stk", 11, &stk);
        d
    }

    #[test]
    fn a_command_line_program_loads_its_sounds_from_the_backup_opened_with_it() {
        let dir = std::env::temp_dir().join(format!("nd-startup-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let bank = dir.join("bank.ns4b");
        let zip = stored_archive(&[
            (&format!("Piano/Grand/{PIANO}.npno"), &npno()[..]),
            (&format!("Samp Lib/Strings/{SAMPLE}.nsmp4"), &nsmp4()[..]),
        ])
        .expect("zip");
        std::fs::write(&bank, zip).expect("write bank");
        let mut prog = ProgramDecoded::default();
        prog.piano.layer_a.enabled = true;
        prog.piano.layer_a.name_hash = nord_name_hash(PIANO);
        prog.synth.layer_a.enabled = true;
        prog.synth.layer_a.osc_mode = SynthOscMode::Sample;
        prog.synth.layer_a.sample_id = nord_name_hash(SAMPLE);
        let file = dir.join("My Song.ns4p");
        let bytes = prog.to_cbin_file(0, 0).expect("cbin").to_bytes();
        std::fs::write(&file, bytes).expect("write program");

        let (audio, rx) = AudioHandle::new();
        let mut library = BackupLibraryState::new();
        let mut modern = ModernUiState::new(false);
        let mut panel = Stage4PanelState::default();
        open_startup_files(
            &mut library,
            &mut modern,
            &mut panel,
            &audio,
            vec![bank],
            true,
            Some(file),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        while library.is_busy() && Instant::now() < deadline {
            library.poll_results(&mut panel, &audio);
            std::thread::sleep(Duration::from_millis(5));
        }
        std::fs::remove_dir_all(&dir).ok();

        let sent: Vec<AudioCommand> = rx.try_iter().collect();
        assert!(sent.iter().any(|c| matches!(
            c,
            AudioCommand::LoadProgram(p) if p.name == "My Song"
        )));
        assert!(sent.iter().any(|c| matches!(
            c,
            AudioCommand::LoadPianoSound {
                slot_b: false,
                sound: Some(_)
            }
        )));
        assert!(sent.iter().any(|c| matches!(
            c,
            AudioCommand::LoadSynthSample {
                layer_idx: 0,
                sound: Some(_)
            }
        )));
        assert_eq!(library.error_message, None);
    }
}
