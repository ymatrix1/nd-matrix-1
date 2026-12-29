//! STORE / STORE AS of the Modern UI: asks the engine for the whole program and writes it as a
//! `.ns4p` file next to the preferences.
//!
//! Spec: `docs/specs/cbin-and-presets.md` section 5.8. The write happens a frame or so after the
//! button, when the snapshot comes back from the control thread. The plugin has no control
//! thread and keeps the preset without a file (the DAW project saves the program).

use super::state::ModernUiState;
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::library::{build_program_file, BackupLibraryState, StoreSource};
use crate::panel::Stage4PanelState;
use crossbeam_channel::{Receiver, Sender};
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::ProgramState;
use std::path::{Path, PathBuf};

/// Longest file name stem written.
const MAX_STEM: usize = 60;

type Reply = (u32, Box<ProgramState>);

#[derive(Debug)]
struct Pending {
    ticket: u32,
    preset_id: String,
    name: String,
    source: StoreSource,
    loaded: Option<Box<ProgramDecoded>>,
}

/// Snapshot requests in flight.
#[derive(Debug)]
pub struct ProgramStore {
    /// Where the files go instead of next to the preferences (tests).
    pub dir: Option<PathBuf>,
    next: u32,
    pending: Vec<Pending>,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
}

impl Default for ProgramStore {
    fn default() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            dir: None,
            next: 0,
            pending: Vec::new(),
            tx,
            rx,
        }
    }
}

/// `name` as a file name: letters, digits and a few marks, never empty, never hidden.
fn file_stem(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_()&+.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(MAX_STEM)
        .collect();
    let clean = clean.trim().trim_start_matches('.').trim();
    if clean.is_empty() {
        "Program".to_string()
    } else {
        clean.to_string()
    }
}

/// `<stem>.ns4p` in `dir`, numbered when another file has that name; `own` may be replaced.
fn free_path(dir: &Path, name: &str, own: Option<&Path>) -> PathBuf {
    let stem = file_stem(name);
    let mut path = dir.join(format!("{stem}.ns4p"));
    let mut n = 2;
    while path.exists() && own != Some(path.as_path()) {
        path = dir.join(format!("{stem} ({n}).ns4p"));
        n += 1;
    }
    path
}

/// Written aside and renamed, so a failed write never leaves half a program.
fn write_aside(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let aside = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&aside, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&aside, path).map_err(|e| e.to_string())
}

/// The folder of the stored programs; `None` when nothing is to be written to disk.
fn programs_dir(modern: &ModernUiState) -> Option<PathBuf> {
    modern.store.dir.clone().or_else(|| {
        modern
            .persist_paths
            .then(super::persist::default_prefs_path)
            .flatten()
            .and_then(|p| p.parent().map(|d| d.join("programs")))
    })
}

/// Memory Protect blocks STORE in the standalone app (manual OS v1.6x p.57). VERIFIED: default On
/// and the Store refusal = `bank0_CODE.bin@0xC0150540`, run in the ARM harness
/// (`tools/arm_store.py`, `docs/research/arm-oled-render.md` s12.2). The plugin keeps its presets
/// in the DAW project, so it is not gated there.
pub fn blocked(state: &Stage4PanelState, audio: &AudioHandle) -> bool {
    audio.control().is_some() && state.program_ui.menu.memory_protect()
}

/// What a blocked STORE tells the user.
pub const PROTECTED: &str = "Store Disabled: Memory Protected (Settings, System)";

/// Asks for the program being played, to be stored as the file of preset `preset_id`.
/// `false` when this app cannot store to a file (the plugin).
pub fn request(
    modern: &mut ModernUiState,
    preset_id: &str,
    state: &Stage4PanelState,
    audio: &AudioHandle,
    library: &BackupLibraryState,
) -> bool {
    if audio.control().is_none() {
        return false;
    }
    let Some(name) = modern.find_user_preset(preset_id).map(|p| p.name.clone()) else {
        return false;
    };
    let store = &mut modern.store;
    store.next = store.next.wrapping_add(1);
    store.pending.push(Pending {
        ticket: store.next,
        preset_id: preset_id.to_string(),
        name,
        source: StoreSource {
            solo: state.program_ui.solo,
            ..library.store_source()
        },
        loaded: state.loaded_program.clone(),
    });
    audio.send_command(AudioCommand::Program(ProgramEdit::Snapshot {
        ticket: store.next,
        reply: store.tx.clone(),
    }));
    true
}

