//! The per-unit controls of the Layer Effects bay that sit under each card's header: the shift
//! functions (VARIATION / PED, MST CLK, GLOBAL), the Delay time, effect, filter and TAP/SET, and
//! the Amp model row. Spec: `docs/specs/control-inventory.md` section 9b.4.
//!
//! Every control edits the [`ChainUi`] it is given; `effects.rs` sends what changed.

use crate::modern_ui::theme::ACCENT_FX;
use crate::modern_ui::widgets::{arc_knob, arc_knob_shown, chip_button, modern_select};
use crate::panel::ui_state::fx::{ChainUi, DELAY_FX, MST_LABELS};
use egui::Ui;
use nord_core::fx::{delay_time_ms_from_index, eq_freq_hz_from_norm, AmpCabinet, DelayFilterMode};

/// Longest gap between two TAP/SET presses of one run.
///
/// ASSUMED: the manual (p.51) gives no time-out; 2 s is the panel's Master Clock tap reset.
const TAP_GAP_S: f64 = 2.0;

/// Index of the entry of a 128-step table nearest to `v`.
///
/// The knobs move over the 128 steps of the firmware's `0..=127` parameters (`kAmpMidFreq`,
/// `docs/research/arm-edit-params.csv`; the file stores the top 7 bits of the delay rate).
fn nearest_step(v: f32, table: impl Fn(usize) -> f32) -> usize {
    (0..128)
        .min_by(|&a, &b| (table(a) - v).abs().total_cmp(&(table(b) - v).abs()))
        .unwrap_or(0)
}

fn eq_freq_of_step(i: usize) -> f32 {
    eq_freq_hz_from_norm(i as f32 / 127.0)
}

/// A knob over the 128 steps of `table`, showing the table value with `text`.
#[allow(clippy::too_many_arguments)]
fn table_knob(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    default: f32,
    table: impl Fn(usize) -> f32 + Copy,
    text: impl Fn(f32) -> String,
    diameter: f32,
    morph: bool,
) -> bool {
    let mut step = nearest_step(*value, table) as f32;
    let shown = text(*value);
    let turned = arc_knob_shown(
        ui,
        label,
        &mut step,
        (0.0, 127.0, nearest_step(default, table) as f32),
        ("", Some(&shown)),
        ACCENT_FX,
        diameter,
        morph,
    );
    if turned {
        *value = table(step.round() as usize);
    }
    turned
}

/// Delay TEMPO: the 128 display values of the knob. Turning it up raises the tempo, so the time
/// gets shorter (the table starts at 1500 ms).
pub(super) fn tempo_knob(ui: &mut Ui, c: &mut ChainUi, morph: bool) {
    if c.mst != 0 {
        division_knob(ui, "Tempo", &mut c.mst, morph);
        return;
    }
    table_knob(
        ui,
        "Tempo",
        &mut c.tempo_ms,
        250.0,
        delay_time_ms_from_index,
        |ms| format!("{ms:.0}ms"),
        24.0,
        morph,
    );
}

/// Mod 1 RATE. Under MST CLK it shows the clock subdivision, as TEMPO does (manual p.49).
/// Turning it then picks the division and leaves the free Rate as it was.
pub(super) fn mod1_rate_knob(ui: &mut Ui, c: &mut ChainUi, morph: bool) {
    if c.mod1_mst != 0 && c.mod1_has_clock() {
        division_knob(ui, "Rate", &mut c.mod1_mst, morph);
    } else {
        arc_knob_shown(
            ui,
            "Rate",
            &mut c.mod1_rate,
            (0.1, 10.0, 2.0),
            ("Hz", None),
            ACCENT_FX,
            24.0,
            morph,
        );
    }
}

/// Double click on a synced knob: the 1/4 step of [`MST_LABELS`].
const DIVISION_DEFAULT: f32 = 5.0;

/// A knob over the MST CLK divisions (`1..=17`), in place of RATE or TEMPO while synced.
fn division_knob(ui: &mut Ui, label: &str, step: &mut usize, morph: bool) {
    let last = MST_LABELS.len() - 1;
    let id = ui.make_persistent_id(("fx_division", label));
    // a drag moves less than one step a frame: keep the fraction between frames
    let mut pos = ui
        .data(|d| d.get_temp::<f32>(id))
        .filter(|p| p.round() as usize == *step)
        .unwrap_or(*step as f32);
    let shown = MST_LABELS[(*step).min(last)];
    if arc_knob_shown(
        ui,
        label,
        &mut pos,
        (1.0, last as f32, DIVISION_DEFAULT),
        ("", Some(shown)),
        ACCENT_FX,
        24.0,
        morph,
    ) {
        *step = pos.round() as usize;
        ui.data_mut(|d| d.insert_temp(id, pos));
    }
}

