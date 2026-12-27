//! The value text under a knob.

/// `steps` (tenths above the low end of a range) cut to whole tenths, as the panel does.
///
/// VERIFIED: the firmware value formatter `0xC00D9CA4` (v1.66 `bank0_CODE.bin`) maps a raw value
/// to tenths with an integer division from the low end of the display range, then prints `%d.%d`,
/// so it truncates: the `bl 0xC025C4F0` divides `(raw - in_min) * (out_max - out_min) * 10` by
/// `in_max - in_min` and adds `out_min * 10`. Checked by running the routine on all 128 raw values
/// (`test_the_value_formatter_truncates_to_tenths` in `tools/tests/test_verified_fw_ui_values.py`).
/// EMPIRICAL: that these knobs use this routine (four values read off one panel). The `1e-3` only
/// absorbs `f32` error. The panel readings are pinned by `amounts_read_on_the_panel_scale_and_truncate`.
fn truncate_tenths(steps: f32) -> f32 {
    (steps + 1e-3).floor() / 10.0
}

pub(super) fn format_knob_value(value: f32, min: f32, max: f32, unit: &str) -> String {
    if unit == "Hz" {
        if value >= 1000.0 {
            format!("{:.1}k", value / 1000.0)
        } else {
            format!("{}Hz", value.round() as i32)
        }
    } else if unit == "ms" {
        if value >= 1000.0 {
            format!("{:.1}s", value / 1000.0)
        } else {
            format!("{}ms", value.round() as i32)
        }
    } else if unit == "dB" {
        // EQ gain: one decimal, cut as the panel cuts it
        let shown = truncate_tenths((value - min) * 10.0) + min;
        format!("{shown:+.1}dB")
    } else if unit == "ten" {
        // the panel's 0..10 scale of an amount stored as `0..=max`
        format!("{:.1}", truncate_tenths(value / max.max(1e-6) * 100.0))
    } else if unit == "%" {
        if max <= 1.05 {
            format!("{}%", (value * 100.0).round() as i32)
        } else {
            format!("{}%", (value / max.max(1e-6) * 100.0).round() as i32)
        }
    } else {
        format!("{}{unit}", value.round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_read_on_the_panel_scale_and_truncate() {
        // the stored values and panel readings of one program
        for (raw, want) in [(66.0, "5.1"), (92.0, "7.2"), (33.0, "2.5"), (127.0, "10.0")] {
            assert_eq!(format_knob_value(raw / 127.0, 0.0, 1.0, "ten"), want);
        }
    }

    #[test]
    fn eq_knob_values_keep_one_decimal_and_truncate() {
        assert_eq!(format_knob_value(1.25, -15.0, 15.0, "dB"), "+1.2dB");
        assert_eq!(format_knob_value(5.5, -15.0, 15.0, "dB"), "+5.5dB");
        assert_eq!(format_knob_value(-3.75, -15.0, 15.0, "dB"), "-3.8dB");
        assert_eq!(format_knob_value(0.0, -15.0, 15.0, "dB"), "+0.0dB");
    }
}
