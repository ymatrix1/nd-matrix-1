//! Engine fields that both a host parameter and a player move: the Layer Scene and the rotor speed
//! (pedals, CC8, CC108) and the three Morph sources (CC1, CC11, channel pressure).
//!
//! The block sync used to write the parameter every block, which undid the pedal or CC at the next
//! `process()`. [`Shared::takes`] lets the parameter write when it moved, or while the engine still
//! holds what the parameter wrote last. Real-time safe: relaxed atomics only.

use std::sync::atomic::{AtomicU64, Ordering};

/// Marks "nothing written yet"; no `u32` value collides with it.
const EMPTY: u64 = u64::MAX;

/// Memory of one shared field.
pub(crate) struct Shared(AtomicU64);

impl Default for Shared {
    fn default() -> Self {
        Self(AtomicU64::new(EMPTY))
    }
}

impl Shared {
    /// `true` when the host value `host` must be written over the engine value `engine`; records it.
    pub(crate) fn takes(&self, host: u32, engine: u32) -> bool {
        let last = self.0.load(Ordering::Relaxed);
        let write = last != u64::from(host) || u64::from(engine) == last;
        if write {
            self.0.store(u64::from(host), Ordering::Relaxed);
        }
        write
    }

    /// Writes the float `host` into `field` under the same rule.
    pub(crate) fn write_f32(&self, host: f32, field: &mut f32) {
        if self.takes(host.to_bits(), field.to_bits()) {
            *field = host;
        }
    }

    fn forget(&self) {
        self.0.store(EMPTY, Ordering::Relaxed);
    }
}

/// One [`Shared`] per field the plugin writes and a player also moves.
#[derive(Default)]
pub(crate) struct SharedControls {
    pub scene: Shared,
    /// Organ A and B.
    pub rotary: [Shared; 2],
    pub mod_wheel: Shared,
    pub control_pedal: Shared,
    pub aftertouch: Shared,
}

impl SharedControls {
    /// The engine was rebuilt or a sound replaced it: every parameter writes again.
    pub(crate) fn forget(&self) {
        let [a, b] = &self.rotary;
        for shared in [
            &self.scene,
            a,
            b,
            &self.mod_wheel,
            &self.control_pedal,
            &self.aftertouch,
        ] {
            shared.forget();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_move_holds_until_the_host_value_moves() {
        let shared = Shared::default();
        assert!(shared.takes(0, 0), "first write");
        assert!(shared.takes(0, 0), "engine still holds it");
        assert!(!shared.takes(0, 1), "a pedal moved the engine");
        assert!(shared.takes(1, 1), "the host moved");
        assert!(shared.takes(0, 1), "and moved back");
    }

    #[test]
    fn forget_writes_again() {
        let all = SharedControls::default();
        let mut wheel = 0.0;
        all.mod_wheel.write_f32(0.0, &mut wheel);
        wheel = 0.5;
        all.mod_wheel.write_f32(0.0, &mut wheel);
        assert_eq!(wheel, 0.5);
        all.forget();
        all.mod_wheel.write_f32(0.0, &mut wheel);
        assert_eq!(wheel, 0.0);
    }
}
