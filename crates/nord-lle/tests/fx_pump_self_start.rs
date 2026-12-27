//! The ARM runs its own FX stage pump: no harness call starts it (bean ns4-xic0,
//! `docs/research/lle-fx-pump-start.md`). With empty stage pools the pump runs and writes nothing;
//! with the pool counts served from the DSP images it writes the stages itself, at boot and after
//! an effect edit.
//!
//! Needs local, never committed data (D20, D128); without it the test prints `SKIPPED` and passes:
//! `NS4_LLE_DIR=DIR` with `arm/{bank0_CODE.bin,bank0_SRAM.bin,eeprom.bin}` (v1.66, the EEPROM
//! holds "B3 Old Forest") and `{PNO,FX}/core{1,2}_sram.bin`. `NS4_LLE_VOX_DIR`: the same with
//! "Vintage Vox J3".
//!
//! ```text
//! NS4_LLE_DIR=$PWD/.reference/img cargo test --release -p nord-lle --test fx_pump_self_start -- --nocapture
//! ```
use nord_arm::machine::system::Message;
use nord_arm::machine::Hook;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::fx_install_at::PUMP_FN;
use nord_lle::fx_unit_edit::{apply, Edit};
use nord_lle::load::{read_dir, Images};
use std::path::{Path, PathBuf};

/// VERIFIED (disassembly, `docs/research/lle-fx-stage-install.md` s1): the three writers of
/// word 0 of a stage record, v1.66.
/// Checked by `the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten`.
const WRITERS: [u32; 3] = [0xC021_D928, 0xC021_DA80, 0xC021_DC14];
/// VERIFIED (disassembly, `docs/research/fx-enable-gating.md` s1): the pump command setter
/// `(pump, task, on)`, v1.66.
/// Checked by `the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten`.
const SETTER: u32 = 0xC021_EB80;
/// VERIFIED (`docs/research/arm-edit-params.csv`): `Edt_Effects_kAmpEnable`, `kRvbEnable`,
/// `kRvbType`.
/// Checked by `the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten`.
const AMP_ENABLE: u32 = 0x19E;
const RVB_ENABLE: u32 = 0x1B8;
const RVB_TYPE: u32 = 0x1BA;
/// The stage record windows as DM words, FX cores (comm 0) and PNO core 1 (comm 1), v1.66.
/// VERIFIED: the FX base `0xB63EE` (`docs/research/fx-chain-install.md` s3), the PNO base
/// `0xC2F4A` (`docs/research/b3-leslie-pump-install.md` s1) and the FX end `0xB6520`
/// (`docs/research/lle-fx-stage-install.md` s1). ASSUMED: the PNO end `0xC3040`, a margin above
/// its 18 rows.
/// Checked by `the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten`.
const STAGES: [(u8, std::ops::Range<u32>); 2] = [(0, 0xB63EE..0xB6520), (1, 0xC2F4A..0xC3040)];
/// ASSUMED: ARM ticks long enough for the boot recall, a program change or an edit to settle.
const SETTLE: u64 = 1500;

/// Cumulative `(pump entries, stage writer entries, setter entries)` after each step of
/// [`STEPS`]. VERIFIED by
/// `the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten` on v1.66; `docs/research/lle-fx-pump-start.md` s2.
type Table = [(u64, u64, u64); 8];
const STEPS: [&str; 8] = [
    "boot",
    "key",
    "program change",
    "kRvbType 3",
    "kRvbEnable 0",
    "kRvbEnable 1",
    "kAmpEnable 0",
    "kAmpEnable 1",
];
const OLD_FOREST_EMPTY: Table = [
    (56, 0, 41),
    (56, 0, 41),
    (82, 0, 66),
    (110, 0, 66),
    (138, 0, 68),
    (166, 0, 80),
    (194, 0, 94),
    (222, 0, 108),
];
const OLD_FOREST_SERVED: Table = [
    (56, 10, 41),
    (56, 10, 41),
    (101, 26, 66),
    (129, 26, 66),
    (157, 26, 68),
    (185, 38, 80),
    (243, 68, 94),
    (301, 110, 108),
];
const VOX_EMPTY: Table = [
    (56, 0, 35),
    (56, 0, 35),
    (90, 0, 62),
    (118, 0, 62),
    (146, 0, 64),
    (174, 0, 76),
    (202, 0, 90),
    (230, 0, 104),
];
const VOX_SERVED: Table = [
    (56, 9, 35),
    (56, 9, 35),
    (89, 23, 62),
    (129, 23, 62),
    (157, 23, 64),
    (185, 35, 76),
    (243, 65, 90),
    (301, 107, 104),
];

fn dir(var: &str) -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var(var).ok()?);
    let need = [
        "arm/bank0_CODE.bin",
        "arm/bank0_SRAM.bin",
        "arm/eeprom.bin",
        "PNO/core1_sram.bin",
        "PNO/core2_sram.bin",
        "FX/core1_sram.bin",
        "FX/core2_sram.bin",
    ];
    need.iter().all(|f| d.join(f).exists()).then_some(d)
}

struct Run {
    arm: Arm0,
    msgs: Vec<Message>,
}

