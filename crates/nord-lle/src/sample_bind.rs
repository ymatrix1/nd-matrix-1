//! Serve one library sample to the booted `Arm0` and bind it to every SAMPLE-flagged synth layer,
//! the way the Python harness does (`tools/arm_dsp_capture.py` `bind_samples`,
//! `tools/arm_sample_probe.py`).
//!
//! The Rust boot has no storage model: a recalled SAMPLE program sets the layer's sample flag but
//! the layer's sample slot list stays empty, so the synth voice event ends before any SY message
//! (`docs/research/golden-audio.md` s7). [`bind_samples`] stands in for the missing sample
//! library: it serves each `.nsmp4` as a library entry, runs the firmware's own sample loader and
//! puts the loaded pool object in slot 0 of each flagged layer. The **caller** triggers it
//! (D20: file data is read at run time, never embedded) and chooses the files;
//! [`crate::sample_resolve`] names the ones the recalled program asks for. The pool ids (1 on)
//! stand in for the program's own (ASSUMED, as in the Python harness).
//!
//! The device directory is the firmware's block table: one pointer per flash block, to the entry
//! of the file that holds it. The stream address the ARM gives a voice is `(block, position)`
//! with `block` = the file's first table slot plus the block inside the file, so each file takes
//! [`flash_blocks`] slots and no two files share a flash word. EMPIRICAL (OS v1.66, `Soul Bass
//! Split`, three samples): each voice's `(block, position, read offset)` is exactly the data
//! start of a stroke of its own file, 32 words on; a file moved `n` slots up moves its voices'
//! blocks by `n` (`docs/research/sy-chain-sample-file.md`).

use nord_arm::machine::{Machine, Stop};

use crate::library_flash::SY_BLOCKS;
use crate::sound_bind::CALL_BUDGET;
use nord_sharc::core::periph::epchain::PAGE_DATA;

/// Per-layer synth object table, slot list offset, flag word offset. VERIFIED
/// (`tools/verify_nord_lle_provenance.py`, OS v1.66): ARM code indexes `LAYER_TABLE` by 4 bytes
/// per entry, then reads the object's word at `SLOT_LIST` (and the word it points to) and its byte
/// at `FLAG`. EMPIRICAL: what the three mean (`tools/arm_sample_probe.py` `SYNTH_LAYER_TABLE`,
/// `SLOT_LIST_OFFSET`, `STATUS_OFFSET`; `tests/sample_layer_gate.rs`).
pub const LAYER_TABLE: u32 = 0xC05B_028C;
pub const SLOT_LIST: u32 = 0x4C0;
pub const FLAG: u32 = 0x4BC;
/// Entries of the table.
pub const LAYERS: u32 = 5;
/// Table entry of synth layer `l` (0 = A, 1 = B, 2 = C) is `ENTRIES_PER_LAYER * l`. EMPIRICAL
/// (OS v1.66, `Soul Bass Split`): the flagged entries of a program with three SAMPLE layers are
/// 0, 2 and 4, and a file bound at each changes the stream address of that layer's voices only.
pub const ENTRIES_PER_LAYER: u32 = 2;
/// Sample manager word, sample loader `(manager, key_pair, skip_pair)` and the slot binder
/// `(slot list, id)`. VERIFIED (`tools/verify_nord_lle_provenance.py`, OS v1.66): the loader
/// address is a function entry whose body loads the manager word and compares a word with
/// [`SAMPLE_TYPE_WORD`]; the binder address is a called function that loads the manager word, keeps
/// both arguments and stores through the first. EMPIRICAL: what the two calls do
/// (`arm_sample_probe.py` `SAMPLE_MANAGER`, `SAMPLE_LOADER`, `SAMPLE_BIND`; the loader returned 0
/// "Sample is ok" in the Python run; the Rust run is `tests/sample_layer_gate.rs`).
pub const SAMPLE_MANAGER: u32 = 0xC055_D9B0;
pub const SAMPLE_LOADER: u32 = 0xC01D_710C;
pub const SAMPLE_BIND: u32 = 0xC01E_5978;
/// Library entry and pool id of the stand-in sample. ASSUMED: the hash-to-file map is unknown;
/// a program's real sample id would confirm it.
pub const SAMPLE_ID: u32 = 1;
/// Sample device header: name bytes, type word at `0x68`, backup bytes from `NSMP` (`0x2C`) at
/// `0x74`. EMPIRICAL: `arm_sample_probe.py` `sample_device_image` (disassembly of `0xC0095C0C`).
pub const SAMPLE_HEADER: usize = 0x74;
/// EMPIRICAL: same source.
pub const SAMPLE_TYPE_OFFSET: usize = 0x68;
/// VERIFIED (`tools/verify_nord_lle_provenance.py`, OS v1.66): the sample loader compares a word
/// with it.
pub const SAMPLE_TYPE_WORD: u32 = 0x6E73_6D70;
pub const NSMP_OFFSET: usize = 0x2C;
/// Directory fields the loader tests in the device directory `[device + 0x60]`. EMPIRICAL: same
/// script (`DIR_START`, `DIR_COUNT`, `DIR_VECTOR`).
const DIR_START: u32 = 0x10;
const DIR_COUNT: u32 = 0x14;
const DIR_VECTOR: u32 = 0x2C;
/// Scratch RAM above the settled heap for the directory entry and the key pair. ASSUMED free
/// (the Python harness uses the same addresses).
const DIR_SCRATCH: u32 = 0x90FE_0000;
/// The entries behind the block table, which takes up to [`SY_BLOCKS`] pointers.
const ENTRY_SCRATCH: u32 = DIR_SCRATCH + 4 * SY_BLOCKS;
const PAIR_SCRATCH: u32 = 0x90FF_0000;

