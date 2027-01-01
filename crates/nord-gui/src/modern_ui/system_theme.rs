//! Light or dark: the user's choice, else the system's preference, else light.
//!
//! The windowing layer reports the preference on Windows and macOS only for the standalone app
//! (`winit`), and not at all on X11 or in a plugin window, so [`detect`] also asks the system.

use super::state::ModernUiState;
use super::theme::skin::Skin;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// ASSUMED: long enough for a settings query on a loaded machine, short enough not to be felt at
/// start-up; a query that takes longer is stopped and counts as "no preference".
const QUERY_TIMEOUT: Duration = Duration::from_millis(500);

/// The programs that print the preference of `os`, tried in order.
fn queries(os: &str) -> &'static [(&'static str, &'static [&'static str])] {
    match os {
        // The XDG desktop portal, which GNOME, KDE and others implement.
        "linux" => &[
            (
                "dbus-send",
                &[
                    "--session",
                    "--print-reply=literal",
                    "--reply-timeout=500",
                    "--dest=org.freedesktop.portal.Desktop",
                    "/org/freedesktop/portal/desktop",
                    "org.freedesktop.portal.Settings.Read",
                    "string:org.freedesktop.appearance",
                    "string:color-scheme",
                ],
            ),
            (
                "gdbus",
                &[
                    "call",
                    "--session",
                    "--timeout=1",
                    "--dest=org.freedesktop.portal.Desktop",
                    "--object-path=/org/freedesktop/portal/desktop",
                    "--method=org.freedesktop.portal.Settings.Read",
                    "org.freedesktop.appearance",
                    "color-scheme",
                ],
            ),
        ],
        "windows" => &[(
            "reg",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ],
        )],
        "macos" => &[("defaults", &["read", "-g", "AppleInterfaceStyle"])],
        _ => &[],
    }
}

/// Whether what a query of `os` printed asks for dark; `None` states no preference.
fn prefers_dark(os: &str, printed: &str) -> Option<bool> {
    let mut words = printed.split(|c: char| !c.is_ascii_alphanumeric());
    match os {
        // `color-scheme`: 0 no preference, 1 dark, 2 light.
        "linux" => {
            words.find(|w| *w == "uint32")?;
            match words.find(|w| !w.is_empty())? {
                "1" => Some(true),
                "2" => Some(false),
                _ => None,
            }
        }
        "windows" => {
            words.find(|w| *w == "AppsUseLightTheme")?;
            match printed.split_whitespace().last()? {
                "0x0" => Some(true),
                "0x1" => Some(false),
                _ => None,
            }
        }
        // The key exists only in the dark appearance.
        "macos" => (printed.trim() == "Dark").then_some(true),
        _ => None,
    }
}

/// What `program` prints, if it succeeds within [`QUERY_TIMEOUT`].
fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: no console flashes up over the app or the DAW.
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    }
    let mut child = command.spawn().ok()?;
    let deadline = Instant::now() + QUERY_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    // The answer is a few bytes, so it fits the pipe and reading after the exit is safe.
    std::io::read_to_string(child.stdout.take()?).ok()
}

/// Asks the system once, on the calling thread; `None` if it states no preference. Call it from
/// the UI thread at start-up, never from the audio thread.
pub fn detect() -> Option<bool> {
    let os = std::env::consts::OS;
    queries(os)
        .iter()
        .find_map(|(program, args)| prefers_dark(os, &output_of(program, args)?))
}

impl ModernUiState {
    /// The user's stored choice: `Some(true)` light, `Some(false)` dark, `None` the system's.
    pub fn theme_choice(&self) -> Option<bool> {
        (!self.follow_system_theme).then_some(self.light_mode)
    }

    /// Takes a choice as [`Self::theme_choice`] returns it. Following the system shows light
    /// until [`Self::resolve_theme`] has seen the preference.
    pub fn set_theme_choice(&mut self, choice: Option<bool>) {
        self.follow_system_theme = choice.is_none();
        self.light_mode = choice.unwrap_or(true);
    }

