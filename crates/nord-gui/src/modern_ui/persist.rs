//! Disk persistence for ND Matrix 1 Modern UI preferences:
//! Favorites, User Presets, responsive LayoutMode, and per-app Audio Output Device (#739).

use super::menu_persist::{StoredMidiInput, StoredValue};
use super::state::{LayoutMode, ModernUiState, UserPresetEntry};
use crate::audio::audio_devices::AudioDeviceChoice;
use nord_core::midi_learn::MidiMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StoredPreset {
    pub(super) id: String,
    name: String,
    bank: String,
    pub(super) category: String,
    notes: String,
    drawbars: [u8; 9],
    synth_cutoff: f32,
    synth_res: f32,
    #[serde(default)]
    file: Option<PathBuf>,
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ModernUiPrefs {
    pub layout: String,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// The chosen theme (`true` light); absent while it follows the system. A file written
    /// before that option has it, so what it saved stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_mode: Option<bool>,
    /// Name of the chosen style (`ui_styles.json` holds the saved ones).
    #[serde(default)]
    pub ui_style: String,
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,
    #[serde(default)]
    pub window_pos: Option<[f32; 2]>,
    /// Last size the user gave the plugin editor window (logical pixels), for new instances.
    #[serde(default)]
    pub plugin_window_size: Option<[u32; 2]>,
    #[serde(default)]
    pub firmware_path: Option<String>,
    #[serde(default)]
    pub library_path: Option<String>,
    #[serde(default)]
    pub extra_library_paths: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_load_banks: bool,
    #[serde(default)]
    pub last_program_entry: Option<String>,
    pub audio_output_device: Option<String>,
    /// Audio buffer size picked in the standalone's settings; `None` is the driver default.
    #[serde(default)]
    pub audio_buffer_frames: Option<u32>,
    /// The performance footer (keybed) is hidden.
    #[serde(default)]
    pub keybed_hidden: bool,
    /// MIDI input picked in the standalone's settings; `None` is the first port found.
    #[serde(default)]
    pub midi_input: Option<StoredMidiInput>,
    /// MIDI output port picked in the standalone's settings; `None` is no output.
    #[serde(default)]
    pub midi_output: Option<StoredMidiInput>,
    /// Opt-in: an external MIDI clock sets the Master Clock (standalone, D1573).
    #[serde(default)]
    pub follow_midi_clock: bool,
    /// Opt-in: the arpeggiator of an Extern layer drives the MIDI out (standalone, D1573).
    #[serde(default)]
    pub extern_arp: bool,
    /// Opt-in: preset and Live Program Changes are acted on and sent (D1573 style).
    #[serde(default)]
    pub preset_pc: bool,
    /// Settings menu items that differ from their default, by item id (standalone only; a
    /// plugin's settings are host parameters).
    #[serde(default)]
    pub menu: BTreeMap<String, StoredValue>,
    /// MIDI learn bindings (standalone; a plugin keeps its own with its state).
    #[serde(default)]
    pub midi_map: MidiMap,
    pub favorites: Vec<String>,
    pub user_presets: Vec<StoredPreset>,
    pub next_user_seq: u32,
}

/// Companion JSON path (`modern_ui.json`) next to `nord_core::user_config::default_config_path()`.
pub fn default_prefs_path() -> Option<PathBuf> {
    nord_core::user_config::default_config_path()
        .and_then(|p| p.parent().map(|d| d.join("modern_ui.json")))
}

fn layout_to_str(m: LayoutMode) -> &'static str {
    match m {
        LayoutMode::Auto => "auto",
        LayoutMode::Inline => "inline",
        LayoutMode::Stacked => "stacked",
        LayoutMode::Compact => "compact",
    }
}

fn layout_from_str(s: &str) -> LayoutMode {
    match s {
        "inline" => LayoutMode::Inline,
        "stacked" => LayoutMode::Stacked,
        "compact" => LayoutMode::Compact,
        _ => LayoutMode::Auto,
    }
}

/// Sanitizes a saved window size so corrupted or tiny/minimized dimensions never break launch.
pub fn sanitize_window_size(size: Option<[f32; 2]>) -> Option<[f32; 2]> {
    let [w, h] = size?;
    if !w.is_finite() || !h.is_finite() || w < 720.0 || h < 520.0 || w > 7680.0 || h > 4320.0 {
        return None;
    }
    Some([w, h])
}

/// Sanitizes a saved window position so off-screen screenshot/minimized coordinates are ignored.
pub fn sanitize_window_pos(pos: Option<[f32; 2]>) -> Option<[f32; 2]> {
    let [x, y] = pos?;
    if !x.is_finite()
        || !y.is_finite()
        || !(-4000.0..=8000.0).contains(&x)
        || !(-2000.0..=4000.0).contains(&y)
    {
        return None;
    }
    Some([x, y])
}

/// The saved merged banks that still exist, as paths.
pub fn saved_extra_banks(modern: &ModernUiState) -> Vec<PathBuf> {
    modern
        .extra_bank_paths
        .iter()
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        .filter(|p| p.is_file())
        .collect()
}

