"""FX rules of the feature gap census (`program_gaps.py`).

Context: `f` (one FX block of a sounding layer), `kind` (`organ`, `piano` or `synth`).
`ref` paths are under `crates/nord-core/src/` or `docs/`.
"""

from __future__ import annotations

from program_gap_rule import ASSUMED as A
from program_gap_rule import UNMODELLED as N
from program_gap_rule import Rule, morphed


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
        "fx.mod1.half_rate", A, "A-Pan/Tremolo: LFO at half the firmware rate",
        "docs/decisions/D1215",
        lambda f: _mod1(f, 0, 3) and not f["mod1_clock_sync"], "mod_call_rate",
    ),
    _rule(
        "fx.mod1.apan_sync", N, "A-Pan/Tremolo Master Clock sync: ignored", "fx/mod1_clock.rs",
        lambda f: _mod1(f, 0, 3) and f["mod1_clock_sync"], "mod1_clock",
    ),
    _rule(
        "fx.mod1.wah_sync", N, "RM/A-Wah/Wah clock sync: ignored (hardware UNCONFIRMED)",
        "fx/mod1_clock.rs",
        lambda f: _mod1(f, 4, 9) and f["mod1_clock_sync"],
    ),
    _rule(
        "fx.mod1.pump_sync", A, "Pump synced: assumed duck phase", "fx/fw_pump_clock.rs",
        lambda f: _mod1(f, 10, 11) and f["mod1_clock_sync"], "pump_clock_law",
    ),
    _rule(
        "fx.mod1.wah_pedal", A, "Wah pedal: assumed control pedal routing", "fx/pedals.rs",
        lambda f: f["mod1_enabled"] and f["mod1_type_raw"] == 9,
    ),
    _rule(
        "fx.mod1.rate_morph", N, "Mod 1 rate morph: stored rate kept", "docs/decisions/D1155",
        lambda f: f["mod1_enabled"] and morphed(f["mod1_rate_morph"]), "mod1_rate_morph",
    ),
    # Mod 2
    _rule(
        "fx.mod2.half_rate", A, "Mod 2 (all types): LFO at half the firmware rate",
        "docs/decisions/D1215",
        lambda f: f["mod2_enabled"], "mod_call_rate",
    ),
    _rule(
        "fx.mod2.host_rate", A, "Mod 2 filters at the host rate (1.106x high at 48 kHz)",
        "docs/decisions/D1309",
        lambda f: f["mod2_enabled"], "mod2_fw_rate",
    ),
    _rule(
        "fx.mod2.variation_words", A, "Flanger and Vibe variations: base type's words",
        "docs/decisions/D1267",
        lambda f: f["mod2_enabled"] and f["mod2_type_raw"] in (3, 7),
        "mod2_variation_words",
    ),
    Rule(
        "fx.mod2.unit_words", A, "Mod 2 on synth layers: the piano unit's words",
        "docs/research/fx-mod2-unit-words.md",
        lambda c: c["kind"] == "synth" and c["f"]["mod2_enabled"], "mod2_unit_words",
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
        lambda c: c["kind"] != "organ" and _amp(c["f"], 7), "leslie_bus",
    ),
    _rule(
        "fx.eq.rate", A, "EQ: runs at the host rate, not the unit rate", "docs/decisions/D1179",
        lambda f: _eq(f, "eq_treble_db", "eq_mid_db", "eq_bass_db"),
        "eq_comp_rate, eq_unit_calls",
    ),
    _rule(
        "fx.eq.mid_words", A, "EQ mid gain: default words off by up to 12.5 dB",
        "docs/decisions/D1179a",
        lambda f: _eq(f, "eq_mid_db") and not _amp(f, 8, 9), "eq_word_laws",
    ),
    # Compressor
    _rule(
        "fx.comp.order", A, "Compressor: assumed position and host rate", "fx/amp_tone.rs",
        lambda f: f["comp_enabled"], "compressor_first, eq_comp_rate",
    ),
    _rule(
        "fx.comp.fast", N, "Compressor Fast: ignored", "docs/decisions/D362",
        lambda f: f["comp_enabled"] and f["comp_fast"], "compressor_response",
    ),
    # Delay
    _rule(
        "fx.delay.line", A, "Delay line (every delay): engine storage and level", "fx/delay.rs",
        _delay, "delay_line",
    ),
    _rule(
        "fx.delay.filter_rate", A, "Delay filter (every delay): corners an octave low",
        "docs/research/fx-unit-rates.md",
        _delay, "delay_fb_unit_rate",
    ),
    _rule(
        "fx.delay.analog", A, "Delay Analog: engine tanh and slew", "docs/decisions/D1177",
        lambda f: _delay(f) and f["delay_mode"] & 2 != 0, "delay_analog_fw",
    ),
    _rule(
        "fx.delay.ping_pong", A, "Delay Ping-Pong: engine send matrix", "docs/decisions/D486",
        lambda f: _delay(f) and f["delay_mode"] & 1 != 0, "delay_ping_pong",
    ),
    _rule(
        "fx.delay.fb_ens_vibe_flam", A, "Delay feedback ENS/VIBE/FLAM: engine effects",
        "fx/delay.rs",
        lambda f: _fb(f, 2, 3, 4, 5, 8, 9),
        "delay_fb_ens, delay_fb_vibe, delay_fb_flam",
    ),
    _rule(
        "fx.delay.fb_chorus", A, "Delay feedback CHOR: engine effect", "docs/decisions/D1223",
        lambda f: _fb(f, 6, 7), "delay_fb_chorus",
    ),
    _rule(
        "fx.delay.fb_space", A, "Delay feedback SPACE: engine effect", "docs/decisions/D1227",
        lambda f: _fb(f, 10, 11), "delay_fb_space",
    ),
    # Reverb
    _rule(
        "fx.reverb.spring_color", N, "Spring Dark/Bright: colour ignored", "docs/decisions/D1165",
        lambda f: f["reverb_enabled"] and f["reverb_type_raw"] == 0 and f["reverb_color"] > 0,
        "spring_color",
    ),
    _rule(
        "fx.reverb.multi_bounds", A, "Booth to Cathedral: delay-line bounds rule undecided",
        "docs/decisions/D1243",
        lambda f: f["reverb_enabled"] and f["reverb_type_raw"] >= 1,
        "reverb_sharc_bounds",
    ),
    _rule(
        "fx.reverb.ring_words", A, "Booth to Cathedral: captured, saturated pointer words",
        "docs/research/fx-rvbmulti-bounds.md",
        lambda f: f["reverb_enabled"] and f["reverb_type_raw"] >= 1,
        "reverb_ring_words",
    ),
)  # fmt: skip