/// What [`bind_samples`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleBindReport {
    /// Layers whose flag byte was 1 before the bind.
    pub layers: Vec<u32>,
    /// Return value of the sample loader (0 = "Sample is ok").
    pub load_status: u32,
    /// Slot 0 of each flagged layer after the bind.
    pub slot0: Vec<u32>,
}

/// The sample device file the loader reads: header, then the backup from `NSMP` on.
pub fn sample_device_image(nsmp: &[u8], name: &str) -> Vec<u8> {
    let mut head = vec![0u8; SAMPLE_HEADER];
    let raw = name.as_bytes();
    let n = raw.len().min(SAMPLE_TYPE_OFFSET);
    head[..n].copy_from_slice(&raw[..n]);
    head[SAMPLE_TYPE_OFFSET..SAMPLE_TYPE_OFFSET + 4]
        .copy_from_slice(&SAMPLE_TYPE_WORD.to_le_bytes());
    head.extend_from_slice(nsmp.get(NSMP_OFFSET..).unwrap_or(&[]));
    head
}

/// Flash blocks the laid out file of `nsmp` takes: the words of
/// [`crate::sample_pcm::flash_words`] in pages of [`PAGE_DATA`].
pub fn flash_blocks(nsmp: &[u8]) -> u32 {
    let bytes =
        crate::ffs_image::SY.head_bytes + SAMPLE_HEADER + nsmp.len() - NSMP_OFFSET.min(nsmp.len());
    bytes.div_ceil(4).div_ceil(PAGE_DATA as usize) as u32
}

/// The first block of each of `files` when they lie one after another from block 0.
pub fn block_bases(files: &[&[u8]]) -> Vec<u32> {
    files
        .iter()
        .scan(0, |next, f| {
            let base = *next;
            *next += flash_blocks(f);
            Some(base)
        })
        .collect()
}

/// Layers of the table whose sample flag byte is 1.
pub fn flagged_layers(m: &mut Machine) -> Vec<u32> {
    (0..LAYERS)
        .filter(|l| {
            let obj = m.read32(LAYER_TABLE + 4 * l);
            obj != 0 && m.read32(obj + FLAG) & 0xFF == 1
        })
        .collect()
}

fn slot_list(m: &mut Machine, layer: u32) -> u32 {
    let obj = m.read32(LAYER_TABLE + 4 * layer);
    m.read32(obj + SLOT_LIST)
}

fn call(m: &mut Machine, what: &str, addr: u32, args: &[u32]) -> Result<u32, String> {
    let (r, stop) = m.call_preserving(addr, args, CALL_BUDGET);
    match stop {
        Stop::Until => Ok(r),
        s => Err(format!("{what} did not return: {s:?}")),
    }
}