/// Saves a `.ns4b` Sound Bank path to the shared `nord_core::library_setting` config
/// (shared between standalone and VST3/CLAP plugin instances — Issue #767).
pub fn persist_library_path(path: &Path) {
    if let Some(cfg) = nord_core::user_config::default_config_path() {
        let _ = nord_core::library_setting::set(path, &cfg);
    }
}

/// Captures persistable preferences from live `ModernUiState` and optional audio device name.
pub fn snapshot(modern: &ModernUiState, audio_device: Option<String>) -> ModernUiPrefs {
    let mut favorites: Vec<String> = modern.favorites.iter().cloned().collect();
    favorites.sort();
    let user_presets = modern
        .user_presets
        .iter()
        .map(|p| StoredPreset {
            id: p.id.clone(),
            name: p.name.clone(),
            bank: p.bank.clone(),
            category: p.category.clone(),
            notes: p.notes.clone(),
            drawbars: p.drawbars,
            synth_cutoff: p.synth_cutoff,
            synth_res: p.synth_res,
            file: p.file.clone(),
        })
        .collect();
    let non_empty = |s: &str| {
        let t = s.trim().trim_matches('"');
        (!t.is_empty()).then(|| t.to_string())
    };
    ModernUiPrefs {
        layout: layout_to_str(modern.layout).to_string(),
        ui_scale: modern.ui_scale.clamp(
            super::shortcuts::SCALE_RANGE.0,
            super::shortcuts::SCALE_RANGE.1,
        ),
        light_mode: modern.theme_choice(),
        ui_style: modern.ui_style.clone(),
        window_size: sanitize_window_size(modern.window_size),
        window_pos: sanitize_window_pos(modern.window_pos),
        plugin_window_size: None,
        firmware_path: non_empty(&modern.firmware_path_input),
        library_path: non_empty(&modern.bank_path_input),
        extra_library_paths: modern
            .extra_bank_paths
            .iter()
            .filter_map(|p| non_empty(p))
            .collect(),
        auto_load_banks: modern.auto_load_banks,
        last_program_entry: modern.last_program_entry.clone(),
        audio_output_device: audio_device,
        audio_buffer_frames: modern.audio_buffer_frames,
        keybed_hidden: modern.keybed_collapsed,
        midi_input: None,
        midi_output: None,
        follow_midi_clock: modern.follow_midi_clock,
        extern_arp: modern.extern_arp,
        preset_pc: modern.preset_pc,
        menu: BTreeMap::new(),
        midi_map: MidiMap::default(),
        favorites,
        user_presets,
        next_user_seq: modern.next_user_seq.max(1),
    }
}

/// Replaces the favorites and user presets with the saved ones.
pub fn apply_lists(prefs: &ModernUiPrefs, modern: &mut ModernUiState) {
    modern.favorites = prefs.favorites.iter().cloned().collect();
    modern.user_presets = prefs
        .user_presets
        .iter()
        .map(|p| UserPresetEntry {
            id: p.id.clone(),
            name: p.name.clone(),
            bank: p.bank.clone(),
            category: p.category.clone(),
            notes: p.notes.clone(),
            drawbars: p.drawbars,
            synth_cutoff: p.synth_cutoff,
            synth_res: p.synth_res,
            file: p.file.clone(),
        })
        .collect();
    modern.next_user_seq = prefs.next_user_seq.max(1);
}

/// Applies loaded preferences into `ModernUiState` and returns the saved `AudioDeviceChoice`.
pub fn apply(prefs: &ModernUiPrefs, modern: &mut ModernUiState) -> AudioDeviceChoice {
    modern.layout = layout_from_str(&prefs.layout);
    let (min, max) = super::shortcuts::SCALE_RANGE;
    if prefs.ui_scale >= min && prefs.ui_scale <= max {
        modern.ui_scale = prefs.ui_scale;
    }
    modern.set_theme_choice(prefs.light_mode);
    modern.ui_style.clone_from(&prefs.ui_style);
    modern.keybed_collapsed = prefs.keybed_hidden;
    modern.window_size = sanitize_window_size(prefs.window_size);
    modern.window_pos = sanitize_window_pos(prefs.window_pos);
    if let Some(fw) = &prefs.firmware_path {
        if modern.firmware_path_input.is_empty() {
            modern.firmware_path_input = fw.clone();
        }
    }
    if let Some(lib) = &prefs.library_path {
        if modern.bank_path_input.is_empty() {
            modern.bank_path_input = lib.clone();
        }
    }
    modern.extra_bank_paths = prefs.extra_library_paths.clone();
    modern.audio_buffer_frames = prefs.audio_buffer_frames;
    modern.auto_load_banks = prefs.auto_load_banks;
    modern.follow_midi_clock = prefs.follow_midi_clock;
    modern.extern_arp = prefs.extern_arp;
    modern.preset_pc = prefs.preset_pc;
    modern.last_program_entry = prefs.last_program_entry.clone();
    apply_lists(prefs, modern);
    match &prefs.audio_output_device {
        Some(name) if !name.trim().is_empty() => AudioDeviceChoice::Named(name.clone()),
        _ => AudioDeviceChoice::SystemDefault,
    }
}

