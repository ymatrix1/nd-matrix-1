//! What the user sees: the corner notice and the Settings section.

use super::{release, Curl, Install, State, Updater};
use std::time::Instant;

/// Gap between the update buttons, in points. The settings drawer sets the item spacing to zero.
const BUTTON_GAP: f32 = 8.0;

impl Updater {
    fn status_line(&self) -> String {
        match &self.state {
            State::Idle => format!("Version {}", self.current),
            State::Checking => "Checking for updates…".into(),
            State::UpToDate => format!("Version {} is the newest.", self.current),
            State::NotReady => {
                format!(
                    "No new version is available yet (you have {}).",
                    self.current
                )
            }
            State::Available(v) => format!("Version {v} is available (you have {}).", self.current),
            State::Downloading(v) => format!("Downloading version {v}…"),
            State::Applied { quit: true } => "Starting the installer…".into(),
            State::Applied { quit: false } => {
                "Updated. Restart the app to use the new version.".into()
            }
            State::InstallFailed(v, e) => format!("Version {v} was not installed: {e}"),
            State::Failed(e) => format!("Update problem: {e}"),
        }
    }

    /// The button that fits an available version.
    fn action(&mut self, ui: &mut egui::Ui) {
        let label = match self.state {
            State::Available(_) => "Download and install",
            State::InstallFailed(..) => "Try again",
            _ => return,
        };
        if self.install == Install::Manual {
            ui.hyperlink_to("Open the download page", release::releases_page());
        } else if ui.button(label).clicked() {
            self.update(Curl);
        }
    }

    fn wants_notice(&self) -> bool {
        match &self.state {
            State::Available(v) => self.settings.dismissed != Some(v.to_string()),
            State::Downloading(_) | State::Applied { .. } | State::InstallFailed(..) => true,
            _ => false,
        }
    }

    /// Polls the worker, draws the notice and closes the app once an installer has started.
    pub fn show_notice(&mut self, ctx: &egui::Context) {
        self.poll();
        self.check_again_if_due(Instant::now(), Curl);
        if self.state == (State::Applied { quit: true }) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !self.wants_notice() {
            return;
        }
        egui::Window::new("Update")
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(self.status_line());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = BUTTON_GAP;
                    self.action(ui);
                    if matches!(
                        self.state,
                        State::Available(_)
                            | State::InstallFailed(..)
                            | State::Applied { quit: false }
                    ) && ui.button("Later").clicked()
                    {
                        self.dismiss();
                    }
                });
            });
    }

    /// The body of the Settings section.
    pub fn show_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(self.status_line());
        if let Some(e) = &self.check_error {
            ui.label(format!("The last check failed: {e}"));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BUTTON_GAP;
            let busy = self.is_busy();
            if ui
                .add_enabled(!busy, egui::Button::new("Check now"))
                .clicked()
            {
                self.check(Curl);
            }
            self.action(ui);
        });
        let mut auto = self.settings.auto_check;
        if ui
            .checkbox(&mut auto, "Check once a day at startup")
            .on_hover_text("Asks GitHub for the newest release. Nothing about you is sent.")
            .changed()
        {
            self.set_auto_check(auto);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Version;
    use super::*;

    #[test]
    fn the_notice_shows_an_update_until_dismissed() {
        let ctx = egui::Context::default();
        let mut u = Updater::new("0.1.0", Install::Manual, None, ctx.clone());
        assert!(!u.wants_notice());
        u.state = State::Available(Version::parse("0.2.0").expect("version"));
        assert!(u.wants_notice());
        assert!(u.status_line().contains("0.2.0"));
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            u.show_notice(ctx);
            egui::CentralPanel::default().show(ctx, |ui| u.show_settings(ui));
        });
        u.dismiss();
        assert!(!u.wants_notice());
    }

    #[test]
    fn a_failed_install_keeps_the_notice_open() {
        let ctx = egui::Context::default();
        let mut u = Updater::new("0.1.0", Install::WindowsSetup, None, ctx);
        u.state = State::InstallFailed(Version::parse("0.2.0").expect("version"), "disk".into());
        assert!(u.wants_notice());
        assert!(u.status_line().contains("disk"));
        u.dismiss();
        assert!(!u.wants_notice());
    }

    /// The frame of the button labelled `text`.
    fn button(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Rect {
        let label = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == text => {
                    Some(s.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{text} is not drawn"));
        shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect.contains_rect(label) => Some(r.rect),
                _ => None,
            })
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("a button frame")
    }

    #[test]
    fn the_buttons_keep_a_gap_where_the_drawer_has_no_item_spacing() {
        let version = Version::parse("0.2.0").expect("version");
        let failed = State::InstallFailed(version, "disk".into());
        for (state, label) in [
            (State::Available(version), "Download and install"),
            (failed, "Try again"),
        ] {
            let ctx = egui::Context::default();
            let mut u = Updater::new("0.1.0", Install::WindowsSetup, None, ctx.clone());
            u.state = state;
            let draw = |u: &mut Updater| {
                ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        u.show_settings(ui);
                    });
                    u.show_notice(ctx);
                })
            };
            draw(&mut u);
            let shapes = draw(&mut u).shapes;
            let gap = button(&shapes, label).left() - button(&shapes, "Check now").right();
            assert!(gap >= BUTTON_GAP - 0.5, "{label}: {gap}");
        }
    }

    #[test]
    fn a_started_installer_closes_the_app() {
        let ctx = egui::Context::default();
        let mut u = Updater::new("0.1.0", Install::WindowsSetup, None, ctx.clone());
        u.state = State::Applied { quit: true };
        let out = ctx.run(egui::RawInput::default(), |ctx| u.show_notice(ctx));
        let commands = &out.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::Close));
    }
}
