//! The ARM0 side of the engine behind a trait, so the engine runs against the real firmware
//! machine ([`Arm0`]) or a scripted fake (unit tests, no firmware).

use crate::arm_faults::ArmFaults;
use crate::arm_tier;
use crate::display::DisplayMirror;
use crate::panel_analog;
use crate::panel_keys::PanelKeys;
use crate::panel_seq::PanelSeq;
use crate::sound_bind::PianoLayer;
use crate::tick_budget::TickBudget;
use crate::tiers::ArmTier;
use nord_arm::machine::idle::IdleStats;
use nord_arm::machine::sb::SbState;
use nord_arm::machine::system::Message;
use nord_arm::machine::{Machine, Stop};
use nord_core::lle_io::telemetry::OLED_BYTES;
use nord_core::lle_io::PanelEvent;

/// The budget [`Arm0`] starts with: [`TickBudget::Legacy`] until D268 is accepted. Switching the
/// default to [`TickBudget::Hardware`] changes the message timing of every golden digest in the
/// repository (`docs/research/arm-tick-budget.md` s5), so it is one line here and one decision.
pub const DEFAULT_TICK_BUDGET: TickBudget = TickBudget::Legacy;
/// ARM instructions per 24 kHz timer tick of [`DEFAULT_TICK_BUDGET`].
///
/// ASSUMED while the default is [`TickBudget::Legacy`] (the "1 ms" harness figure of
/// `tools/arm_steady.py`, 10.5 times the hardware ceiling); see [`crate::tick_budget`] for the
/// firmware-derived value and the evidence.
pub const TICK_INSNS: u64 = DEFAULT_TICK_BUDGET.insns();
/// ASSUMED: instruction budget of the boot to the main loop (`arm-lle-bench` uses 1.5 G; the OS
/// v1.66 boot needs about 232 M).
pub const BOOT_BUDGET: u64 = 1_500_000_000;
/// Free predecode page buffers (8 KiB each) an [`Arm0`] holds after the boot, so code first run
/// later does not allocate in [`crate::engine::LleEngine::process_block`].
///
/// ASSUMED: 64 is enough headroom. On OS v1.66 about 500 pages are decoded by the end of the
/// boot and one key adds 1 (`docs/research/lle-live-backend.md` s2); a longer session that runs
/// more than 64 new pages would allocate again, once per page.
pub const SPARE_CODE_PAGES: usize = 64;

/// Counters of the ARM tier (a measurement, never part of the digest), since the last
/// [`ArmHost::set_tier`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArmTierStats {
    pub tier: ArmTier,
    /// Native code is installed (`Native` requested, feature `sb-native`, host runs it); false on
    /// `Native` means the tier runs on tier 2.
    pub native_active: bool,
    pub built: u64,
    pub enters: u64,
    pub guest_in_traces: u64,
    pub guest_in_tier1: u64,
    pub guest_generic: u64,
    pub flushes: u64,
    pub dropped: u64,
    pub shadow_mismatches: u64,
    pub idle: IdleStats,
}

