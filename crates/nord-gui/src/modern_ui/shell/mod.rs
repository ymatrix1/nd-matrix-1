//! The window shell around the bays: top bar, setup banner and ribbon.

mod banner;
mod morph_clipboard;
mod program;
mod ribbon;
mod top_bar;

pub(super) use banner::render_setup_banner;
pub(super) use ribbon::render_morph_ribbon;
pub(super) use top_bar::render_top_bar;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_draws_its_three_strips() {
        let ctx = egui::Context::default();
        let mut modern = crate::modern_ui::ModernUiState::new(true);
        modern.setup_wizard_open = false;
        let out = ctx.run(Default::default(), |ctx| {
            render_setup_banner(ctx, &mut modern, false, false);
        });
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "Setup Needed")
        ));
    }
}
