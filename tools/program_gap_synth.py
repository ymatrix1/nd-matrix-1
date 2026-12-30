"""Synth rules of the feature gap census (`program_gaps.py`).

Context: `s` (the layer block), `loaded` (its sample loaded), `sustain` (its SUSTPED bit),
`pstick` (program stick routing or range differs).
`ref` paths are under `crates/nord-core/src/` or `docs/`.
"""

from __future__ import annotations

from program_gap_rule import ASSUMED as A
from program_gap_rule import UNMODELLED as N
from program_gap_rule import Rule

# ANALOG (category, wave) pairs that run a ported stage (`synth/fw_stages/mod.rs`
# `FwStage::from_category_wave`); category 5 (MULTI) runs for every wave.
STAGE_WAVES = {
    0: {6},
    1: {0},
    2: set(range(1, 9)),
    3: {2, 3, 4},
    4: set(range(6)),
    6: set(range(5)),
    7: {0, 1, 2},
}


def analog(s: dict, category: int, *waves: int) -> bool:
    return (
        s["osc_mode"] == "Analog"
        and s["osc_category"] == category
        and (not waves or s["osc_wave"] in waves)
    )


def stage(s: dict) -> bool:
    if s["osc_mode"] != "Analog":
        return False
    return s["osc_category"] == 5 or s["osc_wave"] in STAGE_WAVES.get(s["osc_category"], set())


def pulse(s: dict) -> bool:
    return analog(s, 0, 3, 4, 5)


def mode(s: dict, *names: str) -> bool:
    return s["osc_mode"] in names


def lfo(s: dict, dest: str | None = None) -> bool:
    d = s["lfo_dest"]
    return (d != "Off" if dest is None else d == dest) and s["lfo_amount"] > 0


def mono_or_legato(s: dict) -> bool:
    return s["mono"] or s["legato"]


def arp(s: dict) -> bool:
    return s["arp_enabled"]


def _rule(key: str, status: str, label: str, ref: str, test, optin: str = "") -> Rule:
    return Rule(key, status, label, ref, lambda c: test(c["s"]), optin)


SYNTH_RULES = (
    # Oscillator
    _rule(
        "synth.osc.wavetable", N, "WAVE oscillator: synthetic table bank", "synth/render.rs",
        lambda s: mode(s, "Wavetable"), "synth_wave_bank",
    ),
    _rule(
        "synth.osc.fm", A, "FM oscillator: default firmware voice, level and x assumed",
        "synth/fw_fm/voice.rs",
        lambda s: mode(s, "Fm"),
    ),
    _rule(
        "synth.osc.shape_saw", N, "SHAPE saw: plays a plain saw", "docs/decisions/D1291",
        lambda s: analog(s, 3, 1), "synth_fw_shape",
    ),
    _rule(
        "synth.osc.fallback", N, "SUB OSC 1-2, SYNC 0, SHAPE SINE 6: fallback wave",
        "cbin/synth_osc.rs",
        lambda s: analog(s, 1, 1, 2) or analog(s, 2, 0) or analog(s, 4, 6),
        "synth_fw_rare_waves",
    ),
    # Osc Ctrl
    # Voices and pitch
    _rule(
        "synth.unison.level", A,
        "Unison off the stage waves and FM: pan and side from a recording, free phases",
        "synth_tables.rs",
        lambda s: s["unison"] > 0 and not stage(s) and not mode(s, "Fm") and not mode(s, "Sample"),
    ),
    _rule(
        "synth.unison.sample", N, "Unison on a sample layer: copies of one zone", "synth/render.rs",
        lambda s: s["unison"] > 0 and mode(s, "Sample"), "sample_unison_fw",
    ),
    _rule(
        "synth.unison.stage", N, "Unison ignored on stage waves without an OS update file",
        "docs/decisions/D1666",
        lambda s: s["unison"] > 0 and stage(s),
        "synth_stage_unison (on with an OS file)",
    ),
    _rule(
        "synth.mono", A, "Plain Mono on a sample layer: envelope restart not run on the firmware",
        "docs/research/synth-voice-mode.md",
        lambda s: mode(s, "Sample") and s["mono"] and not s["legato"],
    ),
    _rule(
        "synth.slots.sample", N, "Mono/Legato on a sample layer: no octave zone change",
        "synth/sample_follow.rs",
        lambda s: mono_or_legato(s) and mode(s, "Sample"),
        "sample_slots_fw",
    ),
    # Samples
    _rule(
        "synth.sample.dynamics", A, "Sample No Dyn / Fast Atk: velocity override and fixed skip",
        "synth/sample_dyn.rs",
        lambda s: mode(s, "Sample") and s["raw"]["smp_dynamic"] > 0,
    ),
    # Filter and envelopes
    _rule(
        "synth.filter.cutoff", A, "Filter cutoff: fitted per-type and per-wave factors",
        "docs/research/synth-fast-engine-audit.md G07",
        lambda s: s["filter_on"], "synth_knob_words, synth_fw_cutoff",
    ),
    _rule(
        "synth.filter.lp_hp", A, "LP+HP filter: modelled stage 0x1257B2, host rate mapping",
        "synth/fw_stage3.rs",
        lambda s: s["filter_on"] and s["raw"]["filter_type"] == 3,
    ),
    _rule(
        "synth.filter.drive", A, "Filter drive: fitted table curves, one sample per table read",
        "synth/fw_voice_drive.rs",
        lambda s: s["filter_on"] and s["filter_drive"] > 0,
    ),
    _rule(
        "synth.filter.env_amount", A, "Filter envelope amount (not Ladder24): fitted 8 octave law",
        "docs/decisions/D1302",
        lambda s: s["filter_on"]
        and s["filter_env_amount"] != 0
        and s["filter_model"] != "Ladder24",
        "synth_fw_env_law, synth_fw_cutoff",
    ),
    _rule(
        "synth.envelope.attack", A,
        "Amp envelope on a sample or FM layer: not compared with the full machine",
        "docs/research/synth-amp-env-lle.md",
        lambda s: mode(s, "Sample", "Fm"),
    ),
    _rule(
        "synth.osc_env.pitch_sample", N, "Osc envelope to pitch on a sample layer: no effect",
        "synth/render.rs",
        lambda s: s["osc_env_amount"] != 0 and s["osc_env_to_pitch"] and mode(s, "Sample"),
    ),
    # LFO and vibrato
    _rule(
        "synth.lfo.smoother", A, "LFO: firmware generator, smoother rate assumed",
        "docs/decisions/D1678a", lfo,
    ),
    # Performance and pan
    _rule(
        "synth.layer_pan", N, "Synth layer pan: stored, ignored", "synth/layer_pan.rs",
        lambda s: s["pan"] != 0, "synth_layer_pan",
    ),
    _rule(
        "synth.filter.drive_off", A, "Filter drive with the filter off: ignored", "synth/render.rs",
        lambda s: not s["filter_on"] and s["filter_drive"] > 0, "synth_drive_filter_off",
    ),
    Rule(
        "synth.pstick", N, "Program pitch stick off or bend range other than 2: ignored",
        "engine/program_perf.rs", lambda c: bool(c.get("pstick")), "program_performance",
    ),
    # Arpeggiator
    _rule(
        "synth.arp.walk", A, "Arp Gate mode: open time from the LLE, ENV/RANGE hardness ignored",
        "synth/perf.rs", lambda s: arp(s) and s["arp"]["mode"] == 2,
    ),
)  # fmt: skip
