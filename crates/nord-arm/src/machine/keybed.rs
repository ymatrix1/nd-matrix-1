//! The keybed as the firmware reads it (`ns4-lla2`, `docs/research/keybed-pru1.md`): PRU1 scans
//! an 8 line matrix behind the EMIFA CS3 port and copies it to ARM SRAM, and the ARM turns the
//! three contacts of each key into note events and velocities itself.
//!
//! The PRU1 program is the firmware's own, read from the booted machine's instruction RAM and run
//! by [`Pru`]; only what is outside the SoC is modelled: the contacts on the port and the
//! hardware event that paces the scan. Nothing from the image is in this crate (D20, D128).
//!
//! Opt-in ([`Machine::attach_keybed`]); without it the machine behaves as before.

use super::boot::TIMER_IRQ;
use super::Machine;
use crate::pru::{Memory, Pru};

/// VERIFIED: PRU1 data RAM, control register and instruction RAM as the ARM addresses them (the
/// PRUSS blocks of data sheet table 3-2), checked by `the_firmware_starts_pru1_as_the_model_reads_it`.
const PRU1_DATA: u32 = 0x01C3_2000;
const PRU1_CONTROL: u32 = 0x01C3_7800;
const PRU1_CODE: u32 = 0x01C3_C000;
/// VERIFIED: `ENABLE`, bit 1 of the control register (AM17x PRU core registers), checked by
/// `the_firmware_starts_pru1_as_the_model_reads_it`.
const CONTROL_ENABLE: u32 = 2;
/// VERIFIED: offset of the start countdown the ARM writes and PRU1 counts down once per full
/// scan (`the_firmware_starts_pru1_as_the_model_reads_it`).
const COUNTDOWN: u32 = 0x10;
/// Instruction RAM words of one PRU (4 KB, data sheet table 3-2).
const CODE_WORDS: u32 = 1024;
/// PRU local address map: own data RAM, then the interrupt controller.
const LOCAL_DATA_END: u32 = 0x2000;
const INTC: u32 = 0x4000;
const INTC_END: u32 = 0x6000;
/// `HIPIR1`, the highest pending event of host interrupt 1 (`r31` bit 31 of PRU1).
const HIPIR1: u32 = INTC + 0x904;
/// VERIFIED: system event the scan routine waits for (`the_firmware_starts_pru1_as_the_model_reads_it`
/// sees the firmware enable it). That its source is Timer0 at 96 kHz is ASSUMED: the firmware sets
/// that period up with no ARM interrupt, and 8 lines at 96 kHz give the 12 kHz at which the ARM
/// compares the matrix. A PRUSS event table or a scope would settle it.
const SCAN_EVENT: u32 = 3;
/// Scan events per 24 kHz timer interrupt (96 kHz, ASSUMED as above).
pub const EVENTS_PER_TICK: u32 = 4;
/// Port the program reads the rows from and writes the line select to.
const PORT: u32 = 0x6200_4000;
/// Bytes of one line's rows: four in a word and a fifth.
const ROW_BYTES: u32 = 5;
/// Instruction cap of one program slice (far above the program's longest path).
const SLICE: u32 = 20_000;

/// Keys a matrix can hold: 8 select lines by 11 groups.
pub const KEYS: u8 = 88;
/// VERIFIED (73 key board, the harness strap): the matrix position of MIDI note `n` is `n - 21`,
/// notes 28 to 100, from `a_pressed_key_is_sent_as_its_note_and_released`. Other boards
/// (the strap byte) are not run.
const NOTE_OFFSET: u8 = 21;
const NOTES_73: std::ops::RangeInclusive<u8> = 28..=100;

/// The matrix position of a MIDI note on the 73 key board.
pub fn key_of_note(note: u8) -> Option<u8> {
    NOTES_73.contains(&note).then(|| note - NOTE_OFFSET)
}

/// EMPIRICAL: `(ticks between contacts, velocity)` the firmware sends as MIDI out for a key closed
/// at that speed, both transits equal, default keyboard curve (an erased program memory), 73 key
/// board, OS v1.66; 37 points, the velocities between them interpolated
/// (`docs/research/keybed-pru1.md` s4). `the_strike_of_a_velocity_is_sent_as_that_velocity` checks
/// five of them on v1.66 and v1.68 to within 2.
const VELOCITY_POINTS: [(u16, u8); 33] = [
    (24, 127),
    (26, 125),
    (28, 122),
    (30, 119),
    (32, 116),
    (36, 110),
    (40, 105),
    (44, 101),
    (48, 97),
    (56, 91),
    (64, 85),
    (72, 80),
    (80, 76),
    (88, 72),
    (96, 69),
    (112, 62),
    (128, 57),
    (144, 53),
    (160, 49),
    (176, 45),
    (192, 42),
    (224, 37),
    (256, 32),
    (288, 28),
    (320, 24),
    (352, 21),
    (384, 18),
    (448, 13),
    (512, 8),
    (576, 4),
    (608, 3),
    (624, 2),
    (640, 1),
];
/// ASSUMED: ticks between contacts of a release. The host's release velocity is not mapped: the
/// firmware's release law is not measured.
const RELEASE_TRANSIT: u16 = 96;

