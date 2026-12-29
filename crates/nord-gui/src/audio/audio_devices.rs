//! Audio output device list and independent per-app selection (#739).
//!
//! Mirrors `midi_ports.rs`: the CPAL audio thread (`io.rs`) owns the output stream. The GUI reads
//! a snapshot of available output device names and requests a rescan or device switch through a
//! channel; no lock is ever taken on the real-time audio callback thread.

use super::buffer_ui::BufferView;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Which audio output device the standalone audio thread should open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AudioDeviceChoice {
    /// Use the operating system's default output device.
    #[default]
    SystemDefault,
    /// Open a specific output device by name, independent of the OS system default.
    Named(String),
}

/// Request from the GUI to the CPAL audio host thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioDeviceCtl {
    /// Re-enumerate connected and virtual audio output devices.
    Rescan,
    /// Switch to the requested audio output device.
    Select(AudioDeviceChoice),
    /// Rebuild the stream with this buffer size (`None`: driver default).
    SetBuffer(Option<u32>),
}

/// Snapshot published for the GUI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioDevicesView {
    pub names: Vec<String>,
    pub choice: AudioDeviceChoice,
    /// Name of the currently open output device, if any.
    pub active: Option<String>,
    /// Error or status note (empty when running cleanly).
    pub status: String,
    pub buffer: BufferView,
}

/// Picks the index in `names` matching `choice`, if any.
pub fn pick_device_index(names: &[String], choice: &AudioDeviceChoice) -> Option<usize> {
    match choice {
        AudioDeviceChoice::SystemDefault => None,
        AudioDeviceChoice::Named(target) => names.iter().position(|n| n == target),
    }
}

/// Cloneable GUI side of the audio output device list.
#[derive(Clone)]
pub struct AudioDevices {
    view: Arc<Mutex<AudioDevicesView>>,
    tx: Sender<AudioDeviceCtl>,
}

/// Audio host thread side of the audio output device list.
pub struct AudioDevicesWorker {
    view: Arc<Mutex<AudioDevicesView>>,
    pub rx: Receiver<AudioDeviceCtl>,
}

/// Creates the paired GUI handle and worker receiver.
pub fn audio_devices() -> (AudioDevices, AudioDevicesWorker) {
    let view = Arc::new(Mutex::new(AudioDevicesView::default()));
    let (tx, rx) = unbounded();
    (
        AudioDevices {
            view: Arc::clone(&view),
            tx,
        },
        AudioDevicesWorker { view, rx },
    )
}

impl AudioDevices {
    pub fn snapshot(&self) -> AudioDevicesView {
        self.view.lock().map(|v| v.clone()).unwrap_or_default()
    }

    pub fn rescan(&self) {
        let _ = self.tx.send(AudioDeviceCtl::Rescan);
    }

    pub fn select(&self, choice: AudioDeviceChoice) {
        if let Ok(mut v) = self.view.lock() {
            v.choice = choice.clone();
        }
        let _ = self.tx.send(AudioDeviceCtl::Select(choice));
    }

    pub fn set_buffer(&self, frames: Option<u32>) {
        if let Ok(mut v) = self.view.lock() {
            v.buffer.requested = frames;
        }
        let _ = self.tx.send(AudioDeviceCtl::SetBuffer(frames));
    }
}

impl AudioDevicesWorker {
    pub fn publish(
        &self,
        names: Vec<String>,
        choice: AudioDeviceChoice,
        active: Option<String>,
        status: String,
    ) {
        if let Ok(mut v) = self.view.lock() {
            let buffer = std::mem::take(&mut v.buffer);
            *v = AudioDevicesView {
                names,
                choice,
                active,
                status,
                buffer,
            };
        }
    }

    pub fn publish_buffer(&self, buffer: BufferView) {
        if let Ok(mut v) = self.view.lock() {
            v.buffer = buffer;
        }
    }
}

/// Row of a device list to mark for the saved device `wanted` (`None`: the first row, the
/// default). `labels` is that first row followed by one row per entry of `names`.
pub(crate) fn selected_row(
    labels: &mut Vec<String>,
    names: &[String],
    wanted: Option<&str>,
) -> usize {
    let Some(wanted) = wanted else {
        return 0;
    };
    match names.iter().position(|n| n == wanted) {
        Some(i) => i + 1,
        None => {
            labels.push(format!("{wanted} (not connected)"));
            labels.len() - 1
        }
    }
}

/// A strip across the top of the window while no output stream is open, so a silent app says why
/// (`status` carries the error). Shows nothing before the audio thread has reported. Returns `true`
/// when its button is pressed.
pub fn show_no_output_notice(ctx: &egui::Context, view: &AudioDevicesView) -> bool {
    if view.active.is_some() || view.status.is_empty() {
        return false;
    }
    let mut open_settings = false;
    egui::TopBottomPanel::top("ndm1_no_audio_output").show(ctx, |ui| {
        ui.horizontal(|ui| {
            open_settings = ui.button("Audio settings").clicked();
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("No audio output. {}", view.status))
                        .color(egui::Color32::from_rgb(217, 119, 6)),
                )
                .truncate(),
            );
        });
    });
    open_settings
}

