//! State machine of the menu screens (System, Sound, Organize, Aux KB, Output, Pedal, MIDI,
//! Extern; manual OS v1.6x p.57-64).
//!
//! `MenuUi` owns the current menu, page and focused item plus the value of every item of the
//! model (`nord_panel::menus`). It is toolkit-free and returns what changed; `ProgramUi`
//! (`bay_program/menu_actions.rs`) turns an edit of a `Bound` item into an audio command.
//! Unsupported items never change: they render dimmed with their bean id.

use nord_panel::menus::{
    all_items, stored_per_program, ItemKind, MenuItem, Value, ID_MEMORY_PROTECT,
};
use nord_panel::Binding;
use std::collections::{BTreeMap, BTreeSet};

/// Items the engine has one state for but the model lists on two pages.
const ALIASES: [(&str, &str); 1] = [("pedal.3.right", "pedal.4.right")];

/// The values of all menu items.
#[derive(Debug, Clone)]
pub struct MenuUi {
    values: BTreeMap<&'static str, Value>,
    /// Items the user set or reset, a default value included (`values` starts full).
    chosen: BTreeSet<&'static str>,
}

impl Default for MenuUi {
    fn default() -> Self {
        Self {
            values: all_items()
                .into_iter()
                .map(|(_, i)| (i.id, i.default))
                .collect(),
            chosen: BTreeSet::new(),
        }
    }
}

impl MenuUi {
    /// Value of `item` (its default until edited).
    pub fn value(&self, item: &MenuItem) -> Value {
        self.values.get(item.id).copied().unwrap_or(item.default)
    }

    /// Stores `value` for `id` (and for the item it shares its engine state with).
    pub fn set(&mut self, id: &'static str, value: Value) {
        self.values.insert(id, value);
        self.chosen.insert(id);
        for (a, b) in ALIASES {
            if id == a {
                self.values.insert(b, value);
            } else if id == b {
                self.values.insert(a, value);
            }
        }
    }

    /// Shows the value a loaded program stores for `id`. The engine already has it, so the item
    /// does not count as set by the user.
    pub fn show(&mut self, id: &'static str, value: Value) {
        self.values.insert(id, value);
    }

    /// Whether `id` was set or reset since start-up. A menu default can differ from the
    /// engine's (sustain pedal type), so a chosen default is not the same as an untouched item.
    pub fn chosen(&self, id: &str) -> bool {
        self.chosen.contains(id)
    }

    /// Memory Protect (System page 1): `true` blocks STORE to a bank location (manual p.57).
    pub fn memory_protect(&self) -> bool {
        matches!(self.values.get(ID_MEMORY_PROTECT), Some(Value::Bool(true)))
    }

    /// Switches Memory Protect (System page 1) on or off without going through the dial.
    pub fn set_memory_protect(&mut self, on: bool) {
        self.set(ID_MEMORY_PROTECT, Value::Bool(on));
    }

    /// Resets every global item to its default; the per-program ones keep their value (manual
    /// p.57). Returns the `Bound` items so the caller can send them.
    /// Memory Protect is kept: a reset must not unlock the memory (manual p.57 lists the reset
    /// separately from the protect switch; ASSUMED).
    pub fn reset_all(&mut self) -> Vec<(MenuItem, Value)> {
        let protect = self.memory_protect();
        let mut out = Vec::new();
        for (_, item) in all_items() {
            if item.kind == ItemKind::Action || stored_per_program(item.id) {
                continue;
            }
            self.values.insert(item.id, item.default);
            if matches!(item.binding, Binding::Bound(_)) {
                self.chosen.insert(item.id);
                out.push((item, item.default));
            }
        }
        self.values.insert(ID_MEMORY_PROTECT, Value::Bool(protect));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliased_items_change_together_and_reset_keeps_memory_protect() {
        let mut m = MenuUi::default();
        m.set("pedal.3.right", Value::Index(1));
        assert!(m.chosen("pedal.3.right"));
        assert_eq!(m.values.get("pedal.4.right"), Some(&Value::Index(1)));
        m.set_memory_protect(false);
        assert!(!m.reset_all().is_empty());
        assert!(!m.memory_protect());
    }

    #[test]
    fn reset_all_leaves_the_per_program_settings() {
        let mut m = MenuUi::default();
        let kept = [
            ("aux_kb.1.enable", Value::Bool(true)),
            ("output.4.piano_a_bus", Value::Index(2)),
            ("extern.6.cc1_b", Value::Int(74)),
            ("sound.1.program_levels", Value::Float(-4.0)),
        ];
        for (id, value) in kept {
            m.set(id, value);
        }
        m.set("output.2.bus_sub1", Value::Index(6));
        let sent: Vec<&str> = m.reset_all().iter().map(|(i, _)| i.id).collect();
        for (id, value) in kept {
            assert_eq!(m.values.get(id), Some(&value), "{id}");
            assert!(!sent.contains(&id), "{id} is not sent");
        }
        assert!(
            sent.contains(&"output.2.bus_sub1"),
            "bus channels are global"
        );
        assert_eq!(m.values.get("output.2.bus_sub1"), Some(&Value::Index(1)));
    }
}
