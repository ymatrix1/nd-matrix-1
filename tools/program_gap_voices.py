"""Organ and piano rules of the feature gap census (`program_gaps.py`).

Organ context: `o` (the program's organ block), `ab` (`a`/`b`), `model`, `bass`, `perc`, `vib`.
Piano context: `p` (the layer block), `loaded`, `cls` (piano sound class or `None`).
`ref` paths are under `crates/nord-core/src/` or `docs/`.
"""

from __future__ import annotations

from program_gap_rule import ASSUMED as A
from program_gap_rule import UNMODELLED as N
from program_gap_rule import Rule, morphed

CHECKED_CLASSES = {1, 2, 3, 4, 5, 6, 7, 14, 15, 16}


def _b3(c: dict) -> bool:
    return c["model"] == "B3" and not c["bass"]


ORGAN_RULES = (
    Rule(
        "organ.rotary", A, "Organ Rotary on: engine rotary speaker", "organ/rotary.rs",
        lambda c: c["o"]["rotary_enabled"], "leslie_firmware",
    ),
    Rule(
        "organ.vibrato", A, "Vibrato/chorus (B3, Farfisa, Pipe): assumed scanner",
        "organ/scanner.rs",
        lambda c: c["vib"] and c["model"] != "Vox", "b3_scanner (B3 only)",
    ),
    Rule(
        "organ.vibrato.vox", A, "Vox vibrato: depth read from the B3 type, not the Vox type",
        "docs/decisions/D1089",
        lambda c: c["vib"] and c["model"] == "Vox", "vox_vibrato_program",
    ),
    Rule(
        "organ.vox.key_order", A, "Vox: key queue order of the weights", "docs/decisions/D1104",
        lambda c: c["model"] == "Vox", "vox_key_queue",
    ),
    Rule(
        "organ.percussion.b3", A, "B3 percussion: legacy envelope and gains",
        "organ/drawbar_sum.rs",
        lambda c: c["perc"] and _b3(c), "b3_processor, b3_percussion_*",
    ),
    Rule(
        "organ.percussion.other_model", A,
        "Percussion on a non-B3 model: played, the manual gives none",
        "docs/specs/organ-engine.md s3.3.1",
        lambda c: c["perc"] and not _b3(c),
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
        "organ.pipe2", A, "Pipe2: its one word of difference from Pipe1",
        "docs/specs/organ-engine.md s3.1.1",
        lambda c: c["model"] == "Pipe2",
    ),
    Rule(
        "organ.drawbar_morph", N, "Drawbar morphs: decoded, never applied",
        "cbin/organ_preset.rs",
        lambda c: any(morphed(m) for m in c["o"][f"drawbars_{c['ab']}_morph"]),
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
        "piano.release", A, "Key release (every piano layer): engine decay",
        "docs/decisions/D226",
        lambda c: True, "piano_key_up",
    ),
    Rule(
        "piano.level_slew", A, "Piano voice gain ramp: engine envelope, not the SMP slew",
        "piano/smp_unit.rs, render_opts.rs",
        lambda c: True, "piano_slew",
    ),
    Rule(
        "piano.stream_edges", A, "Stroke start and loop seam: not the chip's samples",
        "docs/decisions/D1247",
        lambda c: c["loaded"], "piano_stream_edges",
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
        lambda c: _timbre(c, ("Dyno1", "Dyno2")),
    ),
    Rule(
        "piano.timbre.clav", A, "Clav pickup/EQ rockers: generic contours",
        "cbin/piano_preset.rs",
        lambda c: c["p"]["category"] == "Clav" and c["p"]["timbre_raw"] not in (None, 0),
    ),
    Rule(
        "piano.clav_variation", N, "Clav variation: decoded, unread (effect UNCONFIRMED)",
        "cbin/piano_preset.rs",
        lambda c: c["p"]["category"] == "Clav" and c["p"]["variation"] != 0,
    ),
    Rule(
        "piano.unison", A, "Piano Unison: assumed detunes", "piano.rs",
        lambda c: c["p"]["unison"] > 0, "piano_unison",
    ),
    Rule(
        "piano.dyn_comp", A, "Dyn Comp: assumed curve and compressor", "piano/extra_voice.rs",
        lambda c: c["p"]["dyn_comp"] > 0, "piano_dyn_comp",
    ),
    Rule(
        "piano.string_res", A, "String Resonance: assumed resonators", "docs/decisions/D1262",
        lambda c: c["p"]["string_res"], "piano_string_res",
    ),
    Rule(
        "piano.soft_release", A, "Soft Release: assumed decay time", "piano.rs",
        lambda c: c["p"]["soft_release"],
    ),
    Rule(
        "piano.pedal_noise", A, "Pedal Noise: synthetic noise (heard on pedal edges)", "piano.rs",
        lambda c: c["p"]["pedal_noise"],
    ),
)  # fmt: skip