/// What the engine needs from ARM0.
pub trait ArmHost {
    /// Runs one timer tick of virtual time. An error is a CPU stop or a fatal failure the
    /// machine counted since the last tick (`arm_faults`).
    fn tick(&mut self) -> Result<(), String>;
    /// Appends the DSP messages completed since the last call to `out`.
    fn take_messages(&mut self, out: &mut Vec<Message>);
    /// Queues raw MIDI bytes on the ARM UART.
    fn midi(&mut self, bytes: &[u8]);
    /// Serves and selects a piano sound after firmware setup has completed.
    fn bind_piano(
        &mut self,
        _npno: &[u8],
        _entry: u32,
        _layer: PianoLayer,
        _select_arg: u32,
        _dsp_ready: bool,
    ) -> Result<String, String> {
        Err("this ARM host cannot bind piano sounds".into())
    }
    /// Applies a panel edit; `false` when it is not modelled.
    fn panel(&mut self, _e: PanelEvent) -> bool {
        false
    }
    /// Copies the two OLED frame buffers into `out`; `false` (and `out` untouched) for a host
    /// without displays or one booted without [`crate::display::install`].
    fn oled(&self, _out: &mut [[u8; OLED_BYTES]; 2]) -> bool {
        false
    }
    /// Hash of the architectural state (determinism checks); 0 for a double.
    fn state_hash(&self) -> u64 {
        0
    }
    /// Instructions retired so far (0 for a double).
    fn insns(&self) -> u64 {
        0
    }
    /// Switches the execution tier between ticks. The architectural state is untouched: every tier
    /// continues from exactly the state the previous one left. A host without tiers accepts only
    /// [`ArmTier::Baseline`].
    fn set_tier(&mut self, tier: ArmTier) -> Result<(), String> {
        match tier {
            ArmTier::Baseline => Ok(()),
            t => Err(format!("this ARM host has no tier {}", t.name())),
        }
    }
    /// The tier in use.
    fn tier(&self) -> ArmTier {
        ArmTier::Baseline
    }
    /// Counters of the tier, `None` for a host without any.
    fn tier_stats(&self) -> Option<ArmTierStats> {
        None
    }
    /// Reads one ARM word (RAM only, no side effect). `None` for a host without memory. A
    /// diagnostic aid (`lle_engine_run --arm-peek`), never used by the engine itself.
    fn peek32(&mut self, _addr: u32) -> Option<u32> {
        None
    }
    /// Sets one word of the DSP-to-ARM return shadow (`chip` = comm index, `core`, DM word), so a
    /// later SPI read answers it. `false` for a host without a return source (`return_feed.rs`).
    fn feed_return(&mut self, _chip: u32, _core: u32, _dm: u32, _word: u32) -> bool {
        false
    }
    /// Marks SY voices idle in the return source (`sy_voice_free.rs`); `false` for a host without
    /// one. It goes through [`ArmHost::machine_dbg`], which every wrapper forwards, so a wrapper
    /// cannot drop it.
    fn free_sy_voices(&mut self, bits: u64) -> bool {
        let Some(r) = self.machine_dbg().and_then(|m| m.dsp_return.as_mut()) else {
            return false;
        };
        r.sy_voices_freed(bits);
        true
    }
    /// Call counter at an ARM function entry (`Hook::Count`, behaviour unchanged): with `install`
    /// the hook is added; always returns `(calls so far, r0..r3 of the last call)`. `None` for a
    /// host without a machine. Diagnostic (`lle_engine_run --arm-count`).
    fn call_count(&mut self, _addr: u32, _install: bool) -> Option<(u64, [u32; 4])> {
        None
    }
    /// The machine behind the host, for diagnostics that need more than the calls above
    /// (`lle_engine_run --return-log`). `None` for a double.
    fn machine_dbg(&mut self) -> Option<&mut nord_arm::machine::Machine> {
        None
    }
}

impl<T: ArmHost + ?Sized> ArmHost for Box<T> {
    fn tick(&mut self) -> Result<(), String> {
        (**self).tick()
    }
    fn take_messages(&mut self, out: &mut Vec<Message>) {
        (**self).take_messages(out);
    }
    fn midi(&mut self, bytes: &[u8]) {
        (**self).midi(bytes);
    }
    fn bind_piano(
        &mut self,
        npno: &[u8],
        entry: u32,
        layer: PianoLayer,
        select_arg: u32,
        dsp_ready: bool,
    ) -> Result<String, String> {
        (**self).bind_piano(npno, entry, layer, select_arg, dsp_ready)
    }
    fn panel(&mut self, e: PanelEvent) -> bool {
        (**self).panel(e)
    }
    fn oled(&self, out: &mut [[u8; OLED_BYTES]; 2]) -> bool {
        (**self).oled(out)
    }
    fn state_hash(&self) -> u64 {
        (**self).state_hash()
    }
    fn insns(&self) -> u64 {
        (**self).insns()
    }
    fn set_tier(&mut self, tier: ArmTier) -> Result<(), String> {
        (**self).set_tier(tier)
    }
    fn tier(&self) -> ArmTier {
        (**self).tier()
    }
    fn tier_stats(&self) -> Option<ArmTierStats> {
        (**self).tier_stats()
    }
    fn peek32(&mut self, addr: u32) -> Option<u32> {
        (**self).peek32(addr)
    }
    fn feed_return(&mut self, chip: u32, core: u32, dm: u32, word: u32) -> bool {
        (**self).feed_return(chip, core, dm, word)
    }
    fn free_sy_voices(&mut self, bits: u64) -> bool {
        (**self).free_sy_voices(bits)
    }
    fn call_count(&mut self, addr: u32, install: bool) -> Option<(u64, [u32; 4])> {
        (**self).call_count(addr, install)
    }
    fn machine_dbg(&mut self) -> Option<&mut nord_arm::machine::Machine> {
        (**self).machine_dbg()
    }
}