/// DRIVE with its LED (manual p.51), lit while the unit drives the signal.
pub(super) fn drive_knob(ui: &mut Ui, c: &mut ChainUi, morph: bool) -> bool {
    let lit = drive_led_lit(c);
    let knob = ui.scope(|ui| {
        arc_knob(
            ui,
            "Drv",
            &mut c.drive,
            0.0,
            1.0,
            0.0,
            "%",
            ACCENT_FX,
            20.0,
            morph,
        )
    });
    if lit {
        let at = knob.response.rect.right_top() + egui::vec2(-3.0, 3.0);
        ui.painter().circle_filled(at, DRIVE_LED_RADIUS, ACCENT_FX);
    }
    knob.inner
}

/// Radius of the Drive LED.
pub(super) const DRIVE_LED_RADIUS: f32 = 2.5;

/// ASSUMED: the manual says the LED shows that the overdrive is active, with no threshold; here
/// that is the rack and the unit on and DRIVE above zero.
fn drive_led_lit(c: &ChainUi) -> bool {
    c.rack_on && c.all_on && c.amp_on && c.drive > 0.0
}

/// The Amp Sim / EQ frequency knob (MID FREQ, or the cutoff of the LP24 / HP24 filters).
pub(super) fn freq_knob(ui: &mut Ui, c: &mut ChainUi, morph: bool) -> bool {
    table_knob(
        ui,
        "Freq",
        &mut c.mid_freq,
        999.0,
        eq_freq_of_step,
        |hz| {
            if hz >= 1000.0 {
                format!("{:.1}k", hz / 1000.0)
            } else {
                format!("{hz:.0}Hz")
            }
        },
        20.0,
        morph,
    )
}

/// An EQ gain knob: `-15..=15` dB in the 0.25 dB steps of `kAmpBass` / `Mid` / `Treble`
/// (`-60..=60`, `docs/research/arm-edit-params.csv`).
pub(super) fn eq_knob(ui: &mut Ui, label: &str, db: &mut f32) -> bool {
    let turned = arc_knob(
        ui, label, db, -15.0, 15.0, 0.0, "dB", ACCENT_FX, 20.0, false,
    );
    if turned {
        *db = (*db * 4.0).round() / 4.0;
    }
    turned
}

/// Mod 1 VARIATION / PED and MST CLK, in the card header (laid out right to left).
pub(super) fn mod1_shift(ui: &mut Ui, c: &mut ChainUi) {
    if c.mod1_has_clock() {
        clock_select(ui, "modern_mod1_clk", &mut c.mod1_mst);
    }
    if c.mod1_has_ped() {
        if chip_button(ui, "Ped", c.mod1_ped, ACCENT_FX).clicked() {
            c.mod1_ped = !c.mod1_ped;
        }
    } else if chip_button(ui, "Var 1", c.mod1_variation, ACCENT_FX).clicked() {
        c.mod1_variation = !c.mod1_variation;
    }
}

/// MST CLK division (`0` = free running).
fn clock_select(ui: &mut Ui, id: &str, step: &mut usize) {
    let mut opts = [("", 0usize); MST_LABELS.len()];
    for (i, o) in opts.iter_mut().enumerate() {
        *o = (MST_LABELS[i], i);
    }
    opts[0].0 = "Clk";
    modern_select(ui, id, step, &opts, 52.0, ACCENT_FX);
}

/// Delay effect and its VARIATION, filter and MST CLK.
pub(super) fn delay_shift_row(ui: &mut Ui, c: &mut ChainUi) {
    ui.horizontal_wrapped(|ui| {
        let mut opts = [("", 0usize); DELAY_FX.len()];
        for (i, o) in opts.iter_mut().enumerate() {
            *o = (DELAY_FX[i].label, i);
        }
        modern_select(
            ui,
            "modern_delay_fx",
            &mut c.delay_fx,
            &opts,
            52.0,
            ACCENT_FX,
        );
        if chip_button(ui, "Var 2", c.delay_fx_variation, ACCENT_FX).clicked() {
            c.delay_fx_variation = !c.delay_fx_variation;
        }
        const FILTERS: [(&str, DelayFilterMode); 4] = [
            ("Flt", DelayFilterMode::Off),
            ("LP", DelayFilterMode::Lp),
            ("HP", DelayFilterMode::Hp),
            ("BP", DelayFilterMode::Bp),
        ];
        modern_select(
            ui,
            "modern_delay_flt",
            &mut c.delay_filter,
            &FILTERS,
            44.0,
            ACCENT_FX,
        );
        clock_select(ui, "modern_delay_clk", &mut c.mst);
    });
}

