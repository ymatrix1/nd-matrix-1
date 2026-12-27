//! The two OLEDs of a booted ARM0: a mirror of the firmware's own frame buffers
//! (bean `ns4-lle6`, `docs/specs/lle-io.md`). Opt-in: [`install`] before the boot (the `setup`
//! argument of [`crate::arm::Arm0::boot_with`]). Nothing firmware-derived is stored here: the
//! pixels are read from the running machine.
//!
//! A probe on the entry of the flush routine records the display objects (it runs the
//! instruction unchanged); [`DisplayMirror::refresh`] then copies each object's frame buffer.
//! The copy is taken between ticks, so it can show a half drawn frame: the glass gets the buffer
//! only at the flush (ASSUMED to be rare enough for a 30 Hz panel; no capture of the controller
//! bytes exists here, the CS2 data writes are only counted by `nord-arm`).
//! Checked by `tests/panel_display_fw.rs`.

use nord_arm::machine::{Hook, Machine};
use nord_core::lle_io::telemetry::OLED_BYTES;

/// VERIFIED: entry of the flush routine `(display)` in OS v1.66 and v1.68
/// (`docs/research/arm-oled-render.md` s2.3, `docs/research/data/arm-addr-v166-v168.csv`).
/// Check: `the_firmware_draws_the_home_screen_and_buttons_change_it`.
/// Entry word (v1.66): `the_routines_the_host_calls_or_hooks_are_function_entries`.
const FLUSH: [(u32, u32); 2] = [(166, 0xC007_6924), (168, 0xC007_6978)];
/// VERIFIED (`docs/research/arm-oled-render.md` s2.2, read after the boot): display object
/// `+0` transport, `+4` width, `+8` height, `+0x18` frame buffer; transport `+0x1C` latch mask,
/// `0x04` for display 0 and `0x20` for display 1.
/// Check: `the_firmware_draws_the_home_screen_and_buttons_change_it`.
const WIDTH_AT: u32 = 4;
const HEIGHT_AT: u32 = 8;
const BUFFER_AT: u32 = 0x18;
const MASK_AT: u32 = 0x1C;
const MASKS: [u32; 2] = [0x04, 0x20];
/// ASSUMED: engine ticks between two copies (24 kHz ticks, about 30 copies a second).
pub const REFRESH_TICKS: u32 = 800;

/// Flush entry of the OS the machine runs; `None` for an OS with no checked address.
pub fn flush_address(m: &Machine) -> Option<u32> {
    FLUSH
        .iter()
        .find(|(v, _)| *v == m.layout.version)
        .map(|(_, a)| *a)
}

/// Records the display objects from now on. `false` (nothing installed) for an unknown OS or a
/// flush address that already has another hook.
pub fn install(m: &mut Machine) -> bool {
    match flush_address(m) {
        Some(a) if m.hook_at(a).is_none() => {
            m.add_hook(a, Hook::CaptureCall);
            true
        }
        _ => false,
    }
}

/// The last copy of both frame buffers.
pub struct DisplayMirror {
    flush: u32,
    objects: [Option<u32>; 2],
    frames: [[u8; OLED_BYTES]; 2],
    wait: u32,
}

impl DisplayMirror {
    /// The mirror of a machine [`install`] ran on, `None` otherwise.
    pub fn attach(m: &Machine) -> Option<Box<Self>> {
        let flush = flush_address(m)?;
        matches!(m.hook_at(flush), Some(Hook::CaptureCall)).then(|| {
            Box::new(Self {
                flush,
                objects: [None; 2],
                frames: [[0; OLED_BYTES]; 2],
                wait: 0,
            })
        })
    }

    /// One engine tick: copies every [`REFRESH_TICKS`].
    pub fn tick(&mut self, m: &mut Machine) {
        if self.wait == 0 {
            self.wait = REFRESH_TICKS;
            self.refresh(m);
        }
        self.wait -= 1;
    }

    /// Takes the display objects seen by the probe and copies their frame buffers.
    pub fn refresh(&mut self, m: &mut Machine) {
        // taking the rows keeps the probe below its capture cap
        let rows = m.call_captures.remove(&self.flush).unwrap_or_default();
        for [object, ..] in rows {
            if self.objects.contains(&Some(object)) {
                continue;
            }
            if let Some(i) = display_index(m, object) {
                self.objects[i] = Some(object);
            }
        }
        for (object, frame) in self.objects.iter().zip(&mut self.frames) {
            let Some(object) = *object else { continue };
            let buffer = m.read32(object + BUFFER_AT);
            if !in_ram(m, buffer, OLED_BYTES as u32) {
                continue;
            }
            for (i, bytes) in frame.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                bytes.copy_from_slice(&m.read32(buffer + 4 * i as u32).to_le_bytes());
            }
        }
    }

    /// The copies, display 0 first (layout of `TelemetrySnapshot::oled`).
    pub fn frames(&self) -> &[[u8; OLED_BYTES]; 2] {
        &self.frames
    }
}