/// The real ARM0: [`Machine`] with idle skipping and the native DSP return source.
pub struct Arm0 {
    pub machine: Machine,
    pub idle: IdleStats,
    pub tick_insns: u64,
    /// Instructions the boot executed (virtual).
    pub boot_insns: u64,
    /// The superblock state, used while `tier` is not `Baseline` (`arm_tier`).
    pub sb: SbState,
    tier: ArmTier,
    native_active: bool,
    /// Encoder turns waiting to be played into the key matrix (`ArmHost::panel`).
    panel: PanelSeq,
    /// Buttons waiting to be played into the key matrix.
    keys: PanelKeys,
    /// OLED mirror, when [`crate::display::install`] ran before the boot.
    display: Option<Box<DisplayMirror>>,
    /// The failure counters already reported (`arm_faults`).
    faults: ArmFaults,
    /// Counters of the tier periods that ended (a new `SbState` starts at zero).
    banked: ArmTierStats,
}

impl Arm0 {
    /// Boots `code` (`bank0_CODE.bin`) and `sram` (`bank0_SRAM.bin`) to the main loop; `eeprom`
    /// is the 256 KB I2C image (program store), blank when `None`. Installs the DSP return
    /// layers and the real timer (the `arm-lle-bench` sequence).
    pub fn boot(code: &[u8], sram: &[u8], eeprom: Option<&[u8]>) -> Result<Self, String> {
        Self::boot_with(code, sram, eeprom, |_| {})
    }

    /// [`Arm0::boot`] with `setup` run on the machine after the system is prepared and before the
    /// boot runs (attach a device the boot code probes, e.g. the sample flash). Independent of
    /// `NS4_LLE_BOOT_PORTS`: default callers never capture real-port writes during boot.
    pub fn boot_with(
        code: &[u8],
        sram: &[u8],
        eeprom: Option<&[u8]>,
        setup: impl FnOnce(&mut Machine),
    ) -> Result<Self, String> {
        Self::boot_with_options(code, sram, eeprom, false, setup)
    }

    /// [`Arm0::boot_with`] with explicit control over capturing real EMIFA DSP port writes
    /// during boot recall (`keep_boot_ports = true` enables `SysBus::capture_real_ports` before
    /// `boot_system`).
    pub fn boot_with_options(
        code: &[u8],
        sram: &[u8],
        eeprom: Option<&[u8]>,
        keep_boot_ports: bool,
        setup: impl FnOnce(&mut Machine),
    ) -> Result<Self, String> {
        Self::boot_with_budget(code, sram, eeprom, keep_boot_ports, BOOT_BUDGET, setup)
    }

