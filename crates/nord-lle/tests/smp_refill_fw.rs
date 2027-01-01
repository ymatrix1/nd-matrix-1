//! SMP page refill with real data (`ns4-pnoc`): the booted ARM plays a bound factory piano and
//! the SMP chip pages the file in through its external-port DMA chain. The last bank 3 word of
//! each tick in each data memory address must be the file's word, every page read must lie in a stroke the ARM
//! named, and each such stroke must be read from its start
//! (`docs/research/lle-smp-refill-real-data.md`). The second test binds a piano on each layer and
//! holds both files to the same checks (`docs/research/lle-smp-second-piano.md`).
//!
//! Needs `NS4_LLE_DIR` (ARM images, `arm/eeprom.bin`, `arm/boot_log.jsonl`, SMP image) and the
//! v1.66 factory bank (local, never committed, D20). The two piano test also needs
//! `arm/eeprom-two-pianos.bin`, a store with a program that sounds both piano layers:
//! `python tools/make_program_eeprom.py - "Stage Pianos 1.ns4p" $NS4_LLE_DIR/arm/eeprom-two-pianos.bin`.

use nord_core::cbin::Ns4BackupArchive;
use nord_core::lle_io::{link, LleEvent, LleInput};
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::engine::{LleEngine, Precision};
use nord_lle::load::{build_chips, default_routes, parse_boot_log, read_dir, BootLogArm};
use nord_lle::piano_bind_at::PianoBindAtArm;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const PIANO: &str = "Piano/Grand/Astoria Grand Lrg 6.1.npno";
/// The pianos of layers A and B of the factory program `Bank C/Stage Pianos 1`.
const TWO_PIANOS: [&str; 2] = [
    "Piano/Grand/White Grand XL 6.3.npno",
    "Piano/Grand/EGrand 3 Sml 6.1.npno",
];
/// ARM ticks: the bind, then three keys held long enough to cross several pages.
const BIND: u64 = 200;
const NOTES: [u8; 3] = [48, 60, 84];
const FIRST_ON: u64 = 1500;
const SPACING: u64 = 4000;
const HELD: u64 = 3000;
const TICKS: u64 = FIRST_ON + SPACING * NOTES.len() as u64;
/// Bytes of one stereo page (`smp-page-refill.md` s2).
const PAGE: u64 = 2044;

#[test]
fn the_smp_pages_the_bound_piano_in_from_the_file() {
    refill(&[PIANO], None);
}

#[test]
fn the_smp_pages_in_a_second_piano_from_its_own_file() {
    refill(&TWO_PIANOS, Some("arm/eeprom-two-pianos.bin"));
}

