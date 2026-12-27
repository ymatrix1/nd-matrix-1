//! The descriptors the To Rotary loop relies on, checked on the user's images
//! (`docs/research/lle-piano-to-rotary.md`).
//!
//! Needs local, never committed data (D20, D128); without it the test prints `SKIPPED` and passes:
//! `NS4_LLE_DIR=DIR` with `{PNO,ORG,FX}/core1_l2.bin` (v1.66).
//!
//! ```text
//! NS4_LLE_DIR=$PWD/.reference/img cargo test --release -p nord-lle --test rotary_loop -- --nocapture
//! ```
use nord_lle::rotary_loop::read_plan;
use std::path::Path;

#[test]
fn the_images_wire_one_fx_bus_of_two_blocks_to_one_pno_block() {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR is not set");
        return;
    };
    let plan = read_plan(Path::new(&dir)).expect("plan");
    // 20 words per FX core, 40 into PNO core 1, the same count both ways
    for (core, tx) in plan.tx.iter().enumerate() {
        println!("FX core {} bus at {:#x?}", core + 1, [tx[0][0], tx[1][0]]);
        assert_eq!((tx[0].len(), tx[1].len()), (20, 20));
    }
    println!(
        "PNO core 1 receive at {:#x?}",
        [plan.rx[0][0], plan.rx[1][0]]
    );
    assert_eq!((plan.rx[0].len(), plan.rx[1].len()), (40, 40));
    assert_eq!(plan.strip.source, "pno2");
}