    /// [`Arm0::boot_with_options`] with the boot's instruction budget given (`lle_engine_run
    /// --boot-budget`): the served library scan needs about 6.1 G instructions, more than
    /// [`BOOT_BUDGET`] (`docs/research/lle-flash-reads.md` s3b).
    pub fn boot_with_budget(
        code: &[u8],
        sram: &[u8],
        eeprom: Option<&[u8]>,
        keep_boot_ports: bool,
        budget: u64,
        setup: impl FnOnce(&mut Machine),
    ) -> Result<Self, String> {
        let mut m = Machine::new();
        m.prepare_system(code, sram)
            .map_err(|s| format!("ARM0 init array stopped: {}", m.stop_reason(s)))?;
        setup(&mut m);
        if let (Some(e), Some(i2c)) = (eeprom, m.bus.i2c.as_mut()) {
            i2c.load_image(e);
        }
        Self::boot_machine_with_budget(m, keep_boot_ports, budget)
    }

    /// Runs `boot_system` on a prepared [`Machine`] and optionally enables
    /// `SysBus::capture_real_ports` before boot so recalled DSP words stay in `SysBus::messages`.
    pub fn boot_machine_with_options(m: Machine, keep_boot_ports: bool) -> Result<Self, String> {
        Self::boot_machine_with_budget(m, keep_boot_ports, BOOT_BUDGET)
    }

    /// [`Arm0::boot_machine_with_options`] with the instruction budget of the boot given.
    pub fn boot_machine_with_budget(
        mut m: Machine,
        keep_boot_ports: bool,
        budget: u64,
    ) -> Result<Self, String> {
        if keep_boot_ports {
            m.bus.capture_real_ports();
        }
        let mut idle = IdleStats::default();
        let (n, _, stop) = m.boot_system(budget, &mut idle);
        if stop != Stop::Until && stop != Stop::StopPc {
            return Err(format!(
                "ARM0 boot ended with {stop:?} at pc {:#x} after {n} instructions",
                m.cpu.pc()
            ));
        }
        Ok(Self::from_booted(m, n))
    }

    /// Sets the instructions ARM0 runs per engine tick.
    pub fn set_tick_budget(&mut self, b: TickBudget) {
        self.tick_insns = b.insns();
    }

    /// Wraps a machine that already booted (also used by tests on tiny programs).
    pub fn from_booted(mut m: Machine, boot_insns: u64) -> Self {
        m.install_dsp_ports();
        if m.dsp_return.is_none() {
            // a `boot_with` setup may have installed it (with a flash) before the boot ran
            m.install_dsp_return();
        }
        m.enable_real_timer();
        m.code.reserve_spare(SPARE_CODE_PAGES);
        let mut display = DisplayMirror::attach(&m);
        if let Some(d) = &mut display {
            d.refresh(&mut m);
        }
        Self {
            faults: ArmFaults::after_boot(&m),
            machine: m,
            idle: IdleStats::default(),
            tick_insns: TICK_INSNS,
            boot_insns,
            sb: SbState::default(),
            tier: ArmTier::Baseline,
            native_active: false,
            panel: PanelSeq::default(),
            keys: PanelKeys::default(),
            display,
            banked: ArmTierStats::default(),
        }
    }
}

impl ArmHost for Arm0 {
    fn bind_piano(
        &mut self,
        npno: &[u8],
        entry: u32,
        layer: PianoLayer,
        select_arg: u32,
        dsp_ready: bool,
    ) -> Result<String, String> {
        let r = crate::sound_bind::bind_library_for_layer(
            &mut self.machine,
            npno,
            entry,
            0,
            layer,
            select_arg,
            dsp_ready,
        )?;
        // The program was recalled before the sound existed: hand the firmware the Timbre and
        // Dyn Comp settings again now that it does (`piano_redeliver`).
        let again = crate::piano_redeliver::redeliver(&mut self.machine, layer, r.bound)?;
        Ok(format!(
            "load status {}, select returns {:#x}, [core+4] = {:#010x}{}{}",
            r.load_status,
            r.select_result,
            r.bound,
            if r.bound == 0 { " (NOT bound)" } else { "" },
            if r.bound != 0 && !again {
                ", Timbre and Dyn Comp NOT redelivered"
            } else {
                ""
            }
        ))
    }
    fn tick(&mut self) -> Result<(), String> {
        if let Some(keys) = self.machine.bus.panel.as_mut() {
            self.panel.advance(keys);
            self.keys.advance(keys);
        }
        if let Some(d) = &mut self.display {
            d.tick(&mut self.machine);
        }
        let stop = match self.tier {
            ArmTier::Baseline => self.machine.run_tick_idle(self.tick_insns, &mut self.idle),
            ArmTier::Superblock | ArmTier::Native => arm_tier::tick(
                &mut self.machine,
                &mut self.sb,
                self.tick_insns,
                &mut self.idle,
            ),
        };
        match stop {
            Stop::Budget => {
                if let Some(e) = self.machine.keybed.as_ref().and_then(|k| k.error.as_ref()) {
                    return Err(format!("ARM0 keybed scan: {e}"));
                }
                if let Some(w) = self.faults.check(&self.machine)? {
                    eprintln!("{w}");
                }
                Ok(())
            }
            s => Err(format!(
                "ARM0 stopped: {s:?} at pc {:#x}",
                self.machine.cpu.pc()
            )),
        }
    }

