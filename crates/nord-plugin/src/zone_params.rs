//! KB ZONE of the seven layers (Phase 6b B9, `ns4-h7he`, `ns4-4w9l`; manual p.39).
//!
//! IDs are additive: `zone_kb_1..7` in the order Organ A/B, Piano A/B, Synth A/B/C (like `ped_*`).
//! The value is the zone LED set (bit `u` = zone `u + 1`); the default 15 (all zones) is the
//! engine default. The group is the `Layers` hold group; the parameters are marked as added later
//! (`program_hold::added_later`), so a project saved before them cannot arm them.
//! Aux KB needs no parameter here: `auxkb_organ` / `auxkb_piano` / `auxkb_synth` hold it.

use crate::program_hold::Gate;
use nih_plug::prelude::*;
use nord_core::engine::Stage4Engine;
use nord_core::morph::LayerId;

/// Number of layers.
pub const ZONE_LAYERS: usize = 7;

/// All four zones.
pub const ALL_ZONES: i32 = 0b1111;

/// Parameters of one layer.
#[derive(Params)]
pub struct ZoneLayerParams {
    /// KB ZONE as the set of lit zone LEDs, 1..=15 (an empty set does not exist).
    #[id = "kb"]
    pub zones: IntParam,
}

impl Default for ZoneLayerParams {
    fn default() -> Self {
        Self {
            zones: IntParam::new(
                "KB Zone",
                ALL_ZONES,
                IntRange::Linear {
                    min: 1,
                    max: ALL_ZONES,
                },
            )
            .with_value_to_string(std::sync::Arc::new(zone_text))
            .with_string_to_value(std::sync::Arc::new(zone_set)),
        }
    }
}

/// The lit zone numbers, for example `1 2`.
fn zone_text(set: i32) -> String {
    let lit: Vec<String> = (0..4)
        .filter(|i| set & (1 << i) != 0)
        .map(|i| (i + 1).to_string())
        .collect();
    lit.join(" ")
}

/// Inverse of [`zone_text`]; `None` for anything but zone numbers 1..4.
fn zone_set(text: &str) -> Option<i32> {
    let set = text.split_whitespace().try_fold(0, |set, n| {
        let zone: u32 = n.parse().ok()?;
        (1..=4).contains(&zone).then(|| set | 1 << (zone - 1))
    })?;
    (set != 0).then_some(set)
}

/// All seven layers.
#[derive(Params)]
pub struct ZoneBank {
    #[nested(array, group = "KB Zone")]
    pub layers: [ZoneLayerParams; ZONE_LAYERS],
}

impl Default for ZoneBank {
    fn default() -> Self {
        Self {
            layers: std::array::from_fn(|_| ZoneLayerParams::default()),
        }
    }
}

impl ZoneBank {
    /// Writes what `g` lets the host drive (field writes only; audio-thread safe).
    pub(crate) fn sync_gated(&self, engine: &mut Stage4Engine, g: Gate) {
        for (p, layer) in self.layers.iter().zip(LayerId::ALL) {
            g.with(&p.zones, |v| engine.set_layer_zone_leds(layer, v as u8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_every_layer_on_all_zones() {
        let mut e = Stage4Engine::new(44_100.0);
        let codes = e.program_routing().kb_zone;
        ZoneBank::default().sync_gated(&mut e, Gate::OPEN);
        assert_eq!(e.program_routing().kb_zone, codes);
        for layer in LayerId::ALL {
            assert_eq!(e.layer_zone_leds(layer), 0b1111);
        }
    }

    #[test]
    fn each_parameter_drives_its_own_layer() {
        let mut bank = ZoneBank::default();
        bank.layers[3].zones = IntParam::new("z", 0b0011, IntRange::Linear { min: 1, max: 15 });
        let mut e = Stage4Engine::new(44_100.0);
        bank.sync_gated(&mut e, Gate::OPEN);
        for (i, layer) in LayerId::ALL.into_iter().enumerate() {
            let want = if i == 3 { 0b0011 } else { 0b1111 };
            assert_eq!(e.layer_zone_leds(layer), want);
        }
        for set in 1..=ALL_ZONES {
            assert_eq!(zone_set(&zone_text(set)), Some(set));
        }
        assert_eq!(zone_text(0b0101), "1 3");
        assert_eq!((zone_set(""), zone_set("5")), (None, None));
    }

    #[test]
    fn ids_follow_the_additive_scheme() {
        let ids: Vec<String> = ZoneBank::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(ids.len(), ZONE_LAYERS);
        assert!(ids.contains(&"kb_7".to_string()));
    }
}