/// Ticks between contacts for a note-on `velocity` (1 to 127).
pub fn transit_for_velocity(velocity: u8) -> u16 {
    let v = velocity.clamp(1, 127);
    let at = VELOCITY_POINTS.iter().position(|p| p.1 <= v);
    let Some(i) = at.filter(|i| *i > 0) else {
        return VELOCITY_POINTS[0].0;
    };
    let ((t0, v0), (t1, v1)) = (VELOCITY_POINTS[i - 1], VELOCITY_POINTS[i]);
    let span = u16::from(v0 - v1);
    t0 + ((t1 - t0) * u16::from(v0 - v) + span / 2) / span
}

/// A key moving between open and closed, one contact at a time.
#[derive(Clone, Copy, Default)]
struct Stroke {
    closing: bool,
    /// Contact changes still to make.
    left: u8,
    transit: u16,
    wait: u16,
}

/// The contacts and the running PRU1.
#[derive(Clone)]
pub struct Keybed {
    /// Closed contacts per select line, one bit per row input (40 rows).
    rows: [u64; 8],
    /// Last value the program wrote to the port (one-hot line select).
    select: u8,
    pru: Option<Pru>,
    strokes: [Stroke; KEYS as usize],
    /// Scan events served.
    pub events: u64,
    /// First error of the program; the scan stops there.
    pub error: Option<String>,
}

/// Row bit of contact 0 of `group`: five 3-bit groups in each 16 bit half, the eleventh in the
/// fifth byte. VERIFIED by `a_key_reaches_the_arm_buffer_at_its_word_and_group`.
fn group_shift(group: u8) -> u32 {
    match group {
        0..=4 => 3 * u32::from(group),
        5..=9 => 16 + 3 * u32::from(group - 5),
        _ => 32,
    }
}

impl Default for Keybed {
    fn default() -> Self {
        Self {
            rows: [0; 8],
            select: 0,
            pru: None,
            strokes: [Stroke::default(); KEYS as usize],
            events: 0,
            error: None,
        }
    }
}

impl Keybed {
    /// Closes the contacts of `key` one after the other as a press at `velocity` does.
    pub fn press(&mut self, key: u8, velocity: u8) {
        self.stroke(key, true, transit_for_velocity(velocity));
    }

    /// Opens them again, last closed first.
    pub fn release(&mut self, key: u8) {
        self.stroke(key, false, RELEASE_TRANSIT);
    }

    /// Three contact changes `transit` ticks apart, the first at the next tick. It replaces a
    /// stroke in progress on the key.
    fn stroke(&mut self, key: u8, closing: bool, transit: u16) {
        if let Some(s) = self.strokes.get_mut(usize::from(key)) {
            *s = Stroke {
                closing,
                left: 3,
                transit,
                wait: 0,
            };
        }
    }

    /// One 24 kHz tick of the strokes in progress.
    fn move_keys(&mut self) {
        for key in 0..KEYS {
            let s = &mut self.strokes[usize::from(key)];
            if s.left == 0 {
                continue;
            }
            if s.wait > 0 {
                s.wait -= 1;
                continue;
            }
            let closed = if s.closing { 4 - s.left } else { s.left - 1 };
            s.left -= 1;
            s.wait = s.transit.saturating_sub(1);
            self.set_contacts(key, (1 << closed) - 1);
        }
    }

    /// The three contacts of matrix position `key` (`8 * group + line`), bit 0 the first.
    pub fn set_contacts(&mut self, key: u8, contacts: u8) {
        if key >= KEYS {
            return;
        }
        let shift = group_shift(key / 8);
        let line = &mut self.rows[usize::from(key % 8)];
        *line = *line & !(7 << shift) | u64::from(contacts & 7) << shift;
    }

    /// Row byte `index` of the selected lines.
    fn row(&self, index: u32) -> u8 {
        (0..8)
            .filter(|l| self.select >> l & 1 == 1)
            .fold(0, |acc, l| acc | (self.rows[l] >> (8 * index)) as u8)
    }
}

/// What the program sees.
struct Bus<'a> {
    machine: &'a mut Machine,
    keybed: &'a mut Keybed,
    pending: u32,
}

impl Memory for Bus<'_> {
    fn load(&mut self, a: u32) -> Option<u8> {
        Some(match a {
            0..LOCAL_DATA_END => self.machine.bus.mem.read8(PRU1_DATA + a),
            INTC..INTC_END => match a.wrapping_sub(HIPIR1) {
                i @ 0..4 => (self.pending >> (8 * i)) as u8,
                _ => 0,
            },
            a if a.wrapping_sub(PORT) < ROW_BYTES => self.keybed.row(a - PORT),
            a => self.machine.bus.mem.read8(a),
        })
    }

    fn store(&mut self, a: u32, b: u8) -> bool {
        match a {
            0..LOCAL_DATA_END => self.machine.bus.mem.write8(PRU1_DATA + a, b),
            INTC..INTC_END => {}
            PORT => self.keybed.select = b,
            a => self.machine.bus.mem.write8(a, b),
        }
        true
    }
}

