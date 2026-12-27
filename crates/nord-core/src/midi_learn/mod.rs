//! MIDI learn: user bindings from a physical controller to any control.
//!
//! Spec: `docs/specs/midi-and-control.md` section 6.
//!
//! - [`MidiMap`] is the editable, saved list (standalone settings and plugin state).
//! - [`MidiMap::compile`] turns it into a [`BindingTable`], a fixed-size `Copy` value the audio
//!   thread reads without allocating or locking.
//! - [`capture`] picks the source for a binding from the next message of the controller.
//!
//! A control is named by an opaque string id (the host parameter id), so this module knows
//! nothing about the UI or the plugin. A message that matches a binding belongs to the user: the
//! host must not pass it on to the engine, so the binding overrides the firmware CC map. Every
//! other message keeps the firmware meaning.

mod learn;
mod source;
mod table;

pub use learn::capture;
pub use source::Source;
pub use table::BindingTable;

use serde::{Deserialize, Serialize};

/// Most bindings one map holds.
///
/// `ASSUMED`: well above the number of physical controls of a large generic controller, and small
/// enough to scan per message. A user running out would show it is too low.
pub const MAX_BINDINGS: usize = 128;

fn full_range() -> f32 {
    1.0
}

/// One controller source driving one control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub source: Source,
    /// Id of the control.
    pub target: String,
    /// Normalized control value at the low end of the source.
    #[serde(default)]
    pub min: f32,
    /// Normalized control value at the high end of the source.
    #[serde(default = "full_range")]
    pub max: f32,
    /// Reverses the source, so its high end gives `min`.
    #[serde(default)]
    pub invert: bool,
}

impl Binding {
    /// Full range, not inverted.
    pub fn new(source: Source, target: impl Into<String>) -> Self {
        Self {
            source,
            target: target.into(),
            min: 0.0,
            max: 1.0,
            invert: false,
        }
    }
}

/// [`MidiMap::bind`] found no free entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapFull;

/// The editable list of bindings. A control has at most one binding; one source may drive
/// several controls.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MidiMap {
    #[serde(default)]
    bindings: Vec<Binding>,
}

impl MidiMap {
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The binding of `target`.
    pub fn get(&self, target: &str) -> Option<&Binding> {
        self.bindings.iter().find(|b| b.target == target)
    }

    /// Adds `binding`, replacing the one of the same control in place.
    pub fn bind(&mut self, binding: Binding) -> Result<(), MapFull> {
        if let Some(old) = self
            .bindings
            .iter_mut()
            .find(|b| b.target == binding.target)
        {
            *old = binding;
        } else if self.bindings.len() < MAX_BINDINGS {
            self.bindings.push(binding);
        } else {
            return Err(MapFull);
        }
        Ok(())
    }

    /// Removes the binding of `target`; `false` when it had none.
    pub fn unbind(&mut self, target: &str) -> bool {
        let before = self.bindings.len();
        self.bindings.retain(|b| b.target != target);
        self.bindings.len() != before
    }

    pub fn clear(&mut self) {
        self.bindings.clear();
    }

    /// The audio thread's form. `resolve` gives the host's number for a control id; bindings of
    /// ids it does not know, and bindings a hand-edited file made invalid, are left out (the
    /// message keeps its firmware meaning) but stay in the map.
    pub fn compile(&self, resolve: impl FnMut(&str) -> Option<u16>) -> BindingTable {
        BindingTable::new(&self.bindings, resolve)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(controller: u8) -> Source {
        Source::Cc {
            channel: Some(0),
            controller,
        }
    }

    #[test]
    fn bind_replaces_the_binding_of_a_control_and_unbind_and_clear_remove() {
        let mut map = MidiMap::default();
        map.bind(Binding::new(cc(20), "a")).unwrap();
        map.bind(Binding::new(cc(20), "b")).unwrap();
        map.bind(Binding::new(cc(21), "a")).unwrap();
        assert_eq!(map.bindings().len(), 2);
        assert_eq!(map.get("a").map(|b| b.source), Some(cc(21)));
        assert!(map.unbind("a"));
        assert!(!map.unbind("a"));
        map.clear();
        assert!(map.bindings().is_empty());
    }

    #[test]
    fn a_full_map_refuses_new_controls_but_still_edits_old_ones() {
        let mut map = MidiMap::default();
        for i in 0..MAX_BINDINGS {
            map.bind(Binding::new(cc(20), format!("c{i}"))).unwrap();
        }
        assert_eq!(map.bind(Binding::new(cc(20), "extra")), Err(MapFull));
        assert_eq!(map.bind(Binding::new(cc(21), "c0")), Ok(()));
    }

    #[test]
    fn saved_form_round_trips_and_defaults_the_range() {
        let mut map = MidiMap::default();
        let mut binding = Binding::new(Source::PitchBend { channel: None }, "a");
        (binding.min, binding.max, binding.invert) = (0.25, 0.75, true);
        map.bind(binding).unwrap();
        let json = serde_json::to_string(&map).unwrap();
        assert_eq!(serde_json::from_str::<MidiMap>(&json).unwrap(), map);

        let short = r#"{"bindings":[{"source":{"type":"cc","controller":7},"target":"v"}]}"#;
        let loaded: MidiMap = serde_json::from_str(short).unwrap();
        let source = Source::Cc {
            channel: None,
            controller: 7,
        };
        assert_eq!(loaded.get("v"), Some(&Binding::new(source, "v")));
        assert_eq!(
            serde_json::from_str::<MidiMap>("{}").unwrap(),
            MidiMap::default()
        );
    }
}
