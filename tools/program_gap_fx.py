"""FX rules of the feature gap census (`program_gaps.py`).

Context: `f` (one FX block of a sounding layer), `kind` (`organ`, `piano` or `synth`),
`global` (the program stores a GLOBAL flag).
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
        "fx.mod1.wah_pedal", A, "Wah PED at program load: Control Pedal value, not the Rate knob",
        "engine/pedals.rs",
        lambda f: f["mod1_enabled"] and f["mod1_type_raw"] == 9, "wah_ped_rest",
    ),
    _rule(
        "fx.mod1.pump_ped", A, "Pump PED: runs from the rate, not the pedal",
        "engine/program_fx.rs",
        lambda f: f["mod1_enabled"] and f["mod1_type_raw"] == 11, "pump_ped",
    ),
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
        lambda c: c["kind"] != "organ" and _amp(c["f"], 7), "leslie_bus, to_rotary_no_drive",
    ),
    # Compressor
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
    Rule(
        "fx.piano_fx1_place", A, "Piano insert effects hear about 9 dB under the firmware level",
        "docs/decisions/D1621",
        lambda c: c["kind"] == "piano" and (c["f"]["amp_enabled"] or c["f"]["comp_enabled"]),
        "piano_fx1_front",
    ),
    Rule(
        "fx.reverb.piano_routine", A, "Piano reverb: the engine's shared reverb routine",
        "docs/decisions/D1725",
        lambda c: c["kind"] == "piano" and c["f"]["reverb_enabled"], "reverb_piano_routine",
    ),
    Rule(
        "fx.delay.ping_pong", A, "Ping pong on organ units and Analog delay: engine matrix",
        "fx/delay.rs",
        lambda c: _delay(c["f"]) and c["f"]["delay_mode"] & 1 != 0
        and (c["f"]["delay_mode"] & 2 != 0 or c["kind"] == "organ"),
        "delay_ping_pong_analog",
    ),
    Rule(
        "fx.global_flags", N, "Program stores a Compressor/Delay/Reverb GLOBAL flag: ignored",
        "docs/research/program-globals.md", lambda c: bool(c.get("global")), "program_fx_global",
    ),
)  # fmt: skip
