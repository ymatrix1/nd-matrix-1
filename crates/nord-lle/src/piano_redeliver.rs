//! The piano settings the firmware could not take at the program recall, delivered again once the
//! stand-in bind has given the layer a sound. The mapping of each value stays in the firmware.
//!
//! **Timbre** (`kEq`, listener `0xC011EC2C`): the mode depends on the piano's family. The listener
//! looks the program's piano `(type, id)` up in the sound directory of the library (`0xC0244520`),
//! then asks the loaded sound with that unique id for its family (`0xC00B281C`). The Rust boot has
//! no storage model, so the directory is empty and every piano got the generic modes
//! (`0x10..=0x12`). Generic Soft `0x10` also tilts the level with velocity (-6.0 dB soft, -1.2 dB
//! at 127), so an Electric Soft program rose about 5 dB more from velocity 30 to 127 than with its
//! own mode `0x13`. [`redeliver`] lends the directory one entry that maps the layer's stored
//! `(type, id)` to the bound sound, dispatches the stored value and puts the directory back.
//!
//! **Dyn Comp** (`0x15E`): after the recall the core byte `+0x20` read 1 (Off) on a program that
//! stores Dyn Comp 1; dispatching the stored value, in Q16.16 as the dispatcher takes it, sets 2.
//! Why the recall leaves it Off is not traced.
//!
//! A later program recall undoes both until the next bind. Addresses are OS v1.66 literals: other
//! versions are left as they were. Evidence: `docs/research/lle-piano-redeliver.md`.

use crate::sound_bind::{PianoLayer, CALL_BUDGET};
use nord_arm::machine::layout::Layout;
use nord_arm::machine::{Machine, Stop};

/// VERIFIED (`tools/arm_boot.py` `DISPATCHER_GLOBAL`): the edit dispatcher's object, client count
/// at `+0x14C`, client pointers from `+0x150`. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const DISPATCHER_GLOBAL: u32 = 0xC055_B160;
/// VERIFIED (`tools/arm_edit_capture.py`): a client sits at `layer + 0x8788`, the layer's stores
/// at `layer + 0x56C0..0x56E8`, a store's setter at `[vtable + 0x20]`.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
const CLIENT_OFFSET: u32 = 0x8788;
/// VERIFIED (same file): the store pointers of a layer object.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
const STORE_SCAN: core::ops::Range<u32> = 0x56C0..0x56E8;
/// VERIFIED (same file): the two store classes, by their setter.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
const STORE_SETTERS: [u32; 2] = [0xC00D_051C, 0xC011_AED0];
/// VERIFIED (same file): vtable of a piano layer object. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const PIANO_LAYER_VTABLE: u32 = 0xC027_ACA0;
/// VERIFIED (same file): the edit dispatch `(store, 0, id, &value)`.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
const DISPATCH: u32 = 0xC00C_C4F0;
/// VERIFIED (disassembly of `0xC011EC2C`): `[[0xC0574428]]` is the sound registry, its directory
/// at `+0x848`; the directory's sorted 16-byte entries `(type, id, _, uid)` run from `+0xC` to
/// `+0x10` (binary search `0xC006A7B0`). Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const REGISTRY_GLOBAL: u32 = 0xC057_4428;
/// VERIFIED (disassembly of `0xC0244520`): the registry's directory object.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const DIRECTORY: u32 = 0x848;
/// VERIFIED (binary search `0xC006A7B0`): first entry of the directory.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const DIR_BEGIN: u32 = 0xC;
/// VERIFIED (same search): end of the entries. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const DIR_END: u32 = 0x10;
/// VERIFIED (disassembly of `0xC0244520`): the unique id of a loaded sound.
/// Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const SOUND_UID: u32 = 0x6420;
/// VERIFIED (`docs/research/arm-edit-params.csv`): the program's piano type, the first word of the
/// directory key. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const EDIT_PIANO_TYPE: u32 = 0x153;
/// VERIFIED (same file): the program's piano id, the second word of the key. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const EDIT_PIANO_ID: u32 = 0x154;
/// VERIFIED (same file): `Edt_Pno_kEq`, the Timbre. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const EDIT_KEQ: u32 = 0x15C;
/// VERIFIED (same file): `Edt_Pno_kDynComp`. Checked by `the_firmware_picks_the_electric_family_for_a_bound_electric_piano`.
pub const EDIT_DYN_COMP: u32 = 0x15E;
/// Scratch page of this module (value word, then the lent entry). ASSUMED free: above the
/// firmware's RAM, next to the pages the other stand-ins use.
const SCRATCH: u32 = 0x9801_0000;
const ENTRY_AT: u32 = SCRATCH + 0x10;