/// Synth layers of a program.
pub const SYNTH_LAYERS: usize = 3;

/// The sample each synth layer of [`LAYER_TABLE`] takes: `default` unless the layer has its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayerSamples<'a> {
    pub default: Option<&'a [u8]>,
    /// Indexed by synth layer: 0 = A, 1 = B, 2 = C.
    pub layers: [Option<&'a [u8]>; SYNTH_LAYERS],
}

impl<'a> LayerSamples<'a> {
    /// The file of table entry `entry`. Odd entries take their layer's file too (ASSUMED: no
    /// run has flagged one).
    fn of(&self, entry: u32) -> Option<&'a [u8]> {
        self.layers
            .get((entry / ENTRIES_PER_LAYER) as usize)
            .copied()
            .flatten()
            .or(self.default)
    }
}

impl<'a> LayerSamples<'a> {
    /// The distinct files, in library entry order: the default, then layers A, B and C. Entry
    /// `i` is [`SAMPLE_ID`] `+ i`; its blocks start at [`block_bases`]`[i]`.
    pub fn files(&self) -> Vec<&'a [u8]> {
        let mut files: Vec<&'a [u8]> = Vec::new();
        for f in std::iter::once(self.default).chain(self.layers).flatten() {
            if !files.contains(&f) {
                files.push(f);
            }
        }
        files
    }
}

/// Serves `nsmp` (an `.nsmp4` file, at least up to its header tables) as library entry
/// [`SAMPLE_ID`], runs the firmware's sample loader and binds the loaded object to every flagged
/// layer. `Err` when the manager or directory is missing or a call does not return. No flagged
/// layer is not an error: the report lists none and nothing is touched.
pub fn bind_samples(m: &mut Machine, nsmp: &[u8]) -> Result<SampleBindReport, String> {
    let all = LayerSamples {
        default: Some(nsmp),
        ..LayerSamples::default()
    };
    bind_layer_samples(m, &all)
}