fn write_one(
    modern: &mut ModernUiState,
    pending: &Pending,
    program: &ProgramState,
) -> Result<PathBuf, String> {
    let dir = programs_dir(modern).ok_or("no folder for stored programs")?;
    let file = build_program_file(program, &pending.source, pending.loaded.as_deref())?;
    let own = modern
        .find_user_preset(&pending.preset_id)
        .and_then(|p| p.file.clone());
    let path = free_path(&dir, &pending.name, own.as_deref());
    write_aside(&path, &file.to_bytes())?;
    if let Some(old) = own.filter(|o| *o != path && o.parent() == Some(dir.as_path())) {
        // the preset was renamed: its former file is this app's own
        let _ = std::fs::remove_file(old);
    }
    if let Some(entry) = modern
        .user_presets
        .iter_mut()
        .find(|p| p.id == pending.preset_id)
    {
        entry.file = Some(path.clone());
    }
    Ok(path)
}

/// Writes every program that arrived since the last frame.
pub fn poll(modern: &mut ModernUiState, now: f64) {
    while let Ok((ticket, program)) = modern.store.rx.try_recv() {
        let Some(at) = modern.store.pending.iter().position(|p| p.ticket == ticket) else {
            continue;
        };
        let pending = modern.store.pending.remove(at);
        match write_one(modern, &pending, &program) {
            Ok(path) => {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                modern.show_toast(format!("Stored {file}"), now);
            }
            Err(e) => modern.show_toast(format!("Store failed: {e}"), now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::CbinFile;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ndm1-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_are_safe_file_names_and_do_not_overwrite_another_file() {
        assert_eq!(file_stem("../a/b"), "_a_b");
        assert_eq!(file_stem("  "), "Program");
        let dir = scratch("names");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("A.ns4p"), b"x").unwrap();
        assert_eq!(free_path(&dir, "A", None), dir.join("A (2).ns4p"));
        let own = dir.join("A.ns4p");
        assert_eq!(free_path(&dir, "A", Some(&own)), own);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_stored_preset_writes_the_whole_program() {
        let dir = scratch("store");
        let mut modern = ModernUiState::new(true);
        modern.store.dir = Some(dir.clone());
        modern.save_name = "Whole".into();
        let id = modern.save_new_user_preset([0; 9], 0.5, 0.0);
        let (audio, _rx) = AudioHandle::standalone();
        let (tx, queued) = crossbeam_channel::unbounded();
        // the audio thread attaches the control thread's engine before its stream starts
        let link = audio.control().expect("standalone handle");
        assert_eq!(link.attach(48_000.0, tx, &queued), None);
        audio.send_command(AudioCommand::Program(ProgramEdit::Transpose(3)));
        let state = Stage4PanelState::default();
        let library = BackupLibraryState::new();
        assert!(request(&mut modern, &id, &state, &audio, &library));
        poll(&mut modern, 0.0);
        let path = modern.find_user_preset(&id).unwrap().file.clone().unwrap();
        assert_eq!(path, dir.join("Whole.ns4p"));
        let file = CbinFile::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file.decode_program().unwrap().global.transpose, 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn without_a_control_thread_nothing_is_requested() {
        let mut modern = ModernUiState::new(true);
        let id = modern.save_new_user_preset([0; 9], 0.5, 0.0);
        let (audio, _rx) = AudioHandle::new();
        let state = Stage4PanelState::default();
        let library = BackupLibraryState::new();
        assert!(!request(&mut modern, &id, &state, &audio, &library));
    }

    #[test]
    fn memory_protect_blocks_store_only_in_the_standalone_app() {
        let mut state = Stage4PanelState::default();
        let (plugin, _rx) = AudioHandle::new();
        let (app, _rx2) = AudioHandle::standalone();
        assert!(blocked(&state, &app), "on by default");
        assert!(!blocked(&state, &plugin));
        state.program_ui.menu.set_memory_protect(false);
        assert!(!blocked(&state, &app));
    }
}