fn in_ram(m: &Machine, address: u32, len: u32) -> bool {
    address.is_multiple_of(4)
        && m.bus.mem.is_mapped(address)
        && m.bus.mem.is_mapped(address + len - 1)
}

/// 0 or 1 for a 128 x 64 display object, by the latch mask of its transport.
fn display_index(m: &mut Machine, object: u32) -> Option<usize> {
    if !in_ram(m, object, BUFFER_AT + 4) {
        return None;
    }
    if m.read32(object + WIDTH_AT) != 128 || m.read32(object + HEIGHT_AT) != 64 {
        return None;
    }
    let transport = m.read32(object);
    if !in_ram(m, transport, MASK_AT + 4) {
        return None;
    }
    let mask = m.read32(transport + MASK_AT) & 0xFF;
    MASKS.iter().position(|&x| x == mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u32 = 0xC000_0000;

    /// A machine whose flush is `bx lr`, with two synthetic display objects.
    fn machine() -> (Machine, [u32; 2]) {
        let mut m = Machine::new();
        m.bus.mem.map(BASE, 0x10_0000);
        let flush = flush_address(&m).expect("the default layout is known");
        m.write32(flush, 0xE12F_FF1E);
        let mut objects = [0; 2];
        for (i, o) in objects.iter_mut().enumerate() {
            *o = BASE + 0x1000 + 0x100 * i as u32;
            let transport = BASE + 0x2000 + 0x100 * i as u32;
            let buffer = BASE + 0x3000 + 0x400 * i as u32;
            for (at, v) in [(0, transport), (4, 128), (8, 64), (0x18, buffer)] {
                m.write32(*o + at, v);
            }
            m.write32(transport + 0x1C, MASKS[i]);
            m.write32(buffer, 0x0403_0201 + i as u32);
        }
        (m, objects)
    }

    #[test]
    fn the_flush_probe_finds_both_displays_and_copies_their_buffers() {
        let (mut m, objects) = machine();
        assert!(DisplayMirror::attach(&m).is_none(), "off without install");
        assert!(install(&mut m));
        assert!(!install(&mut m), "never replaces a hook");
        let mut d = DisplayMirror::attach(&m).unwrap();
        let flush = flush_address(&m).unwrap();
        // display 1 first: the index comes from the latch mask, not from the call order
        for o in [objects[1], objects[0], objects[1]] {
            m.call(flush, &[o], 16);
        }
        d.refresh(&mut m);
        assert_eq!(d.frames()[0][..5], [1, 2, 3, 4, 0]);
        assert_eq!(d.frames()[1][..5], [2, 2, 3, 4, 0]);
        assert!(!m.call_captures.contains_key(&flush));
        // later draws show without a new flush call
        m.write32(BASE + 0x3000, 9);
        d.wait = 0;
        d.tick(&mut m);
        assert_eq!(d.frames()[0][0], 9);
        assert_eq!(d.wait, REFRESH_TICKS - 1);
    }

    #[test]
    fn a_foreign_object_and_an_unknown_os_are_ignored() {
        let (mut m, objects) = machine();
        install(&mut m);
        let mut d = DisplayMirror::attach(&m).unwrap();
        m.write32(objects[0] + 4, 96);
        let flush = flush_address(&m).unwrap();
        m.call(flush, &[objects[0]], 16);
        m.call(flush, &[0xDEAD_0000], 16);
        d.refresh(&mut m);
        assert_eq!(d.frames()[0], [0; OLED_BYTES]);
        m.layout.version = 0;
        assert!(flush_address(&m).is_none() && !install(&mut m));
    }

    #[test]
    fn a_booted_arm_publishes_the_frames_in_the_telemetry_and_takes_keys() {
        use crate::arm::{Arm0, ArmHost};
        use crate::engine::LleEngine;
        use crate::engine::Precision;
        use nord_core::lle_io::telemetry::TelemetrySnapshot;
        use nord_core::lle_io::{LleTelemetry, PanelEvent};

        let key = PanelEvent::Key {
            id: 145,
            pressed: true,
        };
        let (mut m, objects) = machine();
        install(&mut m);
        let flush = flush_address(&m).unwrap();
        m.call(flush, &[objects[0]], 16);
        let mut arm = Arm0::from_booted(m, 0);
        assert!(arm.panel(key));
        let engine = LleEngine::new(arm, vec![], vec![], Precision::Exact).unwrap();
        let mut t = TelemetrySnapshot::default();
        engine.fill_telemetry(&mut t);
        assert_eq!(t.oled[0][..4], [1, 2, 3, 4]);
        // without `install` the frames stay dark
        let dark = Arm0::from_booted(machine().0, 0);
        assert!(!dark.oled(&mut t.oled));
    }
}