fn in_heap(p: u32) -> bool {
    (0x9000_0000..0x9800_0000).contains(&p)
}

/// The value cell of edit `id` of a store (`[store + 0x14]`, table at `parent - 0x9C`).
pub fn value_cell(m: &mut Machine, store: u32, id: u32) -> Option<u32> {
    let parent = m.read32(store + 0x14);
    if !in_heap(parent) {
        return None;
    }
    let head = m.read32(parent - 0x9C);
    let table = if head == 0 { 0 } else { m.read32(head) };
    let array = if table == 0 {
        0
    } else {
        m.read32(table + 4 * id)
    };
    let cells = if array == 0 { 0 } else { m.read32(array) };
    (cells != 0).then_some(cells)
}

/// The first store of the `n`th piano layer client of the dispatcher (0 = layer A).
pub fn piano_store(m: &mut Machine, n: usize) -> Option<u32> {
    let g = m.read32(DISPATCHER_GLOBAL);
    if !in_heap(g) {
        return None;
    }
    let count = m.read32(g + 0x14C).min(64);
    let mut layers = Vec::with_capacity(4);
    for i in 0..count {
        let l = m.read32(g + 0x150 + 4 * i).wrapping_sub(CLIENT_OFFSET);
        if in_heap(l) && m.read32(l) == PIANO_LAYER_VTABLE {
            layers.push(l);
        }
    }
    let layer = *layers.get(n)?;
    STORE_SCAN.step_by(4).find_map(|off| {
        let store = m.read32(layer + off);
        if !in_heap(store) {
            return None;
        }
        let vtable = m.read32(store);
        if vtable == 0 {
            return None;
        }
        STORE_SETTERS
            .contains(&m.read32(vtable.wrapping_add(0x20)))
            .then_some(store)
    })
}

