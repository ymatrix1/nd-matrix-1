//! The CPAL output thread: opens the chosen device and rebuilds the stream when the device or the
//! buffer size changes, carrying the engine over (`handoff.rs`) whenever the sample rate allows.

use super::audio_devices::{
    pick_device_index, AudioDeviceChoice, AudioDeviceCtl, AudioDevicesWorker,
};
use super::buffer::{clamp_buffer, stream_config, with_buffer_fallback};
use super::buffer_ui::{BufferInUse, BufferView};
use super::callback::AudioCallback;
use super::control::ControlLink;
use super::frame::{render_frame_to_f32, render_frame_to_i16};
use super::garbage::Bin;
use super::handoff::{Handoff, Link, RECLAIM_TIMEOUT};
use super::io::fx_pool;
use super::meter::AudioMeter;
use super::{standalone_engine, AudioCommand};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, Sender};
use nord_core::engine::{MidiOut, TelemetryCell};
use std::sync::Arc;

struct Active {
    name: String,
    stream: cpal::Stream,
    link: Link,
}

/// State of the output thread.
pub(super) struct Output {
    pub rx: Receiver<AudioCommand>,
    pub control: Option<Arc<ControlLink>>,
    pub to_audio: Sender<AudioCommand>,
    pub telemetry: Arc<TelemetryCell>,
    pub meter: Arc<AudioMeter>,
    pub boost: bool,
    pub bin: Bin,
    pub worker: AudioDevicesWorker,
    /// Every callback sends the engine's outgoing MIDI here.
    pub midi_out: Option<Sender<MidiOut>>,
    choice: AudioDeviceChoice,
    buffer: BufferView,
    active: Option<Active>,
    /// The callback of a closed stream, waiting for the next one.
    idle: Option<Box<AudioCallback>>,
}