impl Run {
    fn boot(images: &Images, pools: bool) -> Self {
        let im = images.arm.as_ref().expect("ARM images");
        let dm = nord_lle::boot_pools::pool_dm(images);
        let arm = Arm0::boot_with(&im.code, &im.sram, im.eeprom.as_deref(), |m| {
            for pc in WRITERS.into_iter().chain([SETTER]) {
                assert_eq!(
                    m.read32(pc) >> 16,
                    0xE92D,
                    "{pc:#x}: a function entry (`push`)"
                );
            }
            for pc in WRITERS.into_iter().chain([PUMP_FN, SETTER]) {
                m.add_hook(pc, Hook::Count);
            }
            if pools {
                assert!(nord_lle::boot_pools::install(m, dm), "v1.66 image expected");
            }
        })
        .unwrap();
        Self {
            arm,
            msgs: Vec::new(),
        }
    }

    /// The counts after `SETTLE` more ticks; no host pump call.
    fn settle(&mut self) -> (u64, u64, u64) {
        for _ in 0..SETTLE {
            self.arm.tick().unwrap();
            self.arm.take_messages(&mut self.msgs);
        }
        let m = self.arm.machine_dbg().unwrap();
        let hits = |pc: &u32| m.hit_counts.get(pc).map_or(0, |e| e.0);
        (
            hits(&PUMP_FN),
            WRITERS.iter().map(hits).sum(),
            hits(&SETTER),
        )
    }

    fn edit(&mut self, id: u32, value: u32) -> (u64, u64, u64) {
        let m = self.arm.machine_dbg().unwrap();
        assert!(apply(m, &[Edit { id, value }]) > 0, "no unit owns {id:x}");
        self.settle()
    }

    /// One row per entry of [`STEPS`].
    fn table(&mut self) -> Table {
        let boot = self.settle();
        self.arm.midi(&[0x90, 60, 100]);
        let key = self.settle();
        self.arm.midi(&[0xC0, 1]);
        let program = self.settle();
        [
            boot,
            key,
            program,
            self.edit(RVB_TYPE, 3),
            self.edit(RVB_ENABLE, 0),
            self.edit(RVB_ENABLE, 1),
            self.edit(AMP_ENABLE, 0),
            self.edit(AMP_ENABLE, 1),
        ]
    }

    /// Posts into the stage window of each chip of [`STAGES`]; the ARM's `word1` is a DSP byte
    /// address (`0x2800_0000 + 4 * DM word`, bit 23 = core 2).
    fn stage_posts(&self) -> [usize; 2] {
        for (comm, window) in STAGES {
            // the lowest post of a served boot is the two words under the first row
            let low = self
                .msgs
                .iter()
                .filter(|m| m.comm == comm)
                .map(|m| (m.word1.wrapping_sub(0x2800_0000) / 4) & 0x1F_FFFF)
                .filter(|w| (window.start - 0x40..window.end).contains(w))
                .min();
            if let Some(low) = low {
                assert_eq!(low, window.start - 2, "comm {comm}");
            }
        }
        STAGES.map(|(comm, window)| {
            self.msgs
                .iter()
                .filter(|m| {
                    let word = (m.word1.wrapping_sub(0x2800_0000) / 4) & 0x1F_FFFF;
                    m.comm == comm && window.contains(&word)
                })
                .count()
        })
    }
}

/// Runs both boots of the program in `d` and checks the tables.
fn check(d: &Path, name: &str, empty_want: Table, served_want: Table) {
    let images = read_dir(d).unwrap();

    let mut run = Run::boot(&images, false);
    let empty = run.table();
    assert_eq!(run.stage_posts(), [0, 0], "no free slot, no stage post");
    let mut run = Run::boot(&images, true);
    let served = run.table();
    let posts = run.stage_posts();

    println!(
        "{name} (pump entries, writes, setter entries); stage posts [comm 0, comm 1] {posts:?}"
    );
    for (i, step) in STEPS.iter().enumerate() {
        println!("  {step:<15} empty {:?} served {:?}", empty[i], served[i]);
    }
    assert!(posts.iter().all(|&n| n > 0), "stages reach FX and PNO");
    assert_eq!(empty, empty_want);
    assert_eq!(served, served_want);
    for t in [empty, served] {
        assert_eq!(t[1], t[0], "a key does not start the pump");
        assert!(t[2].0 > t[1].0, "a program change starts the pump");
        assert!(t[3].0 > t[2].0 && t[3].2 == t[2].2, "kRvbType: no setter");
    }
}

#[test]
fn the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten() {
    let Some(d) = dir("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR with the v1.66 images is not set");
        return;
    };
    check(&d, "B3 Old Forest", OLD_FOREST_EMPTY, OLD_FOREST_SERVED);
}

#[test]
fn a_vox_program_drives_the_pump_the_same_way() {
    let Some(d) = dir("NS4_LLE_VOX_DIR") else {
        nord_testskip::skip("NS4_LLE_VOX_DIR with the Vintage Vox J3 images is not set");
        return;
    };
    check(&d, "Vintage Vox J3", VOX_EMPTY, VOX_SERVED);
}
