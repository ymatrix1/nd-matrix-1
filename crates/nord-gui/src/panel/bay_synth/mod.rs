//! Synth display of the classic panel (`baked_view.rs`).
//!
//! `oled` paints the glass, `oled_view` turns the panel state into what it shows, `oled_fw` lays
//! it out with the firmware fonts when they are loaded.

mod graphics;
pub(crate) mod oled;
mod oled_arp;
mod oled_fw;
mod oled_types;
mod oled_view;