    /// Encoder turns (PIANO SELECT 7, Program 6, synth dials), played as the Gray sequence of
    /// the key matrix, one state per `DWELL_TICKS`, and the buttons of [`crate::panel_keys`].
    /// Analog inputs are those of [`crate::panel_analog`] (43 pots and the mod wheel).
    fn panel(&mut self, e: PanelEvent) -> bool {
        match e {
            PanelEvent::Encoder { index, delta } => self.panel.push(index, delta),
            PanelEvent::Key { id, pressed } => self.keys.set(id, pressed),
            PanelEvent::Analog { id, value } => panel_analog::set(&mut self.machine, id, value),
        }
    }

    fn oled(&self, out: &mut [[u8; OLED_BYTES]; 2]) -> bool {
        match &self.display {
            Some(d) => {
                *out = *d.frames();
                true
            }
            None => false,
        }
    }

    fn take_messages(&mut self, out: &mut Vec<Message>) {
        self.machine.drain_messages_into(out);
    }

    /// Notes go to the keybed when one is attached ([`Machine::attach_keybed`] in the boot
    /// setup); everything else goes to the MIDI input.
    fn midi(&mut self, bytes: &[u8]) {
        if !self.machine.keybed_midi(bytes) {
            self.machine.send_midi(bytes);
        }
    }

    fn peek32(&mut self, addr: u32) -> Option<u32> {
        Some(self.machine.read32(addr))
    }

    fn machine_dbg(&mut self) -> Option<&mut nord_arm::machine::Machine> {
        Some(&mut self.machine)
    }

    fn call_count(&mut self, addr: u32, install: bool) -> Option<(u64, [u32; 4])> {
        use nord_arm::machine::Hook;
        // `add_hook` replaces whatever is at `addr`; never displace a functional hook. The DSP
        // read hooks count their own entries; any other hook cannot be counted (`None`).
        match self.machine.hook_at(addr) {
            None if install => self.machine.add_hook(addr, Hook::Count),
            Some(Hook::Count | Hook::DspRead | Hook::DspReadWord) | None => {}
            Some(_) => return None,
        }
        Some(
            self.machine
                .hit_counts
                .get(&addr)
                .copied()
                .unwrap_or((0, [0; 4])),
        )
    }

    fn feed_return(&mut self, chip: u32, core: u32, dm: u32, word: u32) -> bool {
        match self.machine.dsp_return.as_mut() {
            Some(r) => {
                r.shadow.insert((chip, core, dm), word);
                true
            }
            None => false,
        }
    }

    fn state_hash(&self) -> u64 {
        self.machine.state_hash()
    }

    fn insns(&self) -> u64 {
        self.machine.cpu.insns
    }