impl Output {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rx: Receiver<AudioCommand>,
        control: Option<Arc<ControlLink>>,
        to_audio: Sender<AudioCommand>,
        telemetry: Arc<TelemetryCell>,
        meter: Arc<AudioMeter>,
        buffer_frames: Option<u32>,
        boost: bool,
        worker: AudioDevicesWorker,
    ) -> Self {
        Self {
            rx,
            control,
            to_audio,
            telemetry,
            meter,
            boost,
            bin: super::garbage::spawn_reaper(),
            worker,
            midi_out: None,
            choice: AudioDeviceChoice::SystemDefault,
            buffer: BufferView {
                requested: buffer_frames,
                ..Default::default()
            },
            active: None,
            idle: None,
        }
    }

    /// Opens the device, then serves the GUI's requests until it goes away.
    pub fn run(mut self) {
        self.refresh(false);
        while let Ok(ctl) = self.worker.rx.recv() {
            let mut reopen = false;
            match ctl {
                AudioDeviceCtl::Rescan => {}
                AudioDeviceCtl::Select(c) => self.choice = c,
                AudioDeviceCtl::SetBuffer(frames) => {
                    reopen = frames != self.buffer.requested;
                    self.buffer.requested = frames;
                    self.buffer.note.clear();
                }
            }
            self.refresh(reopen);
        }
    }

    /// Closes the stream and keeps its callback in `self.idle`.
    fn close(&mut self) {
        // No callback reports a level from here on: a stream that died leaves its last one.
        self.meter.record_peak(0.0);
        let Some(active) = self.active.take() else {
            return;
        };
        let mut callback = active.link.reclaim(RECLAIM_TIMEOUT);
        // Stops a stream that CoreAudio would otherwise keep running (see `handoff.rs`).
        let _ = active.stream.pause();
        drop(active.stream);
        callback = callback.or_else(|| active.link.returned());
        if callback.is_none() {
            eprintln!("[Audio] The old stream kept the engine; the next one starts fresh");
        }
        self.idle = callback;
    }

    /// Re-reads the device list and (re)opens the chosen device. `reopen` rebuilds the stream
    /// even when the device is already open (a new buffer size).
    fn refresh(&mut self, reopen: bool) {
        let host = cpal::default_host();
        let devices_vec: Vec<cpal::Device> = host
            .output_devices()
            .map(|it| it.collect())
            .unwrap_or_default();
        let names: Vec<String> = devices_vec
            .iter()
            .map(|d| d.name().unwrap_or_else(|_| "Unnamed Output".to_string()))
            .collect();

        let picked: Option<(String, cpal::Device)> = match &self.choice {
            AudioDeviceChoice::SystemDefault => host.default_output_device().map(|d| {
                let n = d.name().unwrap_or_else(|_| "Default Output".to_string());
                (n, d)
            }),
            AudioDeviceChoice::Named(_) => pick_device_index(&names, &self.choice).and_then(|i| {
                devices_vec
                    .into_iter()
                    .nth(i)
                    .map(|d| (names[i].clone(), d))
            }),
        };

        let Some((target, device)) = picked else {
            self.close();
            let msg = "No matching audio output device found.".to_string();
            self.publish(names, None, msg);
            return;
        };

        let same_device = self.active.as_ref().is_some_and(|a| a.name == target);
        if same_device && !reopen {
            self.publish(names, Some(target), String::new());
            return;
        }

        let config = match device.default_output_config() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Failed to get output config for '{target}': {e}");
                if same_device {
                    // Keep the running stream: the new size applies at the next start.
                    self.defer(&msg);
                    self.publish(names, Some(target), String::new());
                } else {
                    self.close();
                    self.publish(names, None, msg);
                }
                return;
            }
        };

        let sample_rate = config.sample_rate().0;
        if same_device && sample_rate != self.meter.snapshot().sample_rate {
            // A new rate needs a new engine, which would drop the loaded program.
            self.defer("the device sample rate changed");
            self.publish(names, Some(target), String::new());
            return;
        }

        self.close();
        self.open(names, target, &device, config);
    }

    fn defer(&mut self, why: &str) {
        self.buffer.note = format!("The new buffer size applies at the next start: {why}.");
        eprintln!("[Audio] {}", self.buffer.note);
    }

    fn open(
        &mut self,
        names: Vec<String>,
        target: String,
        device: &cpal::Device,
        config: cpal::SupportedStreamConfig,
    ) {
        let sample_rate = config.sample_rate().0;
        let channels = config.channels() as usize;
        let supported = *config.buffer_size();
        let sample_format = config.sample_format();
        let base_config: cpal::StreamConfig = config.into();
        self.buffer.range = match supported {
            cpal::SupportedBufferSize::Range { min, max } => Some((min, max)),
            cpal::SupportedBufferSize::Unknown => None,
        };
        let requested = self.buffer.requested.map(|n| clamp_buffer(n, &supported));
        eprintln!(
            "[Audio] '{target}': {sample_rate} Hz, {channels} ch, {sample_format:?}, device buffer {}",
            match requested {
                Some(n) => format!("{n} frames"),
                None => format!("driver default (supported {supported:?})"),
            }
        );

        // An engine runs at one rate: another rate means a new engine.
        let kept = self
            .idle
            .take()
            .filter(|_| self.meter.snapshot().sample_rate == sample_rate);
        let mut callback = Some(match kept {
            Some(mut cb) => {
                cb.restart(channels);
                cb
            }
            None => self.new_callback(sample_rate, channels),
        });
        self.meter.set_sample_rate(sample_rate);
        self.meter.request_reset();

        let handoff = Handoff::new();
        let mut used = None;
        let build = |frames: Option<u32>| -> Result<cpal::Stream, String> {
            used = frames;
            let cb = callback
                .take()
                .or_else(|| handoff.returned())
                .ok_or("the engine was not returned")?;
            let mut holder = handoff.holder(cb);
            let err_fn = |err| eprintln!("[Audio] Stream error: {}", err);
            let cfg = stream_config(base_config.clone(), frames);
            match sample_format {
                cpal::SampleFormat::F32 => device.build_output_stream(
                    &cfg,
                    move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                        holder.run(data, render_frame_to_f32);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_output_stream(
                    &cfg,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        holder.run(data, render_frame_to_i16);
                    },
                    err_fn,
                    None,
                ),
                other => {
                    return Err(format!("unsupported sample format {other:?}"));
                }
            }
            .map_err(|e| e.to_string())
        };

        let built = with_buffer_fallback(requested, build);
        self.buffer.in_use = match (requested, used) {
            (Some(n), Some(_)) => BufferInUse::Fixed(n),
            (Some(n), None) => BufferInUse::Rejected(n),
            (None, _) => BufferInUse::Default,
        };
        match built {
            Ok(stream) => match stream.play() {
                Ok(()) => {
                    // A deferred change is applied by any stream opened since.
                    self.buffer.note.clear();
                    self.active = Some(Active {
                        name: target.clone(),
                        stream,
                        link: handoff.link(),
                    });
                    self.publish(names, Some(target), String::new());
                }
                Err(e) => {
                    drop(stream);
                    self.idle = handoff.returned();
                    let msg = format!("Playback failed on '{target}': {e}");
                    self.publish(names, None, msg);
                }
            },
            Err(e) => {
                self.idle = handoff.returned().or(callback);
                let msg = format!("Could not open '{target}': {e}");
                self.publish(names, None, msg);
            }
        }
    }

    fn new_callback(&self, sample_rate: u32, channels: usize) -> Box<AudioCallback> {
        let rate = sample_rate as f32;
        let mut engine = standalone_engine(rate);
        engine.attach_telemetry(Arc::clone(&self.telemetry));
        // Raised like the callback thread.
        engine.set_fx_pool(fx_pool(self.boost));
        // A rebuilt engine gets the switches directly, before its stream starts.
        let restore = self
            .control
            .as_ref()
            .and_then(|link| link.attach(rate, self.to_audio.clone(), &self.rx));
        if let Some((opts, _)) = restore {
            opts.apply_exact(&mut engine);
        }
        if let Some(link) = &self.control {
            engine.set_extern_arp(link.extern_arp());
            engine.set_layer_monitor(link.layer_monitor());
        }
        Box::new(
            AudioCallback::new(engine, self.rx.clone(), channels, Arc::clone(&self.meter))
                .with_thread_boost(self.boost)
                .with_restore(restore)
                .with_midi_out(self.midi_out.clone())
                .with_garbage(self.bin.clone()),
        )
    }

    fn publish(&self, names: Vec<String>, active: Option<String>, status: String) {
        if !status.is_empty() {
            eprintln!("[Audio] {status}");
        }
        self.worker.publish_buffer(self.buffer.clone());
        self.worker
            .publish(names, self.choice.clone(), active, status);
    }
}

