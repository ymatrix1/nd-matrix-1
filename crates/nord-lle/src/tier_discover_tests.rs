//! The uop tier translates only the code a pass runs: data in the VISA window stays data.

use crate::node::TierNode;
use crate::tier_fixtures::{tone_node, IN_BASE, OUT_BASE};
use crate::tiers::SharcTier;
use nord_sharc::runner::audio_bus::BusNode;

/// The tone node with non-zero data (a table of the image) on the pages the pass stores to, and a
/// non-zero word in the input buffer. `OUT_BASE` as a normal word is in the VISA short-word window.
fn node_with_data() -> nord_sharc::runner::audio_bus_node::CoreNode {
    let mut n = tone_node("t");
    for a in 0..16 {
        n.job.core.dm_write(OUT_BASE + a, 0x3F80_0000 + a).unwrap();
    }
    for a in 0..4 {
        n.job.core.dm_write(IN_BASE + a, 0x3F00_0000 + a).unwrap();
    }
    n
}

#[test]
fn stores_into_data_next_to_no_code_are_not_self_modifying_code() {
    let (mut interp, _) = TierNode::pass(node_with_data());
    for tier in [SharcTier::Uop, SharcTier::UopChecked] {
        let (mut fast, h) = TierNode::pass(node_with_data());
        h.request(tier);
        let mut settled = 0;
        for pass in 0..32 {
            let want = interp.run_pass(&[]).unwrap();
            assert_eq!(fast.run_pass(&[]).unwrap(), want, "{tier:?} pass {pass}");
            if pass == 4 {
                settled = h.report("t").uop.translations;
            }
        }
        let r = h.report("t").uop;
        assert_eq!(
            r.smc, 0,
            "{tier:?}: a data store hit a translated page: {r:?}"
        );
        assert!(settled > 0, "{tier:?}: nothing was translated: {r:?}");
        assert_eq!(r.translations, settled, "{tier:?}: retranslation churn");
        assert!(r.steps_uop > r.steps_core_step, "{tier:?}: {r:?}");
        let (a, b) = (interp.core_mut().unwrap(), fast.core_mut().unwrap());
        assert_eq!(a.state_mismatch(b), None, "{tier:?}");
        (interp, _) = TierNode::pass(node_with_data());
    }
}
