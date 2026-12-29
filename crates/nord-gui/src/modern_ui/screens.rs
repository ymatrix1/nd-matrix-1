//! Every screen, settings tab and overlay of the Modern UI, in one list.
//!
//! The geometry rules (`tests/ux_consistency.rs`) and the walkthrough (`tests/ux_walkthrough.rs`)
//! run over [`Screen::all`]. A new enum variant is picked up from the `ALL` lists; a new window,
//! panel or floating area fails `every_surface_of_the_ui_is_on_a_screen` until it is in
//! [`SURFACES`] and on a screen.

use super::state::{
    BrowserScope, LayoutMode, ModernUiState, SectionTab, SettingsTab, SynthSubTab, UserPresetEntry,
};
use super::theme::skin::{user::UserStyle, Skin};

/// `egui` ids of the panels, windows and floating areas, each with a screen that shows it. The
/// id of a window is the one given to `.id(..)`.
pub const SURFACES: &[(&str, &str)] = &[
    ("ndm1_top_bar", "main"),
    ("ndm1_morph_ribbon", "main"),
    ("ndm1_perf_footer", "main"),
    ("ndm1_setup_banner", "banner"),
    ("ndm1_toast", "toast"),
    ("ndm1_drop_overlay", "drop"),
    ("modern_preset_browser", "browser"),
    ("modern_save_modal", "save"),
    ("modern_settings_drawer", "settings Library"),
    ("modern_setup_wizard", "setup"),
    ("modern_memory_protect_dialog", "memory protect"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    Banner,
    /// The Tabs layout on one section.
    Section(SectionTab),
    Synth(SynthSubTab),
    Inline,
    Toast,
    /// The hint painted while a file is dragged over the window.
    Drop,
    Setup,
    /// The preset browser with one user preset selected, so its inspector shows.
    Browser(BrowserScope),
    Save,
    /// The dialog a blocked save or delete opens; [`Screen::request`] raises it.
    MemoryProtect,
    Settings(SettingsTab),
    /// Settings > Appearance with a saved style open in the editor.
    StyleEditor,
}

impl Screen {
    pub fn all() -> Vec<Screen> {
        let mut all = vec![Screen::Main, Screen::Banner, Screen::Inline];
        all.extend(SectionTab::ALL.map(Screen::Section));
        all.extend(SynthSubTab::ALL.map(Screen::Synth));
        all.extend([Screen::Toast, Screen::Drop, Screen::Setup]);
        all.extend(BrowserScope::ALL.map(Screen::Browser));
        all.extend([Screen::Save, Screen::MemoryProtect]);
        all.extend(SettingsTab::ALL.map(Screen::Settings));
        all.push(Screen::StyleEditor);
        all
    }

    /// A short unique name, used by the test reports and their exception lists.
    pub fn name(self) -> String {
        match self {
            Screen::Main => "main".into(),
            Screen::Banner => "banner".into(),
            Screen::Section(t) => format!("tabs {t:?}"),
            Screen::Synth(SynthSubTab::OscFilter) => "synth osc".into(),
            Screen::Synth(SynthSubTab::EnvLfo) => "synth env".into(),
            Screen::Synth(SynthSubTab::ArpGate) => "synth arp".into(),
            Screen::Inline => "inline".into(),
            Screen::Toast => "toast".into(),
            Screen::Drop => "drop".into(),
            Screen::Setup => "setup".into(),
            Screen::Browser(BrowserScope::All) => "browser".into(),
            Screen::Browser(s) => format!("browser {s:?}"),
            Screen::Save => "save".into(),
            Screen::MemoryProtect => "memory protect".into(),
            Screen::Settings(t) => format!("settings {t:?}"),
            Screen::StyleEditor => "style editor".into(),
        }
    }

    /// Whether the screen is a dialog over a dimmed main screen.
    pub fn is_dialog(self) -> bool {
        matches!(
            self,
            Screen::Setup
                | Screen::Browser(_)
                | Screen::Save
                | Screen::MemoryProtect
                | Screen::Settings(_)
                | Screen::StyleEditor
        )
    }

    /// What a screen needs besides the state: a dialog that `egui` memory holds open.
    pub fn request(self, ctx: &egui::Context) {
        if self == Screen::MemoryProtect {
            super::overlays::memory_protect::request(ctx);
        }
    }

    /// Puts `modern` on this screen. The setup banner and wizard are closed unless the screen
    /// is one of them. [`Screen::Drop`] also needs a hovered file in the input.
    pub fn apply(self, modern: &mut ModernUiState) {
        modern.setup_wizard_open = false;
        modern.setup_banner_dismissed = self != Screen::Banner;
        match self {
            Screen::Main | Screen::Banner | Screen::Drop | Screen::MemoryProtect => {}
            Screen::Section(tab) => {
                modern.layout = LayoutMode::Compact;
                modern.active_section_tab = tab;
            }
            Screen::Synth(tab) => modern.synth_sub_tab = tab,
            Screen::Inline => modern.layout = LayoutMode::Inline,
            Screen::Toast => modern.toast = Some(("All Notes Off (Panic)".into(), 1.0e9)),
            Screen::Setup => modern.setup_wizard_open = true,
            Screen::Browser(scope) => {
                modern.user_presets = vec![UserPresetEntry {
                    id: "user:1".into(),
                    name: "My Preset".into(),
                    bank: "User".into(),
                    category: "Keys".into(),
                    notes: "Notes".into(),
                    drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
                    synth_cutoff: 0.5,
                    synth_res: 0.2,
                    file: None,
                }];
                modern.browser_selected = Some("user:1".into());
                modern.browser_scope = scope;
                modern.browser_open = true;
            }
            Screen::Save => modern.save_modal_open = true,
            Screen::Settings(tab) => {
                modern.settings_tab = tab;
                modern.settings_open = true;
            }
            Screen::StyleEditor => {
                let mut style = UserStyle::from_base(&Skin::CURRENT);
                style.name = "My style".into();
                modern.ui_style.clone_from(&style.name);
                modern.styles.name_input.clone_from(&style.name);
                modern.styles.list = vec![style.clone()];
                modern.styles.draft = Some(style);
                modern.settings_tab = SettingsTab::Appearance;
                modern.settings_open = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn sources(dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            // test modules in their own files draw panels of their own
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.ends_with("_tests") || name.ends_with("_tests.rs") {
                continue;
            }
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                // the code of the app, not of its tests
                let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
                out.push(code.replace("\r\n", "\n"));
            }
        }
    }

    fn ui_sources() -> Vec<String> {
        let mut out = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modern_ui"),
            &mut out,
        );
        out.retain(|s| !s.starts_with("//! Every screen, settings tab"));
        out
    }

    #[test]
    fn every_surface_of_the_ui_is_on_a_screen() {
        let mut found = 0;
        for code in ui_sources() {
            for (at, _) in code.match_indices("egui::Window::new(") {
                let rest = &code[at..];
                let id = rest.split(".id(egui::Id::new(\"").nth(1);
                let id = id.and_then(|r| r.split('"').next());
                let listed = id.is_some_and(|id| SURFACES.iter().any(|s| s.0 == id));
                assert!(listed, "window not on a screen: {:.80}", rest);
                found += 1;
            }
            for kind in [
                "egui::Area::new(",
                "TopBottomPanel::top(",
                "TopBottomPanel::bottom(",
                "SidePanel::left(",
                "SidePanel::right(",
                "Modal::new(",
            ] {
                for (at, _) in code.match_indices(kind) {
                    let arg = code[at + kind.len()..].split(')').next().unwrap();
                    // `paint_backdrop` passes the id of each dialog's dimmed layer
                    if arg.trim() == "egui::Id::new(id" {
                        continue;
                    }
                    // an id kept in a `const ID` of the same file
                    let id = match arg.trim() {
                        "egui::Id::new(ID" => code.split("const ID: &str = ").nth(1),
                        _ => Some(arg),
                    };
                    let id = id.and_then(|a| a.split('"').nth(1)).unwrap_or_default();
                    assert!(
                        SURFACES.iter().any(|s| s.0 == id),
                        "{kind} surface not on a screen: {arg}"
                    );
                    found += 1;
                }
            }
        }
        assert!(found >= SURFACES.len(), "the scan lost surfaces: {found}");
        let names: Vec<String> = Screen::all().into_iter().map(Screen::name).collect();
        for (id, screen) in SURFACES {
            assert!(
                names.iter().any(|n| n == screen),
                "{id}: no screen {screen}"
            );
        }
        for (i, name) in names.iter().enumerate() {
            assert!(!names[..i].contains(name), "two screens named {name}");
        }
    }

    /// Variants of `pub enum {name}` in `state.rs`.
    fn variants(state: &str, name: &str) -> usize {
        let body = state
            .split(&format!("pub enum {name} {{\n"))
            .nth(1)
            .and_then(|r| r.split("\n}").next())
            .unwrap_or_else(|| panic!("no enum {name}"));
        body.lines()
            .map(str::trim)
            .filter(|l| l.starts_with(char::is_uppercase))
            .count()
    }

    #[test]
    fn every_tab_and_dialog_of_the_state_has_a_screen() {
        let state = include_str!("state.rs").replace("\r\n", "\n");
        assert_eq!(variants(&state, "SettingsTab"), SettingsTab::ALL.len());
        assert_eq!(variants(&state, "SectionTab"), SectionTab::ALL.len());
        assert_eq!(variants(&state, "SynthSubTab"), SynthSubTab::ALL.len());
        assert_eq!(variants(&state, "BrowserScope"), BrowserScope::ALL.len());
        let mut all = ModernUiState::new(true);
        // every `*_open` flag of the state is set by some screen
        let mut flags = String::new();
        for screen in Screen::all() {
            screen.apply(&mut all);
            for (flag, on) in [
                ("browser_open", all.browser_open),
                ("save_modal_open", all.save_modal_open),
                ("settings_open", all.settings_open),
                ("setup_wizard_open", all.setup_wizard_open),
            ] {
                if on && !flags.contains(flag) {
                    flags.push_str(flag);
                    flags.push(' ');
                }
            }
        }
        for line in state.lines().map(str::trim) {
            if let Some(field) = line.strip_prefix("pub ") {
                if let Some(flag) = field.strip_suffix("_open: bool,") {
                    let flag = format!("{flag}_open");
                    // an option of the browser, not a surface
                    assert!(
                        flag == "browser_keep_open" || flags.contains(&flag),
                        "{flag} is on no screen"
                    );
                }
            }
        }
    }
}