/// Sleek HTML-matched dropdown + Rescan control for choosing an independent audio output device (#739).
pub fn show_selector(ui: &mut egui::Ui, id_salt: &str, devices: &AudioDevices) -> Option<String> {
    let v = devices.snapshot();
    let default_label = match &v.active {
        Some(a) => format!("System Default ({a})"),
        None => "System Default".to_string(),
    };
    let mut labels = vec![default_label];
    labels.extend(v.names.iter().cloned());
    let wanted = match &v.choice {
        AudioDeviceChoice::SystemDefault => None,
        AudioDeviceChoice::Named(name) => Some(name.as_str()),
    };
    let mut sel_idx = selected_row(&mut labels, &v.names, wanted);
    let opts: Vec<(&str, usize)> = labels
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut switched_to = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let sel_w = (ui.available_width() - 88.0).clamp(180.0, 340.0);
        if crate::modern_ui::widgets::modern_select(
            ui,
            id_salt,
            &mut sel_idx,
            &opts,
            sel_w,
            crate::modern_ui::theme::accent_piano(),
        ) {
            if sel_idx == 0 {
                devices.select(AudioDeviceChoice::SystemDefault);
                switched_to = Some("System Default".to_string());
            } else if let Some(name) = v.names.get(sel_idx - 1) {
                devices.select(AudioDeviceChoice::Named(name.clone()));
                switched_to = Some(name.clone());
            }
        }
        if ui
            .add_sized(
                [74.0, 24.0],
                egui::Button::new(
                    egui::RichText::new("Rescan")
                        .size(10.5)
                        .color(crate::modern_ui::theme::raw_text()),
                )
                .fill(crate::modern_ui::theme::raw_surface_2())
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    crate::modern_ui::theme::raw_border_strong(),
                ))
                .corner_radius(crate::modern_ui::theme::corner(5)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Re-scan connected & virtual audio output devices")
            .clicked()
        {
            devices.rescan();
        }
    });
    if !v.status.is_empty() {
        ui.label(
            egui::RichText::new(&v.status)
                .size(9.5)
                .color(crate::modern_ui::theme::accent_gold()),
        );
    }
    switched_to
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_device_that_is_gone_does_not_pose_as_the_default() {
        let names = vec!["Speakers".to_string()];
        let mut labels = vec!["System Default".to_string(), "Speakers".to_string()];
        assert_eq!(selected_row(&mut labels, &names, Some("Speakers")), 1);
        let row = selected_row(&mut labels, &names, Some("Interface"));
        assert_ne!(row, 0, "picking the default must be a change");
        assert_eq!(labels[row], "Interface (not connected)");
    }

    #[test]
    fn pick_device_index_resolves_named_and_default() {
        let names = vec![
            "Built-in Speakers".to_string(),
            "BlackHole 2ch".to_string(),
            "Focusrite Scarlett".to_string(),
        ];
        assert_eq!(
            pick_device_index(&names, &AudioDeviceChoice::SystemDefault),
            None
        );
        assert_eq!(
            pick_device_index(&names, &AudioDeviceChoice::Named("BlackHole 2ch".into())),
            Some(1)
        );
        assert_eq!(
            pick_device_index(&names, &AudioDeviceChoice::Named("Missing".into())),
            None
        );
    }

    #[test]
    fn select_and_rescan_queue_commands_and_publish_snapshot() {
        let (gui, worker) = audio_devices();
        worker.publish(
            vec!["Scarlett".into(), "BlackHole 2ch".into()],
            AudioDeviceChoice::SystemDefault,
            Some("Scarlett".into()),
            String::new(),
        );
        assert_eq!(gui.snapshot().names.len(), 2);

        gui.select(AudioDeviceChoice::Named("BlackHole 2ch".into()));
        assert_eq!(
            worker.rx.try_recv().unwrap(),
            AudioDeviceCtl::Select(AudioDeviceChoice::Named("BlackHole 2ch".into()))
        );
        gui.rescan();
        assert_eq!(worker.rx.try_recv().unwrap(), AudioDeviceCtl::Rescan);

        gui.set_buffer(Some(512));
        assert_eq!(gui.snapshot().buffer.requested, Some(512));
        assert_eq!(
            worker.rx.try_recv().unwrap(),
            AudioDeviceCtl::SetBuffer(Some(512))
        );
        // A device list refresh keeps the buffer state.
        worker.publish(
            vec![],
            AudioDeviceChoice::SystemDefault,
            None,
            String::new(),
        );
        assert_eq!(gui.snapshot().buffer.requested, Some(512));
    }

    #[test]
    fn a_missing_output_is_announced_and_a_working_one_is_not() {
        let painted = |active: Option<&str>, status: &str| {
            let view = AudioDevicesView {
                active: active.map(String::from),
                status: status.into(),
                ..Default::default()
            };
            let ctx = egui::Context::default();
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                show_no_output_notice(ctx, &view);
            });
            out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t)
                    if t.galley.text().starts_with("No audio output."))
            })
        };
        assert!(painted(None, "device unplugged"));
        assert!(!painted(Some("Speakers"), ""));
        assert!(!painted(Some("Speakers"), "buffer size not supported"));
        assert!(!painted(None, ""), "audio thread has not reported yet");
    }
}
