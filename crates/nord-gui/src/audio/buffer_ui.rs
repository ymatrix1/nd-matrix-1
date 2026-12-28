//! The audio buffer size control of the standalone app (Settings > Audio): the sizes offered for
//! the open device, what is in use, and the dropdown. The stream itself is rebuilt by
//! `output.rs`; `--audio-buffer` parsing and clamping are in `buffer.rs`.

use super::audio_devices::AudioDevices;

/// Sizes offered besides the driver default.
///
/// ASSUMED: the usual powers of two of audio applications (UI choice, not a hardware value).
pub const BUFFER_SIZES: [u32; 6] = [64, 128, 256, 512, 1024, 2048];

/// What the open stream got, as the audio thread published it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BufferInUse {
    /// No size was asked for.
    #[default]
    Default,
    /// The device accepted this many frames (after clamping to its range).
    Fixed(u32),
    /// The device rejected this size; the driver default is in use.
    Rejected(u32),
}

/// Buffer part of the audio device snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BufferView {
    /// The size asked for in this session (`None`: driver default).
    pub requested: Option<u32>,
    pub in_use: BufferInUse,
    /// Frame range the device reports; `None` when it reports none.
    pub range: Option<(u32, u32)>,
    /// Why a change was not applied live (empty otherwise).
    pub note: String,
}

/// [`BUFFER_SIZES`] inside `range`, plus `requested` when it is another size (`--audio-buffer`).
pub fn offered_sizes(range: Option<(u32, u32)>, requested: Option<u32>) -> Vec<u32> {
    let mut sizes: Vec<u32> = BUFFER_SIZES
        .into_iter()
        .filter(|&n| range.is_none_or(|(min, max)| (min..=max).contains(&n)))
        .collect();
    if let Some(n) = requested {
        if !sizes.contains(&n) {
            sizes.push(n);
            sizes.sort_unstable();
        }
    }
    sizes
}

/// The line under the dropdown. `block` is the frame count of the last callback (0: none yet) and
/// can differ from the device buffer (ALSA, for one, calls back in quarters of it).
pub fn describe(view: &BufferView, block: u32, sample_rate: u32) -> String {
    let mut text = match (view.in_use, view.requested) {
        (BufferInUse::Default, _) => "In use: driver default.".to_string(),
        // A difference inside the range is a change not applied yet; `note` says why.
        (BufferInUse::Fixed(n), Some(asked))
            if view
                .range
                .is_some_and(|(min, max)| !(min..=max).contains(&asked)) =>
        {
            format!("In use: {n} frames ({asked} is outside the device range).")
        }
        (BufferInUse::Fixed(n), _) => format!("In use: {n} frames."),
        (BufferInUse::Rejected(n), _) => {
            format!("The device rejected {n} frames; the driver default is in use.")
        }
    };
    if block > 0 && sample_rate > 0 {
        let ms = f64::from(block) * 1000.0 / f64::from(sample_rate);
        text.push_str(&format!(" Callback block: {block} frames ({ms:.1} ms)."));
    }
    text
}

/// Dropdown plus status line. Returns the new choice when the user picked one.
pub fn show(
    ui: &mut egui::Ui,
    devices: &AudioDevices,
    block: u32,
    sample_rate: u32,
) -> Option<Option<u32>> {
    let view = devices.snapshot().buffer;
    let sizes = offered_sizes(view.range, view.requested);
    let labels: Vec<String> = std::iter::once("Driver default".to_string())
        .chain(sizes.iter().map(|n| format!("{n} frames")))
        .collect();
    let opts: Vec<(&str, usize)> = labels
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut index = view
        .requested
        .and_then(|n| sizes.iter().position(|&s| s == n))
        .map_or(0, |i| i + 1);
    let mut picked = None;
    if crate::modern_ui::widgets::modern_select(
        ui,
        "settings_audio_buffer",
        &mut index,
        &opts,
        180.0,
        crate::modern_ui::theme::accent_piano(),
    ) {
        let choice = index.checked_sub(1).and_then(|i| sizes.get(i).copied());
        devices.set_buffer(choice);
        picked = Some(choice);
    }
    let warn = matches!(view.in_use, BufferInUse::Rejected(_));
    let color = if warn {
        crate::modern_ui::theme::accent_gold()
    } else {
        crate::modern_ui::theme::text_secondary()
    };
    ui.label(
        egui::RichText::new(describe(&view, block, sample_rate))
            .size(9.5)
            .color(color),
    );
    if !view.note.is_empty() {
        ui.label(
            egui::RichText::new(&view.note)
                .size(9.5)
                .color(crate::modern_ui::theme::accent_gold()),
        );
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offered_sizes_stay_in_the_device_range_and_keep_the_request() {
        assert_eq!(offered_sizes(None, None), BUFFER_SIZES);
        assert_eq!(offered_sizes(Some((100, 600)), None), [128, 256, 512]);
        assert_eq!(offered_sizes(Some((0, u32::MAX)), Some(480)).len(), 7);
        assert_eq!(offered_sizes(Some((128, 256)), Some(480)), [128, 256, 480]);
    }

    #[test]
    fn the_status_line_says_what_is_in_use() {
        let view = |requested, in_use| BufferView {
            requested,
            in_use,
            ..Default::default()
        };
        assert_eq!(
            describe(&view(None, BufferInUse::Default), 0, 48_000),
            "In use: driver default."
        );
        assert_eq!(
            describe(&view(Some(256), BufferInUse::Fixed(256)), 64, 48_000),
            "In use: 256 frames. Callback block: 64 frames (1.3 ms)."
        );
        let ranged = |asked, got| BufferView {
            range: Some((128, 1024)),
            ..view(Some(asked), BufferInUse::Fixed(got))
        };
        assert!(describe(&ranged(64, 128), 0, 0).contains("64 is outside"));
        // A deferred change: 512 is supported, 256 is still running.
        assert_eq!(describe(&ranged(512, 256), 0, 0), "In use: 256 frames.");
        assert!(describe(&view(Some(64), BufferInUse::Rejected(64)), 0, 0)
            .starts_with("The device rejected 64 frames"));
    }

    #[test]
    fn the_control_builds_headless_without_picking() {
        let (devices, _worker) = super::super::audio_devices::audio_devices();
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert_eq!(show(ui, &devices, 0, 0), None);
            });
        });
    }
}