#[cfg(test)]
mod tests {
    use super::super::audio_devices::audio_devices;
    use super::*;

    #[test]
    fn a_new_callback_is_attached_to_the_control_link_and_published_state_starts_requested() {
        let (tx, rx) = crossbeam_channel::bounded(4);
        let (devices, worker) = audio_devices();
        let control = Arc::new(ControlLink::new());
        let out = Output::new(
            rx,
            Some(Arc::clone(&control)),
            tx,
            Arc::new(TelemetryCell::default()),
            Arc::new(AudioMeter::default()),
            Some(256),
            false,
            worker,
        );
        let _cb = out.new_callback(48_000, 2);
        assert!(control.is_active());
        out.publish(vec![], None, String::new());
        assert_eq!(devices.snapshot().buffer.requested, Some(256));
    }

    #[test]
    fn an_engine_rebuilt_for_another_rate_keeps_extern_arp_and_solo() {
        let (tx, rx) = crossbeam_channel::bounded(4);
        let (_devices, worker) = audio_devices();
        let control = Arc::new(ControlLink::new());
        let out = Output::new(
            rx.clone(),
            Some(Arc::clone(&control)),
            tx.clone(),
            Arc::new(TelemetryCell::default()),
            Arc::new(AudioMeter::default()),
            None,
            false,
            worker,
        );
        assert!(!out.new_callback(48_000, 2).engine_mut().extern_out.arp());
        assert!(control.send(crate::audio::AudioCommand::ExternArp(true), &tx));
        let layer = Some(nord_core::morph::LayerId::PianoB);
        let solo = crate::audio::ProgramEdit::LayerMonitor(layer);
        assert!(control.send(crate::audio::AudioCommand::Program(solo), &tx));
        // the old stream took the commands: nothing is left for the new engine
        assert_eq!(rx.try_iter().count(), 2);
        let mut rebuilt = out.new_callback(44_100, 2);
        assert!(rebuilt.engine_mut().extern_out.arp());
        assert_eq!(rebuilt.engine_mut().layer_monitor(), layer, "SOLO stays");
    }

    #[test]
    fn closing_the_output_drops_the_live_level() {
        let (tx, rx) = crossbeam_channel::bounded(4);
        let (_devices, worker) = audio_devices();
        let meter = Arc::new(AudioMeter::default());
        let mut out = Output::new(
            rx,
            None,
            tx,
            Arc::new(TelemetryCell::default()),
            Arc::clone(&meter),
            None,
            false,
            worker,
        );
        meter.record_peak(0.8);
        out.close();
        assert_eq!(meter.live_peak(), 0.0);
    }
}