/// Binds `pianos` (layer A, then B), plays the notes and holds every word read to its file.
fn refill(pianos: &[&str], eeprom: Option<&str>) {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return;
    };
    let bank = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        },
        PathBuf::from,
    );
    let Ok(archive) = Ns4BackupArchive::open(&bank) else {
        nord_testskip::skip("factory bank not found");
        return;
    };
    let Ok(boot) = std::fs::read_to_string(dir.join("arm/boot_log.jsonl")) else {
        nord_testskip::skip("NS4_LLE_DIR has no arm/boot_log.jsonl");
        return;
    };
    let images = read_dir(&dir).unwrap();
    let Some(im) = images.arm.as_ref() else {
        nord_testskip::skip("NS4_LLE_DIR has no ARM images");
        return;
    };
    let eeprom = match eeprom {
        None => im.eeprom.clone(),
        Some(name) => match std::fs::read(dir.join(name)) {
            Ok(bytes) => Some(bytes),
            Err(_) => {
                nord_testskip::skip("NS4_LLE_DIR has no arm/eeprom-two-pianos.bin");
                return;
            }
        },
    };
    let mut file = std::fs::File::open(&bank).unwrap();
    let npnos: Vec<Vec<u8>> = pianos
        .iter()
        .map(|p| archive.read_entry(&mut file, p).expect("piano"))
        .collect();

    let chips = build_chips(&images).unwrap();
    let routes = default_routes(&chips);
    let arm = Arm0::boot(&im.code, &im.sram, eeprom.as_deref()).unwrap();
    let arm: Box<dyn ArmHost> = Box::new(BootLogArm::new(arm, parse_boot_log(&boot)));
    let mut bind = PianoBindAtArm::new(arm, npnos[0].clone(), BIND);
    if let Some(second) = npnos.get(1) {
        bind = bind.with_second(second.clone());
    }
    let arm: Box<dyn ArmHost> = Box::new(bind);
    let mut e = LleEngine::new(arm, chips, routes, Precision::Exact).unwrap();
    e.bind_smp(npnos[0].clone()).unwrap();
    for npno in &npnos[1..] {
        e.bind_smp_also(npno.clone()).unwrap();
    }
    let smp = e.node_names().iter().position(|n| n == "smp").expect("SMP");
    let (mut host, mut eng) = link(64);

    let mut transfers = 0;
    let (mut checked, mut wrong) = (0u64, 0u64);
    // first byte read of each (file, stroke), relative to the stroke's file offset
    let mut first: BTreeMap<(usize, usize), u64> = BTreeMap::new();
    // file page numbers read, per (file, stroke)
    let mut pages: BTreeMap<(usize, usize), BTreeSet<u64>> = BTreeMap::new();
    for tick in 0..TICKS {
        for (k, &note) in NOTES.iter().enumerate() {
            let on = FIRST_ON + SPACING * k as u64;
            if tick == on {
                let channel = 0;
                assert!(host.events.push(LleEvent::NoteOn {
                    channel,
                    note,
                    velocity: 100
                }));
            }
            if tick == on + HELD {
                assert!(host.events.push(LleEvent::NoteOff {
                    channel: 0,
                    note,
                    velocity: 0
                }));
            }
        }
        e.drain(&mut eng.events);
        e.step().unwrap();

        let strokes: Vec<Vec<(u64, usize)>> = (0..pianos.len())
            .map(|f| {
                let mut s: Vec<_> = e
                    .smp_refill()
                    .unwrap()
                    .strokes_of(f)
                    .iter()
                    .map(|s| (u64::from(s.offset), s.index))
                    .collect();
                s.sort_unstable();
                s
            })
            .collect();
        let core = e.bus.nodes_mut()[smp].core_mut().unwrap();
        let Some(chain) = core.epchain() else {
            continue;
        };
        // taken every tick, so the capped log never fills
        let log = std::mem::take(&mut chain.log);
        assert!(
            log.len() < nord_sharc::core::periph::epchain::LOG_CAP,
            "the log filled within one tick: transfers were not checked"
        );
        transfers += log.len();
        // flash words of the placed files, as (first, end, file)
        let spans: Vec<(u64, u64, usize)> = chain.flash.as_ref().map_or_else(Vec::new, |f| {
            (0..pianos.len())
                .filter_map(|i| Some((f.file_base(i)?, f.file_words(i)?, i)))
                .map(|(base, words, i)| (base, base + words, i))
                .collect()
        });
        // the latest transfer into each DM word of this tick, with the latch it ran under
        let mut latest: BTreeMap<u32, u64> = BTreeMap::new();
        for t in &log {
            if t.ext >> 24 == 0x0C && t.to_dm {
                let latch = u64::from(t.latch);
                for k in 0..t.count {
                    let flash = latch << 24 | u64::from((t.ext + t.ext_mod * k) & 0xFF_FFFF);
                    latest.insert(t.int + t.int_mod * k, flash);
                }
            }
        }
        for (dm, flash) in latest {
            let &(base, _, f) = spans
                .iter()
                .find(|s| (s.0..s.1).contains(&flash))
                .expect("a read outside every placed file");
            let word = flash - base;
            let at = usize::try_from(word * 2).unwrap();
            let npno = &npnos[f];
            let want = u32::from(u16::from_be_bytes([npno[at], npno[at + 1]]));
            checked += 1;
            wrong += u64::from(core.dm_peek(dm).map(|v| v & 0xFFFF) != Some(want));
            let i = strokes[f].partition_point(|s| s.0 <= word * 2);
            let (start, stroke) = strokes[f][i.checked_sub(1).expect("a read below every stroke")];
            let at = first.entry((f, stroke)).or_insert(u64::MAX);
            *at = (*at).min(word * 2 - start);
            pages
                .entry((f, stroke))
                .or_default()
                .insert((word * 2 - start) / PAGE);
        }
    }

    let aborted = e.bus.nodes_mut()[smp]
        .core_mut()
        .and_then(|c| c.epchain().map(|c| c.aborted))
        .unwrap();
    let outside = e.bus.nodes_mut()[smp]
        .core_mut()
        .and_then(|c| {
            c.epchain()
                .and_then(|c| c.flash.as_ref().map(|f| f.outside))
        })
        .unwrap();
    let r = e.smp_refill().unwrap();
    let longest = pages.values().map(BTreeSet::len).max().unwrap_or(0);
    eprintln!(
        "descriptors {} law {} placed {}; transfers {}; words checked {checked}, wrong {wrong}; \
         strokes read {} announced {}; most pages of one stroke {longest}; outside {outside}",
        r.descriptors,
        r.law_ok,
        r.placed,
        transfers,
        pages.len(),
        (0..pianos.len())
            .map(|f| r.announced_of(f).len())
            .sum::<usize>(),
    );
    assert!(r.descriptors >= NOTES.len() as u64, "no descriptor per key");
    assert_eq!(r.law_ok, r.descriptors, "a descriptor broke the page law");
    assert_eq!(r.placed, pianos.len() as u64, "each file placed once");
    assert_eq!(e.stats.bad_descriptors, 0);
    assert_eq!(aborted, 0, "no aborted chain");
    assert_eq!(outside, 0, "a read fell outside the file");
    assert!(checked > 10_000, "{checked}");
    assert_eq!(wrong, 0, "a word in data memory is not the file's word");
    let stray: Vec<_> = pages
        .keys()
        .filter(|(f, s)| !r.announced_of(*f).contains(s))
        .collect();
    assert!(
        stray.is_empty(),
        "read strokes the ARM did not name: {stray:?}"
    );
    for f in 0..pianos.len() {
        assert!(!r.announced_of(f).is_empty(), "no stroke of file {f} named");
        let unread: Vec<_> = r
            .announced_of(f)
            .iter()
            .filter(|s| !pages.contains_key(&(f, **s)))
            .collect();
        assert!(
            unread.is_empty(),
            "named strokes of file {f} never read: {unread:?}"
        );
    }
    // a key starts at the stroke's first payload word, behind the 2 byte page header
    assert!(
        first.values().all(|&b| b == 2),
        "a stroke was not read from its start: {first:?}"
    );
    assert!(longest > 2, "no voice refilled past its second page");
}