    /// Sets `light_mode` for this frame while following the system. `reported` is what the window
    /// says, which wins over the start-up query. A dark style other than the default one is
    /// itself a choice of dark.
    pub(crate) fn resolve_theme(&mut self, reported: Option<egui::Theme>, style: Skin) {
        if !self.follow_system_theme {
            return;
        }
        let dark = reported
            .map(|t| t == egui::Theme::Dark)
            .or(self.system_dark);
        let dark_style = !style.light && style != Skin::CURRENT;
        self.light_mode = !(dark_style || dark == Some(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_system_prints_is_read() {
        let portal = |n| format!("   variant       variant          uint32 {n}\n");
        assert_eq!(prefers_dark("linux", &portal(1)), Some(true));
        assert_eq!(prefers_dark("linux", &portal(2)), Some(false));
        assert_eq!(prefers_dark("linux", &portal(0)), None);
        assert_eq!(prefers_dark("linux", "(<<uint32 1>>,)\n"), Some(true));
        assert_eq!(prefers_dark("linux", "Error: no portal"), None);
        let reg = |v| format!("\r\nHKEY...\r\n    AppsUseLightTheme    REG_DWORD    {v}\r\n\r\n");
        assert_eq!(prefers_dark("windows", &reg("0x0")), Some(true));
        assert_eq!(prefers_dark("windows", &reg("0x1")), Some(false));
        assert_eq!(prefers_dark("windows", ""), None);
        assert_eq!(prefers_dark("macos", "Dark\n"), Some(true));
        assert_eq!(prefers_dark("macos", ""), None);
        assert_eq!(prefers_dark("freebsd", "Dark"), None);
    }

    #[test]
    fn each_desktop_system_has_a_query_and_others_none() {
        for os in ["linux", "windows", "macos"] {
            assert!(!queries(os).is_empty(), "{os}");
        }
        assert!(queries("freebsd").is_empty());
    }

    #[test]
    fn a_missing_or_failing_program_states_no_preference() {
        assert_eq!(output_of("ndm1-no-such-program", &[]), None);
        #[cfg(unix)]
        {
            assert_eq!(output_of("false", &[]), None);
            assert_eq!(output_of("sleep", &["5"]), None);
            assert_eq!(output_of("echo", &["Dark"]).as_deref(), Some("Dark\n"));
        }
    }

    #[test]
    fn light_unless_the_system_asks_for_dark() {
        let mut modern = ModernUiState::new(true);
        assert_eq!(modern.theme_choice(), None);
        assert!(modern.light_mode, "no preference known yet");
        for (reported, asked, light) in [
            (None, None, true),
            (None, Some(true), false),
            (None, Some(false), true),
            (Some(egui::Theme::Dark), None, false),
            (Some(egui::Theme::Light), Some(true), true),
        ] {
            modern.system_dark = asked;
            modern.resolve_theme(reported, Skin::CURRENT);
            assert_eq!(modern.light_mode, light, "{reported:?} {asked:?}");
        }
    }

    #[test]
    fn a_choice_wins_over_the_system_and_the_style() {
        let mut modern = ModernUiState::new(true);
        modern.set_theme_choice(Some(true));
        modern.system_dark = Some(true);
        let midnight = *Skin::by_id("midnight").unwrap();
        modern.resolve_theme(Some(egui::Theme::Dark), midnight);
        assert!(modern.light_mode);
        modern.set_theme_choice(Some(false));
        modern.resolve_theme(Some(egui::Theme::Light), Skin::CURRENT);
        assert!(!modern.light_mode);
    }

    #[test]
    fn choosing_a_dark_style_chooses_dark_while_following_the_system() {
        let mut modern = ModernUiState::new(true);
        modern.resolve_theme(None, *Skin::by_id("midnight").unwrap());
        assert!(!modern.light_mode);
        assert_eq!(modern.theme_choice(), None, "nothing is stored");
        modern.resolve_theme(None, Skin::CURRENT);
        assert!(modern.light_mode);
    }
}
