"""Organ and piano rules of the feature gap census (`program_gaps.py`).

Organ context: `o` (the program's organ block), `ab` (`a`/`b`), `model`, `bass`, `perc`, `vib`,
`pstick`.
Piano context: `p` (the layer block), `loaded`, `cls` (piano sound class or `None`), `pstick`.
`ref` paths are under `crates/nord-core/src/` or `docs/`.
"""

from __future__ import annotations

from program_gap_rule import ASSUMED as A
from program_gap_rule import UNMODELLED as N
from program_gap_rule import Rule, morphed

CHECKED_CLASSES = {1, 2, 3, 4, 5, 6, 7, 14, 15, 16}
EXTRA_VOICE_CLASSES = {1, 2, 3, 5, 6}


def _b3(c: dict) -> bool:
    return c["model"] == "B3" and not c["bass"]


ORGAN_RULES = (
    Rule(
        "organ.rotary", A, "Organ Rotary on: engine rotary speaker", "organ/rotary.rs",
        lambda c: c["o"]["rotary_enabled"], "leslie_firmware",
    ),
    Rule(
        "organ.vibrato", A,
        "Vibrato/chorus (B3, Farfisa, Pipe): assumed scanner without an OS update file",
        "docs/decisions/D1827",
        lambda c: c["vib"] and c["model"] != "Vox",
        "b3_scanner_only (on with an OS file), farfisa_vibrato, pipe_vibrato",
    ),
    Rule(
        "organ.percussion.other_model", A,
        "Percussion on a non-B3 model: played, the manual gives none",
        "docs/specs/organ-engine.md s3.3.1",
        lambda c: c["perc"] and not _b3(c), "percussion_b3_only",
    ),
    Rule(
        "organ.b3_bass", A, "B3 Bass: legacy float path", "docs/specs/organ-engine.md",
        lambda c: c["model"] == "B3" and c["bass"], "b3_bass_processor",
    ),
    Rule(
        "organ.farfisa", A, "Farfisa: legacy wheels and assumed formants",
        "docs/specs/organ-engine.md",
        lambda c: c["model"] == "Farfisa", "farfisa_processor",
    ),
    Rule(
        "organ.pipe2", A, "Pipe2 without an OS update file: its one word of difference from Pipe1",
        "docs/specs/organ-engine.md s3.1.1",
        lambda c: c["model"] == "Pipe2", "pipe2_wave (on with an OS file)",
    ),
    Rule(
        "organ.drawbar_morph", N, "Drawbar morphs: decoded, never applied",
        "cbin/organ_preset.rs",
        lambda c: any(morphed(m) for m in c["o"][f"drawbars_{c['ab']}_morph"]),
    ),
    Rule(
        "organ.key_click", A, "Key click (every organ layer): synthetic noise burst",
        "organ/keyclick.rs", lambda c: True, "b3_processor (B3 only)",
    ),
    Rule(
        "organ.pstick", N, "Program routes the pitch stick to Organ: ignored",
        "engine/program_perf.rs", lambda c: bool(c.get("pstick")), "program_performance",
    ),
)  # fmt: skip


def _timbre(c: dict, names: tuple[str, ...], clav: bool = False) -> bool:
    p = c["p"]
    return (p["category"] == "Clav") is clav and p["timbre"] in names


PIANO_RULES = (
    Rule(
        "piano.sample_missing", N, "Piano sound not loaded: synthetic fallback voice",
        "piano.rs",
        lambda c: not c["loaded"],
    ),
    Rule(
        "piano.release", A, "Key release of the main voice (every piano layer): engine key-up",
        "docs/decisions/D1760",
        lambda c: True, "piano_key_up, piano_release_time, piano_shaped_release",
    ),
    Rule(
        "piano.level_slew", A, "Piano voice gain ramp: engine envelope, not the SMP slew",
        "piano/smp_unit.rs, render_opts.rs",
        lambda c: True, "piano_slew",
    ),
    Rule(
        "piano.class_unchecked", A, "Piano sound class outside the checked level law",
        "docs/specs/piano-engine.md",
        lambda c: c["loaded"] and c["cls"] is not None and c["cls"] not in CHECKED_CLASSES,
    ),
    Rule(
        "piano.timbre", A, "Timbre Soft/Mid/Bright: assumed filters", "piano.rs",
        lambda c: _timbre(c, ("Soft", "Mid", "Bright")), "piano_timbre_gain",
    ),
    Rule(
        "piano.timbre.dyno", A, "Timbre Dyno1/Dyno2: assumed shelves", "piano.rs",
        lambda c: _timbre(c, ("Dyno1", "Dyno2")), "piano_timbre_gain",
    ),
    Rule(
        "piano.timbre.clav", A, "Clav pickup/EQ rockers: generic contours",
        "cbin/piano_preset.rs",
        lambda c: c["p"]["category"] == "Clav" and c["p"]["timbre_raw"] not in (None, 0),
        "piano_timbre_gain",
    ),
    Rule(
        "piano.unison", A, "Piano Unison: assumed detunes", "piano.rs",
        lambda c: c["p"]["unison"] > 0, "piano_unison",
    ),
    Rule(
        "piano.string_res", A, "String Resonance: assumed resonators", "docs/decisions/D1262",
        lambda c: c["p"]["string_res"], "piano_string_res, piano_resonance_voices",
    ),
    Rule(
        "piano.soft_release", A, "Soft Release: assumed decay time", "piano.rs",
        lambda c: c["p"]["soft_release"], "piano_soft_release",
    ),
    Rule(
        "piano.pedal_noise", A, "Pedal Noise: modelled noise, by ear (heard on pedal edges)",
        "docs/decisions/D1726a", lambda c: c["p"]["pedal_noise"], "salamander_pedal_noise",
    ),
    Rule(
        "piano.extra_voice", A,
        "Extra first voice on classes 1, 2, 3, 5, 6: played, the SMP mutes it",
        "piano/extra_voice.rs",
        lambda c: c["loaded"] and c["cls"] in EXTRA_VOICE_CLASSES, "piano_extra_mute",
    ),
    Rule(
        "piano.harpsichord_touch", A, "Harpsichord touch: engine velocity rule",
        "docs/decisions/D1403",
        lambda c: c["loaded"] and c["cls"] == 7, "piano_harpsichord_touch",
    ),
    Rule(
        "piano.type_gating", A,
        "String Res on Electric, Soft Release on Clav: not gated by piano type",
        "piano/gating.rs",
        lambda c: (c["p"]["string_res"] and c["p"]["category"] == "Electric")
        or (c["p"]["soft_release"] and c["p"]["category"] == "Clav"),
        "piano_type_gating",
    ),
    Rule(
        "piano.pstick", N, "Program routes the pitch stick to a Piano layer: ignored",
        "engine/program_perf.rs", lambda c: bool(c.get("pstick")), "program_performance",
    ),
)  # fmt: skip
