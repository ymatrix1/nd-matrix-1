//! The body of the CPAL output callback, free of `cpal` types so it can be tested and metered.
//!
//! Per callback: drain the command queue, render every frame, publish telemetry, then record the
//! timings and the output level in the [`AudioMeter`]. No allocation, lock or I/O here
//! (`.agents/rules/dsp-and-realtime.md`); `Instant::now` is a clock read, not a syscall that blocks.

use super::garbage::{Bin, Garbage};
use super::meter::{AudioMeter, BlockSample, BlockStats};
use super::priority::boost_current_thread;
use super::{apply_audio_command, AudioCommand};
use crossbeam_channel::Receiver;
use nord_core::bench::STANDALONE_MASTER_VOL;
use nord_core::engine::Stage4Engine;
use nord_core::flush_denormals::FlushDenormals;
use nord_core::render_opts::FirmwareOptions;
use std::sync::Arc;
use std::time::Instant;

/// State the audio thread owns for the life of the stream.
pub struct AudioCallback {
    engine: Stage4Engine,
    rx: Receiver<AudioCommand>,
    channels: usize,
    master_vol: f32,
    meter: Arc<AudioMeter>,
    /// The first block raises the thread priority once (`priority.rs`).
    boosted: bool,
    /// `--no-thread-boost`: leave the thread as the driver made it (comparison runs).
    boost_enabled: bool,
    last_start: Option<Instant>,
    /// Where spent program boxes and replaced sound banks go instead of being freed here.
    bin: Bin,
    /// Switches to apply again once this many queued commands were taken (a rebuilt engine).
    restore: Option<(usize, FirmwareOptions)>,
    /// Where the engine's outgoing MIDI goes; `None` leaves it in the engine.
    #[cfg(feature = "app")]
    midi_out: Option<crossbeam_channel::Sender<nord_core::engine::MidiOut>>,
}

impl AudioCallback {
    pub fn new(
        engine: Stage4Engine,
        rx: Receiver<AudioCommand>,
        channels: usize,
        meter: Arc<AudioMeter>,
    ) -> Self {
        Self {
            engine,
            rx,
            channels: channels.max(1),
            master_vol: STANDALONE_MASTER_VOL,
            meter,
            boosted: false,
            boost_enabled: true,
            last_start: None,
            bin: Bin::inline(),
            restore: None,
            #[cfg(feature = "app")]
            midi_out: None,
        }
    }

    /// Readies a callback for a new stream: another thread (boost it again, no gap to the old
    /// stream's last block) and possibly another channel count. Engine and queue are kept.
    #[cfg(feature = "app")]
    pub fn restart(&mut self, channels: usize) {
        self.channels = channels.max(1);
        self.boosted = false;
        self.last_start = None;
    }

    #[cfg(all(test, feature = "app"))]
    pub(super) fn engine_mut(&mut self) -> &mut Stage4Engine {
        &mut self.engine
    }

    /// Routes values the callback would free to `bin` (a reaper thread), see `garbage.rs`.
    pub fn with_garbage(mut self, bin: Bin) -> Self {
        self.bin = bin;
        self
    }

    /// Applies the switches again after the given number of commands: those were queued before
    /// the engine was rebuilt and may hold older switches (`ControlLink::attach`).
    pub fn with_restore(mut self, restore: Option<(FirmwareOptions, usize)>) -> Self {
        self.restore = restore.map(|(opts, left)| (left, opts));
        self
    }

    fn apply_due_restore(&mut self) {
        if let Some((0, opts)) = self.restore {
            opts.apply_exact(&mut self.engine);
            self.restore = None;
        }
    }

    /// Sends the engine's outgoing MIDI to the MIDI-out thread.
    #[cfg(feature = "app")]
    pub fn with_midi_out(
        mut self,
        tx: Option<crossbeam_channel::Sender<nord_core::engine::MidiOut>>,
    ) -> Self {
        self.midi_out = tx;
        self
    }

    /// Switches the one-time thread boost off (`--no-thread-boost`).
    pub fn with_thread_boost(mut self, on: bool) -> Self {
        self.boost_enabled = on;
        self
    }

