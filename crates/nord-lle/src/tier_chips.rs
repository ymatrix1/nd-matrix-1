//! Tier-capable chips: the nodes of `load::build_chips` wrapped as [`TierNode`]s, with the handles
//! the engine needs to switch tiers and read the timings. Booting (`load::boot_chips`) and the node
//! wiring (`wrap_parts`) are shared with `load`.

use crate::engine::ChipNode;
use crate::load::{boot_chips, Images};
use crate::node::{NodeHandle, TierNode};
use crate::tiers::SharcTier;
use nord_sharc::core::Core;
use nord_sharc::runner::audio_bus::BusNode;
use nord_sharc::runner::live_presets::Preset;
use nord_sharc::runner::lle_system::{wrap_parts, WrappedNode};
use nord_sharc::runner::pass_sched::Engine;

/// Chips in bus order and one handle per chip, same order.
pub struct TieredChips {
    pub chips: Vec<ChipNode>,
    pub handles: Vec<NodeHandle>,
}

/// The bus node of a booted `core` under `preset` (what `wrap_node` builds), as a [`TierNode`].
pub fn wrap_tiered(
    name: &str,
    core: Core,
    preset: &Preset,
    msgs: Vec<nord_sharc::runner::msg::Msg>,
) -> Result<(Box<dyn BusNode>, NodeHandle), String> {
    let (n, h) = match wrap_parts(name, core, preset, msgs, Engine::Interp)? {
        WrappedNode::Pass(node) => TierNode::pass(*node),
        WrappedNode::Other(node) => TierNode::other(node),
    };
    Ok((Box::new(n), h))
}

/// `load::build_chips` with tier-capable nodes, each asked for `tier` (SY and SMP stay on the
/// interpreter and say so in their report).
pub fn build_tiered_chips(images: &Images, tier: SharcTier) -> Result<TieredChips, String> {
    let mut chips = Vec::new();
    let mut handles = Vec::new();
    for b in boot_chips(images) {
        let b = b?;
        let (node, handle) = wrap_tiered(b.name, b.core, &b.preset, vec![])?;
        handle.request(tier);
        chips.push(ChipNode {
            comm: b.comm,
            core: b.core_no,
            name: b.name.into(),
            node,
        });
        handles.push(handle);
    }
    Ok(TieredChips { chips, handles })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_sharc::runner::live_presets::preset_named;
    use nord_sharc::runner::lle_system::{wrap_node, FX_EVERY, FX_FRAMES};

    #[test]
    fn a_mailbox_chip_keeps_the_shape_wrap_node_gives_it() {
        for (preset, frames, every) in [("pno", 0, 1), ("org", 0, 1), ("fx1", FX_FRAMES, FX_EVERY)]
        {
            let p = preset_named(preset).unwrap();
            let (mut t, _) = wrap_tiered("n", Core::new(&[]), &p, vec![]).unwrap();
            let w = wrap_node("n", Core::new(&[]), &p, vec![], Engine::Interp).unwrap();
            assert_eq!(
                (t.in_frames(), t.every(), t.core_mut().is_some()),
                (frames, every, true),
                "{preset}"
            );
            assert_eq!((t.in_frames(), t.every()), (w.in_frames(), w.every()));
        }
    }

    #[test]
    fn sy_and_smp_chips_are_wrapped_but_never_leave_the_interpreter() {
        for preset in ["sy", "smp"] {
            let p = preset_named(preset).unwrap();
            let (n, h) = wrap_tiered("s", Core::new(&[]), &p, vec![]).unwrap();
            h.request(SharcTier::Uop);
            assert_eq!(n.in_frames(), 0);
            assert_eq!(h.report("s").effective, SharcTier::Interp);
        }
    }

    #[test]
    fn no_images_build_no_chips() {
        let im = Images {
            arm: None,
            chips: vec![],
            missing: vec![],
        };
        let t = build_tiered_chips(&im, SharcTier::Uop).unwrap();
        assert!(t.chips.is_empty() && t.handles.is_empty());
    }
}