    /// A new tier starts from an empty trace cache: the baseline ticks pop `Mem::stale_code`
    /// without recording it, so traces kept from before would be stale. The counters of the
    /// period that ends are kept ([`ArmHost::tier_stats`] sums all periods).
    fn set_tier(&mut self, tier: ArmTier) -> Result<(), String> {
        if tier == ArmTier::Native && !cfg!(feature = "sb-native") {
            return Err(
                "ARM tier `sb-native` needs a build with feature nord-lle/sb-native".into(),
            );
        }
        self.banked = self.counters();
        let (sb, native) = arm_tier::new_state(tier);
        self.sb = sb;
        // the next tier tick attaches a recording placeholder; the baseline needs none
        self.machine.sb = SbState::default();
        self.native_active = native;
        self.tier = tier;
        Ok(())
    }

    fn tier(&self) -> ArmTier {
        self.tier
    }

    fn tier_stats(&self) -> Option<ArmTierStats> {
        Some(self.counters())
    }
}

impl Arm0 {
    /// The banked counters plus those of the live `SbState`.
    fn counters(&self) -> ArmTierStats {
        let (s, b) = (&self.sb.stats, &self.banked);
        ArmTierStats {
            tier: self.tier,
            native_active: self.native_active,
            built: b.built + s.built,
            enters: b.enters + s.enters,
            guest_in_traces: b.guest_in_traces + s.guest_in_traces,
            guest_in_tier1: b.guest_in_tier1 + s.guest_in_tier1,
            guest_generic: b.guest_generic + s.guest_generic,
            flushes: b.flushes + s.flushes,
            dropped: b.dropped + s.dropped,
            shadow_mismatches: b.shadow_mismatches + s.shadow_mismatches,
            idle: self.idle,
        }
    }
}

