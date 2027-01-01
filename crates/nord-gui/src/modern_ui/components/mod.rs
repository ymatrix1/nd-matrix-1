//! The Modern UI components.
//!
//! One control or container per module. A component is a props struct with a `show` method: it
//! takes the current state by value and returns [`Shown`], the `Response` plus the event of this
//! frame. Components never write panel state and never talk to the engine; the bays do that with
//! the event. Sizes and colours come from [`super::theme`].

mod a11y;
mod badge;
mod caption;
mod chip;
mod containers;
mod drawbar;
mod fader;
mod icon_button;
mod knob;
mod layer_button;
mod led;
mod morph_pill;
mod power;
mod push_button;
mod scope;
mod select;
mod solid;
mod sound_field;
mod track_slider;
mod value_box;
mod zone_strip;

pub use a11y::{classes, classify, name_button, name_slider, tag, tag_of, Class};
pub use badge::{BrandBadge, NoteBadge, RoleTag};
pub use caption::Caption;
pub use chip::{segment, text_field, Chip, PrimaryButton};
pub use containers::{module_card_frame, take_tallest_card, Panel, SectionCard, SpacedRow};
pub use drawbar::Drawbar;
pub use fader::Fader;
pub use icon_button::{
    CloseButton, GearButton, RemoveButton, StarButton, StepButton, ThemeButton, UndoButton,
};
pub use knob::Knob;
pub use layer_button::LayerButton;
pub use led::LedDot;
pub use morph_pill::MorphPill;
pub use power::{LayerPower, PowerButton};
pub use push_button::PushButton;
pub use scope::Scope;
pub use select::Select;
pub use sound_field::SoundField;
pub(crate) use track_slider::TrackSlider;
pub(crate) use value_box::ValueBox;
pub use zone_strip::{OctaveStepper, PedalFlags, ZoneButtons};

#[cfg(test)]
mod gallery;
#[cfg(test)]
mod support;

/// What a component hands back: its widget and the event of this frame.
pub struct Shown<E> {
    pub response: egui::Response,
    pub event: Option<E>,
}

impl Shown<()> {
    /// The event of a plain button: clicked or not.
    pub(crate) fn clicked(response: egui::Response) -> Self {
        let event = response.clicked().then_some(());
        Self { response, event }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_button_reports_no_event() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(Shown::clicked(ui.button("a")).event.is_none());
            });
        });
    }
}