/// [`bind_samples`] with a sample per layer: each distinct file is one library entry
/// ([`LayerSamples::files`], all loaded when any layer is flagged), and every flagged layer gets
/// the entry of its file. A flagged layer without a file stays unbound.
pub fn bind_layer_samples(
    m: &mut Machine,
    samples: &LayerSamples,
) -> Result<SampleBindReport, String> {
    let files = samples.files();
    // `(table entry, library entry)` of the flagged entries that get a file
    let bound: Vec<(u32, u32)> = flagged_layers(m)
        .into_iter()
        .filter_map(|l| {
            let file = samples.of(l)?;
            let at = files.iter().position(|f| *f == file)?;
            Some((l, SAMPLE_ID + at as u32))
        })
        .collect();
    let layers: Vec<u32> = bound.iter().map(|(l, _)| *l).collect();
    if layers.is_empty() {
        return Ok(SampleBindReport {
            layers,
            load_status: 0,
            slot0: vec![],
        });
    }
    let manager = m.read32(SAMPLE_MANAGER);
    let device = m.read32(manager);
    let directory = if manager == 0 {
        0
    } else {
        m.read32(device + 0x60)
    };
    if directory == 0 {
        return Err("no sample manager or device directory (is the boot settled?)".into());
    }
    let blocks: u32 = files.iter().map(|f| flash_blocks(f)).sum();
    if blocks > SY_BLOCKS {
        return Err(format!(
            "samples of {blocks} flash blocks exceed the {SY_BLOCKS} of the SY volume"
        ));
    }
    let mut lib = m.library.take().unwrap_or_default();
    lib.kind = 0;
    lib.sample_descriptor = true;
    // directory entry: u16 blocks, u16 0, u16 id (`0xC00961B0` reads it); vector[0] -> the block
    // table, one entry pointer per flash block
    for ((i, file), base) in (0u32..).zip(&files).zip(block_bases(&files)) {
        let id = SAMPLE_ID + i;
        let image = sample_device_image(file, "Sample");
        let mut entry = [0u8; 0x40];
        entry[0..2].copy_from_slice(&(flash_blocks(file) as u16).to_le_bytes());
        entry[4..6].copy_from_slice(&(id as u16).to_le_bytes());
        for b in base..base + flash_blocks(file) {
            m.write32(DIR_SCRATCH + 4 * b, ENTRY_SCRATCH + 0x40 * i);
        }
        m.bus.mem.write_bytes(ENTRY_SCRATCH + 0x40 * i, &entry);
        lib.files.insert(id, image);
    }
    m.install_library_hooks(m.layout.file_read, m.layout.dir_lookup);
    m.set_library(lib);
    let vector = m.read32(directory + DIR_VECTOR);
    m.write32(vector, DIR_SCRATCH);
    m.write32(directory + DIR_START, 0);
    m.write32(directory + DIR_COUNT, blocks);
    let mut load_status = 0;
    for i in 0..files.len() as u32 {
        // key pair `{0, id}` and skip pair `{0xFFFF, 0xFFFF}`
        m.write32(PAIR_SCRATCH, (SAMPLE_ID + i) << 16);
        m.write32(PAIR_SCRATCH + 4, 0xFFFF_FFFF);
        let status = call(
            m,
            "sample loader",
            SAMPLE_LOADER,
            &[manager, PAIR_SCRATCH, PAIR_SCRATCH + 4],
        )?;
        load_status = load_status.max(status);
    }
    let mut slot0 = Vec::new();
    for (l, id) in &bound {
        let list = slot_list(m, *l);
        call(m, "slot binder", SAMPLE_BIND, &[list, *id])?;
        slot0.push(m.read32(list));
    }
    Ok(SampleBindReport {
        layers,
        load_status,
        slot0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Table entry, slot list and manager chain of a synthetic machine, the loader and binder
    /// replaced by a few ARM instructions. Test fixture only (the firmware is local, D20).
    fn machine(flag: u32) -> Machine {
        let mut m = Machine::new();
        m.bus.mem.map(0x9000_0000, 0x0100_0000);
        let (obj, list, mgr, dev, dir, vec) = (
            0x9000_1000u32,
            0x9000_2000u32,
            0x9000_3000u32,
            0x9000_4000u32,
            0x9000_5000u32,
            0x9000_6000u32,
        );
        m.write32(LAYER_TABLE, obj);
        m.write32(obj + FLAG, flag);
        m.write32(obj + SLOT_LIST, list);
        m.write32(SAMPLE_MANAGER, mgr);
        m.write32(mgr, dev);
        m.write32(dev + 0x60, dir);
        m.write32(dev + 0x10, 512);
        m.write32(dir + DIR_VECTOR, vec);
        // loader: mov r0,#0; bx lr. binder(list, id): str r1,[r0]; mov r0,#0; bx lr
        for (i, w) in [0xE3A0_0000u32, 0xE12F_FF1E].iter().enumerate() {
            m.write32(SAMPLE_LOADER + 4 * i as u32, *w);
        }
        for (i, w) in [0xE580_1000u32, 0xE3A0_0000, 0xE12F_FF1E]
            .iter()
            .enumerate()
        {
            m.write32(SAMPLE_BIND + 4 * i as u32, *w);
        }
        m.cpu.r[13] = 0x9000_F000;
        m
    }

    #[test]
    fn the_sample_image_has_the_name_the_type_word_and_the_body_from_nsmp() {
        let mut d = vec![0u8; 0x60];
        d[NSMP_OFFSET..NSMP_OFFSET + 4].copy_from_slice(b"NSMP");
        let img = sample_device_image(&d, "Sample");
        assert_eq!(&img[..6], b"Sample");
        assert_eq!(&img[0x68..0x6C], &SAMPLE_TYPE_WORD.to_le_bytes());
        assert_eq!(&img[SAMPLE_HEADER..SAMPLE_HEADER + 4], b"NSMP");
        assert_eq!(img.len(), SAMPLE_HEADER + 0x60 - NSMP_OFFSET);
    }

    #[test]
    fn a_flagged_layer_gets_the_sample_in_slot_zero_and_the_directory_is_set_up() {
        let mut m = machine(1);
        let mut d = vec![0u8; 0x60];
        d[NSMP_OFFSET..NSMP_OFFSET + 4].copy_from_slice(b"NSMP");
        let r = bind_samples(&mut m, &d).unwrap();
        assert_eq!(r.layers, vec![0]);
        assert_eq!(r.load_status, 0);
        assert_eq!(r.slot0, vec![SAMPLE_ID]);
        assert_eq!(m.read32(0x9000_5000 + DIR_COUNT), 1);
        assert_eq!(m.read32(0x9000_6000), DIR_SCRATCH);
        let lib = m.library.as_ref().unwrap();
        assert!(lib.sample_descriptor && lib.files.contains_key(&SAMPLE_ID));
        // key pair {0, 1}, skip pair {0xFFFF, 0xFFFF}
        assert_eq!(m.read32(PAIR_SCRATCH), 1 << 16);
    }

    #[test]
    fn no_flagged_layer_touches_nothing_and_a_missing_manager_is_an_error() {
        let mut m = machine(0);
        let r = bind_samples(&mut m, &[0; 64]).unwrap();
        assert!(r.layers.is_empty() && m.library.is_none());
        let mut m = machine(1);
        m.write32(SAMPLE_MANAGER, 0);
        assert!(bind_samples(&mut m, &[0; 64])
            .unwrap_err()
            .contains("no sample manager"));
    }

    #[test]
    fn a_file_takes_one_table_slot_per_flash_block() {
        // head 12 + header 0x74 + body: one block holds 0x3FE0 words
        let sized = |bytes: usize| {
            let mut d = vec![0u8; bytes];
            d[NSMP_OFFSET..NSMP_OFFSET + 4].copy_from_slice(b"NSMP");
            d
        };
        let fill = 4 * PAGE_DATA as usize - 12 - SAMPLE_HEADER + NSMP_OFFSET;
        assert_eq!(flash_blocks(&sized(fill)), 1);
        assert_eq!(flash_blocks(&sized(fill + 1)), 2);
        assert_eq!(
            flash_blocks(&sized(fill + 1)) as usize,
            crate::sample_pcm::flash_words(&sized(fill + 1))
                .len()
                .div_ceil(PAGE_DATA as usize)
        );
        let (big, small) = (sized(3 * fill), sized(0x60));
        assert_eq!(block_bases(&[&big, &small, &big]), [0, 3, 4]);

        let mut m = machine(1);
        bind_samples(&mut m, &big).unwrap();
        assert_eq!(m.read32(0x9000_5000 + DIR_COUNT), 3);
        for b in 0..3 {
            assert_eq!(m.read32(DIR_SCRATCH + 4 * b), ENTRY_SCRATCH);
        }
    }

    #[test]
    fn layers_with_their_own_files_get_their_own_entries_and_a_shared_file_one() {
        let mut m = machine(1);
        // layers B and C next to A, each with its own slot list
        for l in 1..3u32 {
            let (obj, list) = (0x9000_1000 + 0x800 * l * 16, 0x9000_2000 + 0x100 * l);
            m.write32(LAYER_TABLE + 4 * ENTRIES_PER_LAYER * l, obj);
            m.write32(obj + FLAG, 1);
            m.write32(obj + SLOT_LIST, list);
        }
        let file = |b: u8| {
            let mut d = vec![b; 0x60];
            d[NSMP_OFFSET..NSMP_OFFSET + 4].copy_from_slice(b"NSMP");
            d
        };
        let (one, two) = (file(1), file(2));
        let mut samples = LayerSamples {
            default: Some(&one),
            ..LayerSamples::default()
        };
        samples.layers[1] = Some(&two);
        let r = bind_layer_samples(&mut m, &samples).unwrap();
        assert_eq!(r.layers, vec![0, 2, 4]);
        assert_eq!(r.slot0, vec![SAMPLE_ID, SAMPLE_ID + 1, SAMPLE_ID]);
        assert_eq!(m.read32(0x9000_5000 + DIR_COUNT), 2);
        // one block each: table slot 1 points at the second entry
        assert_eq!(m.read32(DIR_SCRATCH + 4), ENTRY_SCRATCH + 0x40);
        assert_eq!(m.library.as_ref().unwrap().files.len(), 2);

        // no file for a layer: it stays unbound
        let mut only_b = LayerSamples::default();
        only_b.layers[1] = Some(&two);
        assert_eq!(bind_layer_samples(&mut m, &only_b).unwrap().layers, vec![2]);
        assert_eq!(samples.files(), [&one[..], &two[..]]);
        assert_eq!(only_b.files(), [&two[..]]);
    }
}