pub use crate::fake_arm::FakeArm;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_reach_an_attached_keybed_and_the_rest_the_midi_input() {
        let mut m = Machine::new();
        m.attach_board();
        m.attach_keybed();
        let mut arm = Arm0::from_booted(m, 0);
        arm.midi(&[0x90, 61, 100]);
        arm.midi(&[0xB0, 64, 127]);
        let queued = arm.machine.bus.uart2.as_ref().map(|u| u.queue.len());
        assert_eq!(queued, Some(3), "the controller only");
    }

    #[test]
    fn freed_sy_voices_reach_the_machine_through_every_wrapper() {
        use crate::keybed::{InputMode, PacedHost};
        use crate::load::BootLogArm;
        use crate::piano_bind_at::PianoBindAtArm;
        use crate::sample_bind_at::BindAtArm;
        use crate::scheduled::ScheduledMessagesArm;
        let arm = || Arm0::from_booted(Machine::new(), 0);
        let hosts: [Box<dyn ArmHost>; 6] = [
            Box::new(Box::new(arm())),
            Box::new(BindAtArm::new(arm(), Vec::new(), 0)),
            Box::new(PianoBindAtArm::new(Box::new(arm()), Vec::new(), 0)),
            Box::new(ScheduledMessagesArm::new(Box::new(arm()), Vec::new())),
            Box::new(PacedHost::new(arm(), InputMode::Instant)),
            Box::new(BootLogArm::new(arm(), Vec::new())),
        ];
        for (i, mut h) in hosts.into_iter().enumerate() {
            let model = |h: &mut Box<dyn ArmHost>| {
                h.machine_dbg()
                    .and_then(|m| m.dsp_return.as_mut())
                    .map(|r| &mut r.sy_idle)
                    .map(|v| *v)
            };
            h.machine_dbg()
                .unwrap()
                .dsp_return
                .as_mut()
                .unwrap()
                .sy_idle = 0;
            assert!(h.free_sy_voices(0b101), "host {i}");
            assert_eq!(model(&mut h), Some(0b101), "host {i}");
        }
    }

    #[test]
    fn freed_sy_voices_reach_the_return_model_of_the_machine() {
        let mut a = Arm0::from_booted(Machine::new(), 0);
        let model = |a: &Arm0| a.machine.dsp_return.as_ref().map(|r| r.sy_idle);
        a.machine.dsp_return.as_mut().unwrap().sy_idle = 0;
        assert!(a.free_sy_voices(0b101));
        assert_eq!(model(&a), Some(0b101));
        a.machine.dsp_return = None;
        assert!(!a.free_sy_voices(1));
    }

    #[test]
    fn the_call_counter_never_displaces_a_functional_hook() {
        let mut m = Machine::new();
        m.install_dsp_return();
        assert!(m.install_dsp_word_read(0xC000_0000));
        let mut a = Arm0::from_booted(m, 0);
        assert!(a.call_count(0xC000_0000, true).is_some());
        assert!(
            matches!(
                a.machine.hook_at(0xC000_0000),
                Some(nord_arm::machine::Hook::DspReadWord)
            ),
            "the word-read hook survives --arm-count on its own address"
        );
        a.machine
            .add_hook(0xC000_0200, nord_arm::machine::Hook::SkipInsn);
        assert!(
            a.call_count(0xC000_0200, true).is_none(),
            "a hook that cannot count is reported, not shown as 0 calls"
        );
        a.call_count(0xC000_0100, true);
        assert!(matches!(
            a.machine.hook_at(0xC000_0100),
            Some(nord_arm::machine::Hook::Count)
        ));
    }

    #[test]
    fn a_boxed_host_forwards_every_call() {
        let mut b: Box<dyn ArmHost> = Box::new(FakeArm::default());
        b.tick().unwrap();
        b.midi(&[1]);
        assert!(!b.panel(PanelEvent::Key {
            id: 1,
            pressed: true
        }));
        assert_eq!((b.insns(), b.state_hash()), (1, 0));
        let mut out = Vec::new();
        b.take_messages(&mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_default_budget_is_the_legacy_one_and_can_be_switched_to_the_hardware_figure() {
        assert_eq!(TICK_INSNS, 200_000);
        let mut a = Arm0::from_booted(Machine::new(), 0);
        assert_eq!(a.tick_insns, TICK_INSNS);
        a.set_tick_budget(TickBudget::Hardware);
        assert_eq!(a.tick_insns, 19_000);
        a.set_tick_budget(TickBudget::Insns(12_500));
        assert_eq!(a.tick_insns, 12_500);
    }

    #[test]
    fn the_boot_budget_is_a_parameter_and_an_exhausted_one_is_an_error() {
        // `b .` at the application thunk: the boot never reaches the main loop
        let spin = |m: &mut Machine| m.bus.mem.write32(m.layout.app_thunk, 0xEAFF_FFFE);
        let mut m = Machine::new();
        spin(&mut m);
        let e = Arm0::boot_machine_with_budget(m, false, 3_000_000)
            .err()
            .expect("a spinning boot runs out of budget");
        assert!(e.contains("Budget"), "{e}");
        // the default entry points keep the 1.5 G budget
        assert_eq!(BOOT_BUDGET, 1_500_000_000);
        let mut m = Machine::new();
        spin(&mut m);
        // an instruction that stops at once reports the stop, not the budget
        m.bus.mem.write32(m.layout.app_thunk, 0xE7F0_00F0);
        assert!(!Arm0::boot_machine_with_budget(m, false, 3_000_000)
            .err()
            .expect("an undefined instruction fails the boot")
            .contains("Budget"));
    }

    #[test]
    fn arm0_ticks_a_tiny_program_and_reports_a_stop() {
        // `b .` at 0xC0000000: a pure spin, the whole tick budget is skipped
        let mut m = Machine::new();
        m.bus.mem.write32(0xC000_0000, 0xEAFF_FFFE);
        m.cpu.r[15] = 0xC000_0000;
        let mut a = Arm0::from_booted(m, 0);
        a.tick_insns = 10_000;
        a.tick().unwrap();
        a.tick().unwrap();
        assert!(a.insns() >= 20_000);
        let mut out = Vec::new();
        a.take_messages(&mut out);
        assert!(out.is_empty());
        // an undefined instruction ends the run with a named fault
        let mut m = Machine::new();
        m.bus.mem.write32(0xC000_0000, 0xE7F0_00F0);
        m.cpu.r[15] = 0xC000_0000;
        let mut a = Arm0::from_booted(m, 0);
        assert!(a.tick().unwrap_err().contains("ARM0 stopped"));
    }
}