    /// Fills `data` (interleaved, `channels` wide) and records the block in the meter.
    /// `write` stores one stereo frame in the device sample format.
    pub fn run<S>(&mut self, data: &mut [S], write: fn(usize, f32, f32, &mut [S])) {
        // A release tail costs 16 ms per block without this (D441). The plugin gets it from
        // nih-plug; restored on return, the thread belongs to the driver.
        let _flush = FlushDenormals::enable();
        let start = Instant::now();
        let gap_ns = self
            .last_start
            .map_or(0, |p| start.duration_since(p).as_nanos() as u64);
        self.last_start = Some(start);
        if !self.boosted {
            self.boosted = true;
            if self.boost_enabled {
                self.meter.set_boost(boost_current_thread());
            }
        }
        // The one-time boost is not part of the first block's timing.
        let t0 = Instant::now();
        self.apply_due_restore();
        while let Ok(cmd) = self.rx.try_recv() {
            apply_realtime(cmd, &mut self.engine, &mut self.master_vol, &self.bin);
            if let Some((left, _)) = &mut self.restore {
                *left = left.saturating_sub(1);
            }
            self.apply_due_restore();
        }
        // GROUP / GLOBAL copies and the derived reverb routing: `render_frame` has no block start.
        self.engine.apply_fx_sharing();
        let t1 = Instant::now();
        let mut stats = BlockStats::default();
        let clamped_before = self.engine.master_bus.clamped_frames;
        let vol = self.master_vol;
        let channels = self.channels;
        // Blocks, so the FX racks can run on several cores when a pool is set (`NS4_FX_WORKERS`).
        self.engine
            .render_frames(data.len().div_ceil(channels), |i, [l, r, _, _]| {
                let (l, r) = (l * vol, r * vol);
                stats.push(l, r);
                let end = data.len().min((i + 1) * channels);
                write(channels, l, r, &mut data[i * channels..end]);
            });
        let t2 = Instant::now();
        self.engine.publish_telemetry();
        // Program Change in and Program Up / Down presses go to the UI thread (host-owned list).
        self.engine.forward_host_requests();
        #[cfg(feature = "app")]
        if let Some(tx) = &self.midi_out {
            super::midi_out::forward_midi_out(&mut self.engine, tx);
        }
        let t3 = Instant::now();
        let ns = |a: Instant, b: Instant| b.duration_since(a).as_nanos() as u64;
        self.meter.record(BlockSample {
            frames: (data.len() / self.channels) as u32,
            total_ns: ns(t0, t3),
            drain_ns: ns(t0, t1),
            publish_ns: ns(t2, t3),
            peak: stats.peak,
            over_0db: stats.over_0db,
            gap_ns,
            clamped: (self.engine.master_bus.clamped_frames - clamped_before) as u32,
        });
    }
}