/// Loads `ModernUiPrefs` from `path`, returning `None` if absent or unreadable.
pub fn load_from(path: &Path) -> Option<ModernUiPrefs> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Saves `ModernUiPrefs` to `path` (creating parent directories if needed).
pub fn save_to(path: &Path, prefs: &ModernUiPrefs) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(prefs).map_err(|e| e.to_string())?;
    // Written aside and renamed, so a reader never sees half a file.
    let aside = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&aside, json).map_err(|e| e.to_string())?;
    std::fs::rename(&aside, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opt_in_midi_settings_default_off_and_round_trip() {
        let old: ModernUiPrefs = serde_json::from_str(
            r#"{"layout":"auto","favorites":[],"user_presets":[],"next_user_seq":1,
                "audio_output_device":null}"#,
        )
        .unwrap();
        assert!(!old.follow_midi_clock && !old.extern_arp && !old.preset_pc);
        let mut modern = ModernUiState::new(true);
        modern.follow_midi_clock = true;
        modern.extern_arp = true;
        modern.preset_pc = true;
        let mut back = ModernUiState::new(true);
        apply(&snapshot(&modern, None), &mut back);
        assert!(back.follow_midi_clock && back.extern_arp && back.preset_pc);
    }

    #[test]
    fn the_saved_theme_stays_and_no_choice_is_not_written() {
        let json = serde_json::to_string(&snapshot(&ModernUiState::new(true), None)).unwrap();
        assert!(
            !json.contains("light_mode"),
            "older versions read it as a bool"
        );
        let mut modern = ModernUiState::new(true);
        apply(&serde_json::from_str(&json).unwrap(), &mut modern);
        assert_eq!(modern.theme_choice(), None);
        for saved in [true, false] {
            let old = json.replacen('{', &format!("{{\"light_mode\":{saved},"), 1);
            apply(&serde_json::from_str(&old).unwrap(), &mut modern);
            assert_eq!(modern.theme_choice(), Some(saved));
        }
    }

    #[test]
    fn a_text_size_above_140_percent_round_trips() {
        let mut modern = ModernUiState::new(true);
        modern.ui_scale = 2.5;
        let json = serde_json::to_string(&snapshot(&modern, None)).unwrap();
        let prefs: ModernUiPrefs = serde_json::from_str(&json).unwrap();
        let mut back = ModernUiState::new(true);
        apply(&prefs, &mut back);
        assert_eq!(back.ui_scale, 2.5);
    }

    #[test]
    fn prefs_round_trip_favorites_presets_layout_and_audio_device() {
        let mut s = ModernUiState::new(true);
        s.layout = LayoutMode::Stacked;
        s.set_theme_choice(Some(false));
        s.keybed_collapsed = true;
        s.window_size = Some([1440.0, 920.0]);
        s.window_pos = Some([120.0, 80.0]);
        s.firmware_path_input = "/tmp/NordOS.exe".into();
        s.bank_path_input = "/tmp/Factory.ns4b".into();
        s.extra_bank_paths = vec!["/tmp/WorshipPack.ns4b".into(), "/tmp/Synths.ns4b".into()];
        s.toggle_favorite("A:14");
        s.audio_buffer_frames = Some(512);
        s.save_name = "Studio Grand".into();
        s.save_new_user_preset([8, 8, 8, 0, 0, 0, 0, 0, 0], 0.55, 0.3);

        let path = std::env::temp_dir()
            .join(format!("ndm1-persist-test-{}", std::process::id()))
            .join("modern_ui.json");
        let prefs = snapshot(&s, Some("BlackHole 2ch".into()));
        save_to(&path, &prefs).expect("save prefs");
        let loaded = load_from(&path).expect("load prefs");
        assert_eq!(loaded, prefs);

        let mut restored = ModernUiState::new(true);
        let choice = apply(&loaded, &mut restored);
        assert_eq!(restored.layout, LayoutMode::Stacked);
        assert_eq!(restored.theme_choice(), Some(false));
        assert!(restored.keybed_collapsed);
        assert_eq!(restored.audio_buffer_frames, Some(512));
        assert_eq!(restored.window_size, Some([1440.0, 920.0]));
        assert_eq!(restored.window_pos, Some([120.0, 80.0]));
        assert_eq!(restored.firmware_path_input, "/tmp/NordOS.exe");
        assert_eq!(restored.bank_path_input, "/tmp/Factory.ns4b");
        assert_eq!(
            restored.extra_bank_paths,
            vec!["/tmp/WorshipPack.ns4b", "/tmp/Synths.ns4b"]
        );
        assert!(restored.is_favorite("A:14"));
        assert_eq!(restored.user_presets.len(), 1);
        assert_eq!(restored.user_presets[0].name, "Studio Grand");
        assert_eq!(choice, AudioDeviceChoice::Named("BlackHole 2ch".into()));
        assert_eq!(sanitize_window_pos(Some([-32000.0, -32000.0])), None);
        assert_eq!(sanitize_window_size(Some([100.0, 100.0])), None);

        let _ = std::fs::remove_file(&path);
    }
}