/// Dispatches the stored Timbre and Dyn Comp of `layer` again, with `sound` (the bound sound
/// object) found under the layer's stored piano `(type, id)`. `false` when nothing was dispatched:
/// another OS version, no bound sound, or no such layer, value or directory.
pub fn redeliver(m: &mut Machine, layer: PianoLayer, sound: u32) -> Result<bool, String> {
    if m.layout.dir_lookup != Layout::V166.dir_lookup || !in_heap(sound) {
        return Ok(false);
    }
    let index = match layer {
        PianoLayer::A => 0,
        PianoLayer::B => 1,
    };
    let Some(store) = piano_store(m, index) else {
        return Ok(false);
    };
    let (Some(kind), Some(id), Some(keq), Some(comp)) = (
        value_cell(m, store, EDIT_PIANO_TYPE),
        value_cell(m, store, EDIT_PIANO_ID),
        value_cell(m, store, EDIT_KEQ),
        value_cell(m, store, EDIT_DYN_COMP),
    ) else {
        return Ok(false);
    };
    let registry = m.read32(REGISTRY_GLOBAL);
    let object = if in_heap(registry) {
        m.read32(registry)
    } else {
        0
    };
    let directory = if in_heap(object) {
        m.read32(object + DIRECTORY)
    } else {
        0
    };
    if !in_heap(directory) {
        return Ok(false);
    }
    m.bus.mem.map(SCRATCH, 0x1000);
    let (kind, id) = (m.read32(kind), m.read32(id));
    let (keq, comp) = (m.read32(keq), m.read32(comp));
    let uid = m.read32(sound + SOUND_UID);
    for (i, word) in [kind, id, 0, uid].into_iter().enumerate() {
        m.write32(ENTRY_AT + 4 * i as u32, word);
    }
    let saved = (
        m.read32(directory + DIR_BEGIN),
        m.read32(directory + DIR_END),
    );
    m.write32(directory + DIR_BEGIN, ENTRY_AT);
    m.write32(directory + DIR_END, ENTRY_AT + 16);
    // The dispatcher rounds Dyn Comp from Q16.16 (`tools/arm_piano_dyncomp.py`).
    let mut result = Ok(true);
    for (edit, value) in [(EDIT_KEQ, keq), (EDIT_DYN_COMP, comp << 16)] {
        m.write32(SCRATCH, value);
        let (_, stop) = m.call_preserving(DISPATCH, &[store, 0, edit, SCRATCH], CALL_BUDGET);
        if stop != Stop::Until {
            result = Err(format!("edit {edit:#x} dispatch did not return: {stop:?}"));
            break;
        }
    }
    m.write32(directory + DIR_BEGIN, saved.0);
    m.write32(directory + DIR_END, saved.1);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::{Arm0, ArmHost};

    /// Above the synthetic bind machine's manager, buffers and stack.
    const HEAP: u32 = 0x9010_0000;
    const G: u32 = HEAP + 0x100;
    const LAYER: u32 = HEAP + 0x1000;
    const STORE: u32 = HEAP + 0x8000;
    const PARENT: u32 = HEAP + 0x9000;
    const REG: u32 = HEAP + 0xA000;
    const DIR: u32 = HEAP + 0xB000;
    const SOUND: u32 = HEAP + 0xC000;
    const SEEN: u32 = HEAP + 0xF000;

    /// A machine whose "dispatch" copies the entry the directory shows it to `SEEN`.
    fn fixture() -> Machine {
        let mut m = Machine::new();
        m.layout = Layout::V166;
        m.bus.mem.map(HEAP, 0x1_0000);
        lay_out(&mut m);
        m
    }

    /// The dispatcher, one piano layer, the empty directory and the recording dispatch.
    fn lay_out(m: &mut Machine) {
        for base in [DISPATCHER_GLOBAL, REGISTRY_GLOBAL, DISPATCH, 0xC027_0000] {
            m.bus.mem.map(base & !0xFFF, 0x1000);
        }
        m.write32(DISPATCHER_GLOBAL, G);
        m.write32(G + 0x14C, 1);
        m.write32(G + 0x150, LAYER + CLIENT_OFFSET);
        m.write32(LAYER, PIANO_LAYER_VTABLE);
        m.write32(LAYER + 0x56C0, STORE);
        m.write32(STORE, HEAP + 0x8100);
        m.write32(HEAP + 0x8120, STORE_SETTERS[0]);
        m.write32(STORE + 0x14, PARENT);
        let (head, table) = (PARENT + 0x100, PARENT + 0x200);
        m.write32(PARENT - 0x9C, head);
        m.write32(head, table);
        let cells = [
            (EDIT_PIANO_TYPE, 2),
            (EDIT_PIANO_ID, 77),
            (EDIT_KEQ, 1),
            (EDIT_DYN_COMP, 3),
        ];
        for (i, (edit, value)) in cells.into_iter().enumerate() {
            let array = PARENT + 0x800 + 8 * i as u32;
            m.write32(table + 4 * edit, array);
            m.write32(array, array + 4);
            m.write32(array + 4, value);
        }
        m.write32(REGISTRY_GLOBAL, REG);
        m.write32(REG, REG + 0x10);
        m.write32(REG + 0x10 + DIRECTORY, DIR);
        m.write32(DIR + DIR_BEGIN, 0x1111);
        m.write32(DIR + DIR_END, 0x1111);
        m.write32(SOUND + SOUND_UID, 42);
        // Stores the value word of edit `r2` at `SEEN + 0x10 + 4 (r2 - 0x15C)`, then copies the
        // entry at the directory's begin to `SEEN`:
        // ldr r12, [r3]; sub r2, r2, #0x15C; ldr r1, =SEEN+0x10; str r12, [r1, r2, lsl #2];
        // ldr r12, =DIR; ldr r12, [r12, #0xC]; ldr r3, =SEEN; ldm r12, {r0-r2, r12};
        // stm r3, {r0-r2, r12}; bx lr
        let code = [
            0xE593_C000,
            0xE242_2F57,
            0xE59F_1018,
            0xE781_C102,
            0xE59F_C014,
            0xE59C_C00C,
            0xE59F_3010,
            0xE89C_1007,
            0xE883_1007,
            0xE12F_FF1E,
            SEEN + 0x10,
            DIR,
            SEEN,
        ];
        for (i, word) in code.into_iter().enumerate() {
            m.write32(DISPATCH + 4 * i as u32, word);
        }
    }

    #[test]
    fn the_dispatch_sees_the_bound_sound_under_the_program_piano_and_the_directory_returns() {
        let mut m = fixture();
        assert_eq!(redeliver(&mut m, PianoLayer::A, SOUND), Ok(true));
        let seen: Vec<u32> = (0..4).map(|i| m.read32(SEEN + 4 * i)).collect();
        assert_eq!(seen, [2, 77, 0, 42]);
        assert_eq!(m.read32(SEEN + 0x10), 1, "kEq as stored");
        assert_eq!(m.read32(SEEN + 0x18), 3 << 16, "Dyn Comp in Q16.16");
        assert_eq!(m.read32(DIR + DIR_BEGIN), 0x1111);
        assert_eq!(m.read32(DIR + DIR_END), 0x1111);
    }

    #[test]
    fn binding_a_piano_on_the_arm_host_redelivers_its_settings() {
        let mut m = crate::sound_bind::synthetic_machine();
        lay_out(&mut m);
        // select(core, ..): [core+4] = SOUND; return 0
        let select = m.layout.sound_select;
        let code = [0xE59F_1008, 0xE580_1004, 0xE3A0_0000, 0xE1A0_F00E, SOUND];
        for (i, word) in code.into_iter().enumerate() {
            m.write32(select + 4 * i as u32, word);
        }
        let mut arm = Arm0::from_booted(m, 0);
        let mut npno = vec![0u8; 0x60];
        npno[0x2C..0x30].copy_from_slice(b"CNSP");
        let report = arm
            .bind_piano(&npno, 1, PianoLayer::A, 0, false)
            .expect("bind");
        assert!(!report.contains("NOT redelivered"), "{report}");
        let m = &mut arm.machine;
        assert_eq!(m.read32(SEEN + 4), 77, "the lent entry");
        assert_eq!(m.read32(SEEN + 0x10), 1, "kEq");
        assert_eq!(m.read32(SEEN + 0x18), 3 << 16, "Dyn Comp");

        // No layer B client: the skip is said.
        let report = arm
            .bind_piano(&npno, 1, PianoLayer::B, 0, false)
            .expect("bind");
        assert!(report.contains("NOT redelivered"), "{report}");
    }

    #[test]
    fn nothing_is_dispatched_without_a_layer_a_sound_or_v166() {
        let mut m = fixture();
        assert_eq!(redeliver(&mut m, PianoLayer::B, SOUND), Ok(false));
        assert_eq!(redeliver(&mut m, PianoLayer::A, 0), Ok(false));
        m.layout.dir_lookup += 4;
        assert_eq!(redeliver(&mut m, PianoLayer::A, SOUND), Ok(false));
        assert_eq!(m.read32(SEEN + 4), 0);
    }
}