/// Applies one command inside the audio callback. A control operation (allocating) that reached
/// this thread despite the control link is dropped and counted, never executed here.
pub fn apply_realtime(
    cmd: AudioCommand,
    engine: &mut Stage4Engine,
    master_vol: &mut f32,
    bin: &Bin,
) {
    match cmd {
        AudioCommand::Program(e) if e.is_control_op() => {
            engine.note_retire_overflow();
            std::mem::forget(e);
        }
        // The spent box / replaced bank is freed by the reaper, not here.
        AudioCommand::LoadProgram(prog) => {
            engine.apply_program(&prog);
            // A program starts without GROUP / GLOBAL (the panel clears its flags too), unless
            // `--program-fx-global` has just set its stored GLOBAL flags.
            if !engine.program_fx_global {
                engine.fx_sharing = nord_core::engine::FxSharing::default();
            }
            bin.put(Garbage::Program(prog));
        }
        AudioCommand::LoadPianoSound { slot_b, sound } => {
            let layer = if slot_b {
                &mut engine.piano_b
            } else {
                &mut engine.piano_a
            };
            bin.put(Garbage::Piano(layer.replace_sound(sound)));
        }
        AudioCommand::LoadSynthSample { layer_idx, sound } => {
            let layer = match layer_idx {
                0 => &mut engine.synth_a,
                1 => &mut engine.synth_b,
                2 => &mut engine.synth_c,
                _ => return,
            };
            bin.put(Garbage::Synth(layer.replace_sample(sound)));
        }
        other => apply_audio_command(other, engine, master_vol),
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::{render_frame_to_f32, render_frame_to_i16};
    use super::super::standalone_engine;
    use super::*;
    use nord_core::midi::MidiEvent;

    fn callback(channels: usize) -> (AudioCallback, crossbeam_channel::Sender<AudioCommand>) {
        let (tx, rx) = crossbeam_channel::bounded(16);
        let meter = Arc::new(AudioMeter::default());
        meter.set_sample_rate(48_000);
        (
            AudioCallback::new(standalone_engine(48_000.0), rx, channels, meter),
            tx,
        )
    }

    #[cfg(feature = "app")]
    #[test]
    fn a_block_sends_what_the_engine_queued() {
        let (mut cb, tx) = callback(2);
        let (out, messages) = super::super::midi_out::midi_out_queue();
        cb.engine.set_layer_extern(0, true);
        cb = cb.with_midi_out(Some(out));
        tx.send(AudioCommand::Midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 90,
        }))
        .unwrap();
        cb.run(&mut [0.0f32; 64], render_frame_to_f32);
        assert_eq!(messages.try_recv().map(|m| m.bytes()), Ok([0x9C, 60, 90]));
    }

    #[test]
    fn an_extern_layer_takes_its_octave_and_fader_from_the_panel() {
        use crate::audio::{SynthEdit, SynthParam, SynthTarget};
        use nord_core::engine::MidiOut;
        let (mut cb, tx) = callback(2);
        let (out, messages) = super::super::midi_out::midi_out_queue();
        cb = cb.with_midi_out(Some(out));
        cb.engine.extern_out.panel_octave = true;
        let extern_on = SynthEdit::Extern { layer: 0, on: true };
        let octave = SynthEdit::Param(SynthTarget::Layer(0), SynthParam::Octave(1));
        for edit in [extern_on, octave] {
            tx.send(AudioCommand::Synth(edit)).unwrap();
        }
        let mut data = [0.0f32; 64];
        cb.run(&mut data, render_frame_to_f32);
        cb.engine.handle_midi(nord_core::midi::MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 90,
        });
        tx.send(AudioCommand::SetSynthLevel(0.5)).unwrap();
        cb.run(&mut data, render_frame_to_f32);
        let sent: Vec<_> = messages.try_iter().collect();
        assert!(sent.contains(&MidiOut::note_on(12, 72, 90)), "{sent:?}");
        assert!(
            sent.contains(&MidiOut::control_change(12, 7, 64)),
            "{sent:?}"
        );
    }

    #[test]
    fn older_queued_switches_cannot_undo_the_restored_ones() {
        let spring = |cb: &AudioCallback| cb.engine.fx_chains[0].firmware_fx.spring_color;
        let older = FirmwareOptions::default();
        let newer = FirmwareOptions::legacy_all();
        let mut data = [0.0f32; 64];
        let (cb, tx) = callback(2);
        tx.send(AudioCommand::SetFirmwareOptions(older)).unwrap();
        let mut cb = cb.with_restore(Some((newer, 1)));
        cb.run(&mut data, render_frame_to_f32);
        assert!(!spring(&cb));

        // a switch sent after the rebuild is newer still and stays
        let (cb, tx) = callback(2);
        tx.send(AudioCommand::SetFirmwareOptions(older)).unwrap();
        tx.send(AudioCommand::SetFirmwareOptions(older)).unwrap();
        let mut cb = cb.with_restore(Some((newer, 1)));
        cb.run(&mut data, render_frame_to_f32);
        assert!(spring(&cb));
    }

    #[test]
    fn a_realtime_program_load_keeps_its_global_flags_under_the_switch() {
        let (mut cb, tx) = callback(2);
        cb.engine.set_program_fx_global(true);
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        prog.global.global_fx.reverb = true;
        tx.send(AudioCommand::LoadProgram(Box::new(prog))).unwrap();
        let mut data = [0.0f32; 256];
        cb.run(&mut data, render_frame_to_f32);
        assert!(cb.engine.fx_sharing.reverb_global.is_some());
    }

    #[test]
    fn a_group_copies_its_source_in_the_standalone_callback() {
        let (mut cb, tx) = callback(2);
        cb.engine.fx_chains[4].drive_amount = 0.7;
        cb.engine.fx_chains[5].drive_amount = 0.1;
        let sh = nord_core::engine::FxSharing {
            synth_group: Some(4),
            ..Default::default()
        };
        tx.send(AudioCommand::Fx(crate::audio::FxEdit::Sharing(sh)))
            .unwrap();
        let mut data = [0.0f32; 256];
        cb.run(&mut data, render_frame_to_f32);
        assert_eq!(cb.engine.fx_chains[5].drive_amount, 0.7);
    }

    #[test]
    fn a_callback_with_fx_workers_writes_the_same_samples() {
        let render = |workers: usize| {
            let (mut cb, tx) = callback(2);
            cb.engine
                .set_fx_pool(nord_core::fx_pool::FxPool::new(workers, || {}).map(Arc::new));
            tx.send(AudioCommand::Midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            }))
            .unwrap();
            let mut out = Vec::new();
            for _ in 0..8 {
                let mut data = [0.0f32; 512];
                cb.run(&mut data, render_frame_to_f32);
                out.extend(data.map(f32::to_bits));
            }
            assert_eq!(cb.engine.fx_workers(), workers);
            out
        };
        let one = render(0);
        assert!(one.iter().any(|&s| s != 0), "silent");
        assert!(render(3) == one);
    }

    #[test]
    fn a_callback_records_one_block_with_its_frame_count() {
        let (mut cb, _tx) = callback(2);
        let mut data = [0.0f32; 256];
        cb.run(&mut data, render_frame_to_f32);
        let s = cb.meter.snapshot();
        assert_eq!((s.blocks, s.frames), (1, 128));
        assert!(s.worst_ms > 0.0);
    }

    #[test]
    fn the_master_level_command_scales_the_output() {
        let render = |level: f32| {
            let (mut cb, tx) = callback(2);
            tx.send(AudioCommand::SetMasterVolume(level)).unwrap();
            tx.send(AudioCommand::Midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            }))
            .unwrap();
            let mut out = vec![0.0f32; 9_600];
            cb.run(&mut out, |_, l, r, frame| frame.copy_from_slice(&[l, r]));
            out.iter().fold(0.0f32, |top, x| top.max(x.abs()))
        };
        let (full, half) = (render(1.0), render(0.5));
        assert!(full > 0.0);
        assert!((half - 0.5 * full).abs() < 1.0e-6, "{half} vs {full}");
        assert_eq!(render(0.0), 0.0);
    }

    #[test]
    fn drained_midi_sounds_and_the_peak_is_metered() {
        let (mut cb, tx) = callback(2);
        let note = |n| {
            AudioCommand::Midi(MidiEvent::NoteOn {
                channel: 0,
                note: n,
                velocity: 120,
            })
        };
        for n in [48, 55, 60, 64, 67] {
            tx.send(note(n)).unwrap();
        }
        let mut data = [0i16; 2 * 4800];
        cb.run(&mut data, render_frame_to_i16);
        assert!(data.iter().any(|&s| s != 0), "the chord is audible");
        let s = cb.meter.snapshot();
        assert!(s.peak > 0.0 && s.peak.is_finite());
        assert!(s.worst_drain_ms > 0.0);
    }

    #[test]
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    fn the_callback_renders_with_denormals_flushed_and_restores_the_mode() {
        use std::hint::black_box;
        use std::sync::atomic::{AtomicBool, Ordering};
        static FLUSHED: AtomicBool = AtomicBool::new(false);
        fn product() -> f32 {
            black_box(f32::MIN_POSITIVE) * black_box(0.5)
        }
        fn probe(_: usize, _: f32, _: f32, _: &mut [f32]) {
            FLUSHED.store(product() == 0.0, Ordering::Relaxed);
        }
        let (mut cb, _tx) = callback(2);
        cb.run(&mut [0.0f32; 16], probe);
        assert!(FLUSHED.load(Ordering::Relaxed));
        assert!(
            product() > 0.0,
            "the mode of the driver's thread is restored"
        );
    }

    #[test]
    fn mono_and_multichannel_buffers_count_frames_not_samples() {
        let (mut cb, _tx) = callback(6);
        let mut data = [0.0f32; 6 * 64];
        cb.run(&mut data, render_frame_to_f32);
        assert_eq!(cb.meter.snapshot().frames, 64);
    }

    #[test]
    fn the_first_block_boosts_the_thread_once_and_the_opt_out_leaves_it_alone() {
        let (cb, _tx) = callback(2);
        let mut cb = cb.with_thread_boost(false);
        let mut data = [0.0f32; 256];
        cb.run(&mut data, render_frame_to_f32);
        assert_eq!(cb.meter.snapshot().boost, Default::default(), "opted out");
        // The boosted run happens on a scratch thread so the test thread keeps its priority.
        let boosted = std::thread::spawn(|| {
            let (mut cb, _tx) = callback(2);
            let mut data = [0.0f32; 256];
            cb.run(&mut data, render_frame_to_f32);
            cb.run(&mut data, render_frame_to_f32);
            cb.meter.snapshot().boost
        })
        .join()
        .unwrap();
        #[cfg(windows)]
        assert!(boosted.is_raised() && boosted.mmcss, "{boosted:?}");
        #[cfg(not(windows))]
        assert_eq!(boosted, Default::default());
    }

    #[test]
    #[cfg(feature = "app")]
    fn a_restarted_callback_takes_the_new_channel_count_and_has_no_gap() {
        let (cb, _tx) = callback(2);
        let mut cb = cb.with_thread_boost(false);
        cb.run(&mut [0.0f32; 256], render_frame_to_f32);
        cb.restart(4);
        cb.run(&mut [0.0f32; 256], render_frame_to_f32);
        let s = cb.meter.snapshot();
        assert_eq!((s.frames, s.worst_gap_ms), (64, 0.0));
    }

    #[test]
    fn the_gap_between_callbacks_is_metered_from_the_second_block() {
        let (mut cb, _tx) = callback(2);
        let mut data = [0.0f32; 256];
        cb.run(&mut data, render_frame_to_f32);
        assert_eq!(cb.meter.snapshot().worst_gap_ms, 0.0, "no gap on the first");
        std::thread::sleep(std::time::Duration::from_millis(8));
        cb.run(&mut data, render_frame_to_f32);
        let s = cb.meter.snapshot();
        assert!(s.worst_gap_ms >= 8.0, "{}", s.worst_gap_ms);
        assert_eq!(
            s.slow_gaps, 1,
            "128 frames = 2.7 ms period, 8 ms gap is slow"
        );
    }

    #[test]
    fn spent_program_boxes_and_sound_banks_go_to_the_bin_not_the_free_list() {
        let (bin, reaper) = super::super::garbage::channel();
        let mut engine = standalone_engine(48_000.0);
        let mut vol = 0.85;
        let load = AudioCommand::LoadProgram(Box::default());
        apply_realtime(load, &mut engine, &mut vol, &bin);
        let piano = AudioCommand::LoadPianoSound {
            slot_b: true,
            sound: None,
        };
        apply_realtime(piano, &mut engine, &mut vol, &bin);
        let synth = AudioCommand::LoadSynthSample {
            layer_idx: 2,
            sound: None,
        };
        apply_realtime(synth, &mut engine, &mut vol, &bin);
        let got: Vec<_> = reaper.try_iter().collect();
        assert_eq!(got.len(), 3);
        assert!(matches!(got[0], Garbage::Program(_)));
        assert!(matches!(got[1], Garbage::Piano(_)));
        assert!(matches!(got[2], Garbage::Synth(_)));
        // A bad layer index is ignored and queues nothing.
        let bad = AudioCommand::LoadSynthSample {
            layer_idx: 9,
            sound: None,
        };
        apply_realtime(bad, &mut engine, &mut vol, &bin);
        assert_eq!(reaper.try_iter().count(), 0);
    }
}