/// `true` at a `qbbc` on `r31` bit 31: the program waits for an event there.
fn is_wait(pru: &Pru) -> bool {
    // format: top = 110, bit test "clear" (bits 28..27 = 01), register operand r31, bit 31
    pru.insn().is_some_and(|i| {
        i >> 29 == 6 && i >> 27 & 3 == 1 && (i >> 8) & 31 == 31 && (i >> 16) & 0xFF == 31
    })
}

/// Runs to the next wait; `false` when none is reached within [`SLICE`] instructions.
fn run_to_wait(pru: &mut Pru, bus: &mut Bus<'_>) -> Result<bool, String> {
    for _ in 0..SLICE {
        if is_wait(pru) {
            return Ok(true);
        }
        pru.step(bus)?;
    }
    Ok(false)
}

impl Machine {
    /// Attach the keybed: PRU1 runs the firmware's program from here on, paced by the timer
    /// interrupt. Attach before the boot, so the program answers the firmware's start wait in
    /// place of the poll breaker (`poll.rs`).
    pub fn attach_keybed(&mut self) {
        let allow = std::mem::take(&mut self.bus.poll.allow);
        self.bus.poll.set_allow(
            allow
                .into_iter()
                .filter(|e| e.lo != PRU1_DATA + COUNTDOWN)
                .collect(),
        );
        self.keybed = Some(Box::default());
    }

    /// Plays a MIDI note message of channel 1 as a key stroke. `false` (nothing done) without a
    /// keybed, for another message or channel, and for a note the board has no key for.
    pub fn keybed_midi(&mut self, message: &[u8]) -> bool {
        let Some(keybed) = &mut self.keybed else {
            return false;
        };
        let &[status @ (0x80 | 0x90), note, velocity] = message else {
            return false;
        };
        let Some(key) = key_of_note(note) else {
            return false;
        };
        if status == 0x90 && velocity != 0 {
            keybed.press(key, velocity);
        } else {
            keybed.release(key);
        }
        true
    }

    /// Serve `n` scan events. The program starts at the first call that finds PRU1 enabled with a
    /// countdown to run.
    pub(crate) fn keybed_elapse(&mut self, n: u32) {
        let Some(mut keybed) = self.keybed.take() else {
            return;
        };
        if keybed.error.is_none() {
            if let Err(e) = self.run_scan(&mut keybed, n) {
                keybed.error = Some(e);
            }
        }
        self.keybed = Some(keybed);
    }

    pub(super) fn keybed_tick(&mut self, irq: u32) {
        if irq != TIMER_IRQ {
            return;
        }
        if let Some(k) = &mut self.keybed {
            k.move_keys();
            self.keybed_elapse(EVENTS_PER_TICK);
        }
    }

    fn run_scan(&mut self, keybed: &mut Keybed, n: u32) -> Result<(), String> {
        let mem = &mut self.bus.mem;
        if keybed.pru.is_none() {
            if mem.read32(PRU1_CONTROL) & CONTROL_ENABLE == 0
                || mem.read8(PRU1_DATA + COUNTDOWN) == 0
            {
                return Ok(());
            }
            let code = (0..CODE_WORDS)
                .map(|i| mem.read32(PRU1_CODE + 4 * i))
                .collect();
            let mut pru = Pru::new(code);
            // the constant table entries the scan uses: C0 = INTC, C3 = own data RAM
            pru.constants[0] = INTC;
            let mut bus = Bus {
                machine: self,
                keybed,
                pending: SCAN_EVENT,
            };
            if !run_to_wait(&mut pru, &mut bus)? {
                return Err("PRU1: no event wait after the start".into());
            }
            bus.keybed.pru = Some(pru);
        }
        let Some(mut pru) = keybed.pru.take() else {
            return Ok(());
        };
        let mut bus = Bus {
            machine: self,
            keybed,
            pending: SCAN_EVENT,
        };
        let mut served = Ok(());
        for _ in 0..n {
            pru.events = 1 << 31;
            served = pru.step(&mut bus);
            pru.events = 0;
            served = served.and_then(|()| run_to_wait(&mut pru, &mut bus).map(drop));
            if served.is_err() {
                break;
            }
            bus.keybed.events += 1;
        }
        keybed.pru = Some(pru);
        served
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocities_map_to_transits_between_the_measured_points() {
        assert_eq!(transit_for_velocity(127), 24);
        assert_eq!(transit_for_velocity(97), 48);
        assert_eq!(transit_for_velocity(1), 640);
        assert_eq!(transit_for_velocity(0), 640);
        assert!((1..127).all(|v| transit_for_velocity(v) >= transit_for_velocity(v + 1)));
    }
}

#[cfg(test)]
#[path = "keybed_tests.rs"]
mod checks;
