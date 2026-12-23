//! Scheduled DSP writes for controlled offline probes (`lle_engine_run --dsp-message`, and the
//! golden harness through `NS4_LLE_DSP_MESSAGES`).
use crate::arm::{ArmHost, ArmTierStats};
use crate::tiers::ArmTier;
use nord_arm::machine::system::Message;
use nord_core::lle_io::telemetry::OLED_BYTES;
use nord_core::lle_io::PanelEvent;

/// Env var naming a file of `TICK:PATH:COMM:WORD:VALUE` lines (`#` starts a comment) that the
/// golden harness sends to the DSPs at those ARM ticks. Unset: nothing is injected.
pub const DSP_MESSAGES_ENV: &str = "NS4_LLE_DSP_MESSAGES";

/// Parses one `TICK:PATH:COMM:WORD:VALUE` (numbers decimal or `0x` hex).
pub fn parse_line(v: &str) -> Result<(u64, Message), String> {
    let f: Vec<&str> = v.split(':').collect();
    let bad = || format!("bad --dsp-message {v:?} (want TICK:PATH:COMM:WORD:VALUE)");
    let [tick, path, comm, word1, word2] = f.as_slice() else {
        return Err(bad());
    };
    let number = |s: &str| -> Result<u32, String> {
        match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            Some(hex) => u32::from_str_radix(hex, 16).map_err(|_| bad()),
            None => s.parse().map_err(|_| bad()),
        }
    };
    let message = Message {
        path: u8::try_from(number(path)?).map_err(|_| bad())?,
        comm: u8::try_from(number(comm)?).map_err(|_| bad())?,
        word1: number(word1)?,
        word2: number(word2)?,
        pc: 0,
        age: 0,
    };
    Ok((tick.parse().map_err(|_| bad())?, message))
}

/// Parses a whole message file; blank lines and `#` comments are skipped.
pub fn parse_file(text: &str) -> Result<Vec<(u64, Message)>, String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(parse_line)
        .collect()
}

/// Injects explicitly requested messages after the given number of ARM ticks.
///
/// This is a diagnostic intervention, not a model of firmware behavior. It keeps writes on the
/// normal ARM-to-DSP routing path so their effect can be compared with firmware-generated writes.
pub struct ScheduledMessagesArm {
    inner: Box<dyn ArmHost>,
    completed_ticks: u64,
    messages: Vec<(u64, Message)>,
    next: usize,
}

impl ScheduledMessagesArm {
    pub fn new(inner: Box<dyn ArmHost>, mut messages: Vec<(u64, Message)>) -> Self {
        messages.sort_by_key(|(tick, _)| *tick);
        Self {
            inner,
            completed_ticks: 0,
            messages,
            next: 0,
        }
    }
}

impl ArmHost for ScheduledMessagesArm {
    fn bind_piano(
        &mut self,
        npno: &[u8],
        entry: u32,
        layer: crate::sound_bind::PianoLayer,
        select_arg: u32,
        dsp_ready: bool,
    ) -> Result<String, String> {
        self.inner
            .bind_piano(npno, entry, layer, select_arg, dsp_ready)
    }
    fn tick(&mut self) -> Result<(), String> {
        self.inner.tick()?;
        self.completed_ticks = self.completed_ticks.saturating_add(1);
        Ok(())
    }

    fn take_messages(&mut self, out: &mut Vec<Message>) {
        self.inner.take_messages(out);
        while self.next < self.messages.len() && self.messages[self.next].0 <= self.completed_ticks
        {
            out.push(self.messages[self.next].1);
            self.next += 1;
        }
    }

    fn midi(&mut self, bytes: &[u8]) {
        self.inner.midi(bytes);
    }
    fn panel(&mut self, event: PanelEvent) -> bool {
        self.inner.panel(event)
    }
    fn oled(&self, out: &mut [[u8; OLED_BYTES]; 2]) -> bool {
        self.inner.oled(out)
    }
    fn state_hash(&self) -> u64 {
        self.inner.state_hash()
    }
    fn insns(&self) -> u64 {
        self.inner.insns()
    }
    fn set_tier(&mut self, tier: ArmTier) -> Result<(), String> {
        self.inner.set_tier(tier)
    }
    fn tier(&self) -> ArmTier {
        self.inner.tier()
    }
    fn tier_stats(&self) -> Option<ArmTierStats> {
        self.inner.tier_stats()
    }
    fn peek32(&mut self, addr: u32) -> Option<u32> {
        self.inner.peek32(addr)
    }
    fn feed_return(&mut self, chip: u32, core: u32, dm: u32, word: u32) -> bool {
        self.inner.feed_return(chip, core, dm, word)
    }
    fn call_count(&mut self, addr: u32, install: bool) -> Option<(u64, [u32; 4])> {
        self.inner.call_count(addr, install)
    }
    fn machine_dbg(&mut self) -> Option<&mut nord_arm::machine::Machine> {
        self.inner.machine_dbg()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::FakeArm;

    fn msg(value: u32) -> (u64, Message) {
        (
            2,
            Message {
                path: 1,
                comm: 4,
                word1: 0x9403e,
                word2: value,
                pc: 0,
                age: 0,
            },
        )
    }

    #[test]
    fn scheduled_messages_are_emitted_after_their_arm_tick_in_sorted_order() {
        let mut arm = ScheduledMessagesArm::new(
            Box::new(FakeArm::default()),
            vec![
                msg(2),
                (
                    1,
                    Message {
                        word2: 1,
                        ..msg(1).1
                    },
                ),
            ],
        );
        let mut out = Vec::new();
        arm.tick().unwrap();
        arm.take_messages(&mut out);
        assert_eq!(out.iter().map(|m| m.word2).collect::<Vec<_>>(), [1]);
        out.clear();
        arm.tick().unwrap();
        arm.take_messages(&mut out);
        assert_eq!(out.iter().map(|m| m.word2).collect::<Vec<_>>(), [2]);
    }

    /// A host with a display, to see that the wrapper does not hide it.
    struct Screen;

    impl ArmHost for Screen {
        fn tick(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn take_messages(&mut self, _out: &mut Vec<Message>) {}
        fn midi(&mut self, _bytes: &[u8]) {}
        fn bind_piano(
            &mut self,
            _npno: &[u8],
            _entry: u32,
            _layer: crate::sound_bind::PianoLayer,
            _select_arg: u32,
            _dsp_ready: bool,
        ) -> Result<String, String> {
            Err("no library".into())
        }
        fn oled(&self, out: &mut [[u8; OLED_BYTES]; 2]) -> bool {
            out[1][0] = 7;
            true
        }
    }

    #[test]
    fn the_wrapper_forwards_the_display_frames() {
        let arm = ScheduledMessagesArm::new(Box::new(Screen), Vec::new());
        let mut out = [[0; OLED_BYTES]; 2];
        assert!(arm.oled(&mut out));
        assert_eq!(out[1][0], 7);
    }

    #[test]
    fn a_message_file_parses_and_names_the_bad_line() {
        let got = parse_file("# c\n5:1:4:0xB2031:1 # flag\n\n").unwrap();
        assert_eq!((got[0].0, got[0].1.word1, got[0].1.word2), (5, 0xB2031, 1));
        assert!(parse_file("5:1:4:0xB2031")
            .unwrap_err()
            .contains("want TICK"));
    }
}
