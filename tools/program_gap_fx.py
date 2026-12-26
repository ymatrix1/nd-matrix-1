"""FX rules of the feature gap census (`program_gaps.py`).

Context: `f` (one FX block of a sounding layer), `kind` (`organ`, `piano` or `synth`).
`ref` paths are under `crates/nord-core/src/` or `docs/`.
"""

from __future__ import annotations

from program_gap_rule import ASSUMED as A
from program_gap_rule import UNMODELLED as N
from program_gap_rule import Rule


def _mod1(f: dict, lo: int = 0, hi: int = 11) -> bool:
    return f["mod1_enabled"] and lo <= f["mod1_type_raw"] <= hi


def _amp(f: dict, *modes: int) -> bool:
    return f["amp_enabled"] and (f["amp_type_new"] & 0xF) in modes


def _eq(f: dict, *keys: str) -> bool:
    """The engine zeroes the EQ while the Amp/EQ section is off."""
    return f["amp_enabled"] and any(f[k] != 0 for k in keys)


def _delay(f: dict) -> bool:
    return f["delay_enabled"]


def _fb(f: dict, *types: int) -> bool:
    return f["delay_enabled"] and f["delay_fb_fx_type"] in types


def _rule(key: str, status: str, label: str, ref: str, test, optin: str = "") -> Rule:
    return Rule(key, status, label, ref, lambda c: test(c["f"]), optin)


FX_RULES = (
    # Mod 1
    _rule(
        "fx.mod1.wah_sync", N, "RM/A-Wah/Wah clock sync: ignored (hardware UNCONFIRMED)",
        "fx/mod1_clock.rs",
        lambda f: _mod1(f, 4, 9) and f["mod1_clock_sync"],
    ),
    _rule(
        "fx.mod1.wah_pedal", A, "Wah pedal: assumed control pedal routing", "fx/pedals.rs",
        lambda f: f["mod1_enabled"] and f["mod1_type_raw"] == 9,
    ),
    # Mod 2
    # Amp and EQ
    Rule(
        "fx.amp.cabinet", A, "Amp cabinet on synth layers: the organ unit's response",
        "docs/decisions/D1248",
        lambda c: c["kind"] == "synth" and _amp(c["f"], 1, 2, 3, 4, 5, 6),
        "synth_cab",
    ),
    Rule(
        "fx.amp.to_rotary", A, "To Rotary on piano/synth: engine rotary and drive",
        "fx/amp_eq.rs, engine/mix.rs",
        lambda c: c["kind"] != "organ" and _amp(c["f"], 7), "leslie_bus",
    ),
    # Compressor
    _rule(
        "fx.comp.order", A, "Compressor: assumed position (synth units also at the host rate)",
        "fx/amp_tone.rs",
        lambda f: f["comp_enabled"], "compressor_first",
    ),
    # Delay
    _rule(
        "fx.delay.line", A, "Delay line (every delay): engine storage and level", "fx/delay.rs",
        _delay, "delay_line",
    ),
    _rule(
        "fx.delay.analog", A, "Delay Analog: engine tanh and slew", "docs/decisions/D1177",
        lambda f: _delay(f) and f["delay_mode"] & 2 != 0, "delay_analog_fw",
    ),
    _rule(
        "fx.delay.fb_flam", A, "Delay feedback FLAM: engine effect",
        "fx/delay.rs",
        lambda f: _fb(f, 8, 9), "delay_fb_flam",
    ),
    # Reverb
    _rule(
        "fx.reverb.multi_bounds", A, "Booth to Cathedral: delay-line bounds rule undecided",
        "docs/decisions/D1243",
        lambda f: f["reverb_enabled"] and f["reverb_type_raw"] >= 1,
        "reverb_sharc_bounds",
    ),
)  # fmt: skip