/// TAP/SET: two or more presses set the delay time and leave MST CLK.
pub(super) fn tap_button(ui: &mut Ui, c: &mut ChainUi, taps: &mut Vec<f64>) {
    let now = ui.input(|i| i.time);
    // lit while a run is open, so the first press answers
    let open = taps.last().is_some_and(|&t| now - t <= TAP_GAP_S);
    if chip_button(ui, "Tap", open, ACCENT_FX).clicked() {
        if let Some(ms) = tap(taps, now) {
            c.tempo_ms = ms;
            c.mst = 0;
        }
    }
}

/// Records a TAP/SET press at `now`; from the second press of a run, the mean interval in ms
/// inside the knob's range.
fn tap(taps: &mut Vec<f64>, now: f64) -> Option<f32> {
    if taps.last().is_some_and(|&t| now - t > TAP_GAP_S) {
        taps.clear();
    }
    taps.push(now);
    if taps.len() > 4 {
        taps.remove(0);
    }
    let first = *taps.first()?;
    let n = taps.len() - 1;
    (n > 0).then(|| {
        let ms = ((now - first) / n as f64 * 1000.0) as f32;
        // the knob table runs from the longest time (step 0) to the shortest (step 127)
        ms.clamp(delay_time_ms_from_index(127), delay_time_ms_from_index(0))
    })
}

/// AMP SIM/EQ model or filter (manual p.51-52) and VARIATION. TO ROTARY is not offered on the
/// Organ chain, which feeds the rotary itself.
pub(super) fn amp_model_row(ui: &mut Ui, c: &mut ChainUi, organ: bool) {
    let all: [(&str, AmpCabinet); 7] = [
        ("EQ only", AmpCabinet::Off),
        ("SMALL", AmpCabinet::Small),
        ("JC", AmpCabinet::Jc),
        ("TWIN", AmpCabinet::Twin),
        ("LP 24", AmpCabinet::LpFilter),
        ("HP 24", AmpCabinet::HpFilter),
        ("TO ROTARY", AmpCabinet::ToRotary),
    ];
    let opts = if organ { &all[..6] } else { &all[..] };
    let mut kind = c.cabinet;
    if modern_select(ui, "modern_amp", &mut kind, opts, 76.0, ACCENT_FX) {
        c.cabinet = kind;
        // picking a model or filter is heard only with the unit on
        c.amp_on |= !matches!(kind, AmpCabinet::Off | AmpCabinet::ToRotary);
    }
    if chip_button(ui, "Var 3", c.amp_variation, ACCENT_FX).clicked() {
        c.amp_variation = !c.amp_variation;
    }
}

/// The height both cards of Layer Effects row `row` take: the taller body of the last frame,
/// at least `base`.
pub(super) fn row_height(ui: &Ui, row: u8, base: f32) -> f32 {
    let stored = ui.data(|d| d.get_temp::<f32>(egui::Id::new(("fx-row", row))));
    stored.map_or(base, |h| h.max(base))
}

/// Records the taller body of a row, and draws again when it changed.
pub(super) fn keep_row_height(ui: &Ui, row: u8, height: f32) {
    let id = egui::Id::new(("fx-row", row));
    let old = ui.data(|d| d.get_temp::<f32>(id));
    if old.is_none_or(|h| (h - height).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_sets_the_mean_interval_and_a_pause_starts_over() {
        let mut taps = Vec::new();
        assert_eq!(tap(&mut taps, 1.0), None);
        assert_eq!(tap(&mut taps, 1.4), Some(400.0));
        let third = tap(&mut taps, 1.9).unwrap();
        assert!((third - 450.0).abs() < 0.01);
        assert_eq!(tap(&mut taps, 10.0), None, "a new run");
    }

    #[test]
    fn the_drive_led_needs_the_unit_on_and_some_drive() {
        let mut c = ChainUi::default();
        assert!(!drive_led_lit(&c));
        c.drive = 0.4;
        assert!(!drive_led_lit(&c), "unit off");
        c.amp_on = true;
        assert!(drive_led_lit(&c));
        c.rack_on = false;
        assert!(!drive_led_lit(&c), "Layer Effects off");
        c.rack_on = true;
        c.drive = 0.0;
        assert!(!drive_led_lit(&c));
    }

    #[test]
    fn a_table_step_round_trips() {
        for i in [0, 1, 64, 127] {
            let v = delay_time_ms_from_index(i);
            let at = delay_time_ms_from_index(nearest_step(v, delay_time_ms_from_index));
            assert_eq!(at, v);
            let hz = eq_freq_of_step(i);
            assert_eq!(eq_freq_of_step(nearest_step(hz, eq_freq_of_step)), hz);
        }
    }
}
