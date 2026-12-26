"""Synth rules of the feature gap census (`program_gaps.py`).

Context: `s` (the layer block), `loaded` (its sample loaded), `sustain` (its SUSTPED bit).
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
        "synth.osc.fm", N, "FM oscillator: placeholder two-operator voice", "synth/render.rs",
        lambda s: mode(s, "Fm"), "synth_fw_fm",
    ),
    _rule(
        "synth.osc.shape_saw", N, "SHAPE saw: plays a plain saw", "docs/decisions/D1291",
        lambda s: analog(s, 3, 1), "synth_fw_shape",
    ),
    _rule(
        "synth.osc.fallback", N, "SUB OSC 1-2, SYNC 0, SHAPE SINE 6: fallback wave",
        "cbin/synth_osc.rs",
        lambda s: analog(s, 1, 1, 2) or analog(s, 2, 0) or analog(s, 4, 6),
    ),
    # Osc Ctrl
    # Voices and pitch
    _rule(
        "synth.unison.level", A, "Unison: assumed voice count and pan", "synth/render.rs",
        lambda s: s["unison"] > 0 and not stage(s) and not mode(s, "Fm") and not mode(s, "Sample"),
    ),
    _rule(
        "synth.unison.sample", N, "Unison on a sample layer: copies of one zone", "synth/render.rs",
        lambda s: s["unison"] > 0 and mode(s, "Sample"), "sample_pitch_fw",
    ),
    _rule(
        "synth.unison.stage", N, "Unison ignored on ported stage waves", "synth/render.rs",
        lambda s: s["unison"] > 0 and stage(s),
        "synth_stage_unison",
    ),
    _rule(
        "synth.unison.fm", N, "Unison ignored on FM", "synth/render.rs",
        lambda s: s["unison"] > 0 and mode(s, "Fm"), "synth_fm_unison",
    ),
    _rule(
        "synth.mono", A, "Mono/Legato: engine voice logic", "synth/voice_alloc.rs",
        mono_or_legato,
    ),
    _rule(
        "synth.glide.sample", N, "Glide on a sample layer: no effect", "synth/render.rs",
        lambda s: s["glide"] > 0 and mono_or_legato(s) and mode(s, "Sample"),
        "sample_pitch_fw",
    ),
    _rule(
        "synth.legato.sample", N, "Legato on a sample layer: pitch not updated",
        "synth/voice_alloc.rs",
        lambda s: s["legato"] and mode(s, "Sample"),
        "sample_pitch_fw",
    ),
    # Samples
    _rule(
        "synth.sample.pitch", A, "Sample playback (every sample layer): 12-TET step, assumed loops",
        "synth/voice_alloc.rs",
        lambda s: mode(s, "Sample"), "sample_pitch_fw",
    ),
    _rule(
        "synth.sample.dynamics", A, "Sample No Dyn / Fast Attack: assumed values",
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
        "synth.filter.lp_hp", N, "LP+HP filter: plays as LP12", "cbin/synth_raw.rs",
        lambda s: s["filter_on"] and s["raw"]["filter_type"] == 3, "synth_stage3",
    ),
    _rule(
        "synth.filter.drive", N, "Filter drive: ignored", "docs/decisions/D1271",
        lambda s: s["filter_on"] and s["filter_drive"] > 0, "synth_filter_drive",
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
        "Amp envelope (every synth layer): no velocity on the attack, 0.5 s decay floor",
        "docs/decisions/D1380",
        lambda s: True, "synth_fw_adr_law",
    ),
    _rule(
        "synth.osc_env.pitch_sample", N, "Osc envelope to pitch on a sample layer: no effect",
        "synth/render.rs",
        lambda s: s["osc_env_amount"] != 0 and s["osc_env_to_pitch"] and mode(s, "Sample"),
    ),
    # LFO and vibrato
    _rule(
        "synth.lfo.shape", A, "LFO: analytic shapes, one free phase per layer, stand-in S&H",
        "synth/render.rs", lfo, "synth_fw_lfo_gen",
    ),
    _rule(
        "synth.lfo.unipolar", A, "Cutoff LFO: swing centred on the knob, the DSP's is unipolar",
        "docs/decisions/D1242",
        lambda s: lfo(s, "FilterCutoff"), "synth_lfo_unipolar",
    ),
    _rule(
        "synth.lfo.clock", N, "LFO Master Clock sync: ignored on load", "synth_params.rs",
        lambda s: s["lfo_mst_clk"] and lfo(s), "synth_fw_lfo_gen",
    ),
    _rule(
        "synth.vibrato.sample", N, "Vibrato on a sample layer: no effect", "synth/render.rs",
        lambda s: s["vibrato_mode"] > 0 and s["vibrato_amount"] > 0 and mode(s, "Sample"),
        "sample_pitch_fw",
    ),
    # Arpeggiator
    _rule(
        "synth.arp.walk", A, "Arp Random, ZigZag, Poly, Gate or KB Sync: engine logic",
        "synth/arp.rs",
        lambda s: arp(s)
        and (
            s["arp"]["mode"] != 0
            or s["arp"]["direction"] == 3
            or s["arp"]["zigzag"]
            or s["arp"]["kb_sync"]
        ),
        "synth_arp_step_law (Arp and Poly only)",
    ),
)  # fmt: skip
