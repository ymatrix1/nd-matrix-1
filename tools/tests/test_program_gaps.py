import json

import program_gap_fx
import program_gap_rule
import program_gap_synth
import program_gap_voices
import program_gaps as pg

STILL = {"wheel": 0.0, "aftertouch": 0.0, "ctrl_pedal": 0.0}
MOVED = {"wheel": 0.5, "aftertouch": 0.0, "ctrl_pedal": 0.0}
LAYER_BITS = {
    "organ_a": 0,
    "organ_b": 1,
    "piano_a": 2,
    "piano_b": 3,
    "synth_a": 4,
    "synth_b": 5,
    "synth_c": 6,
}


def fx(**kw):
    base = {
        "mod1_enabled": False,
        "mod1_type_raw": 0,
        "mod1_clock_sync": False,
        "mod1_rate_morph": STILL,
        "mod2_enabled": False,
        "mod2_type_raw": 0,
        "amp_enabled": False,
        "amp_type_new": 0,
        "eq_treble_db": 0.0,
        "eq_mid_db": 0.0,
        "eq_bass_db": 0.0,
        "comp_enabled": False,
        "comp_fast": False,
        "delay_enabled": False,
        "delay_mode": 0,
        "delay_fb_fx_type": 0,
        "reverb_enabled": False,
        "reverb_type_raw": 0,
        "reverb_color": 0,
    }
    return {**base, **kw}


def synth(**kw):
    base = {
        "osc_mode": "Analog",
        "osc_category": 0,
        "osc_wave": 2,
        "detune": 0.0,
        "pitch_fine_cents": 0,
        "pitch_coarse_semi": 0,
        "unison": 0,
        "mono": False,
        "legato": False,
        "glide": 0.0,
        "raw": {"smp_dynamic": 0, "filter_type": 0},
        "filter_on": False,
        "filter_drive": 0.0,
        "filter_env_amount": 0.0,
        "filter_model": "Lp24",
        "osc_env_amount": 0.0,
        "osc_env_to_pitch": False,
        "osc_env_velocity": False,
        "lfo_dest": "Off",
        "lfo_amount": 0.0,
        "lfo_mst_clk": False,
        "vibrato_mode": 0,
        "vibrato_amount": 5.0,
        "arp_enabled": False,
        "arp": {"mode": 0, "direction": 0, "zigzag": False, "kb_sync": False, "range": 0},
        "pattern": {"enabled": False},
    }
    return {**base, **kw}


def piano(**kw):
    base = {
        "category": "Grand",
        "timbre": "Off",
        "timbre_raw": 0,
        "variation": 0,
        "unison": 0,
        "dyn_comp": 0,
        "string_res": False,
        "soft_release": False,
        "pedal_noise": False,
    }
    return {**base, **kw}


def record(*layers, organ=None, synth_a=None, piano_a=None, synth_fx=None, sustain=False):
    """A program whose scene I sounds `layers`."""
    mask = sum(1 << LAYER_BITS[n] for n in layers)
    o = {
        "model": "B3",
        "model_b": "Vox",
        "b3_bass_a": False,
        "b3_bass_b": False,
        "percussion_on": False,
        "percussion_on_b": False,
        "vibrato_on": False,
        "vibrato_on_b": False,
        "rotary_enabled": False,
        "drawbars_a_morph": [STILL] * 9,
        "drawbars_b_morph": [STILL] * 9,
        "fx": fx(),
    }
    return {
        "entry": "Program/Bank A/Test.ns4p",
        "routing": {"exact_masks": [mask, 0]},
        "sounds": {
            "piano_a": {"loaded": True},
            "piano_b": {"loaded": True},
            "synth_a": {"loaded": True},
            "synth_b": {"loaded": True},
            "synth_c": {"loaded": True},
            "piano_a_class": 1,
            "piano_b_class": 1,
        },
        "program": {
            "organ": {**o, **(organ or {})},
            "piano": {
                "layer_a": piano_a or piano(),
                "layer_b": piano(),
                "fx_a": fx(),
                "fx_b": fx(),
            },
            "synth": {
                "layer_a": synth_a or synth(),
                "layer_b": synth(),
                "layer_c": synth(),
                "fx_a": synth_fx or fx(),
                "fx_b": fx(),
                "fx_c": fx(),
            },
            "global": {"synth_sustain": [sustain, False, False]},
        },
    }


def keys(rec):
    return {r.key for _, r in pg.hits(rec)}


def test_morphed_needs_a_controller_amount():
    assert program_gap_rule.morphed(MOVED)
    assert not program_gap_rule.morphed(STILL) and not program_gap_rule.morphed(None)


def test_rule_keys_are_unique_and_statuses_are_known():
    rules = [r for group in pg.AREAS.values() for r in group]
    assert len({r.key for r in rules}) == len(rules)
    assert {r.status for r in rules} <= {program_gap_rule.ASSUMED, program_gap_rule.UNMODELLED}
    assert pg.AREAS["synth"] is program_gap_synth.SYNTH_RULES
    assert pg.AREAS["fx"] is program_gap_fx.FX_RULES
    assert pg.AREAS["organ"] is program_gap_voices.ORGAN_RULES


def test_silent_layers_are_not_counted():
    rec = record("piano_a", synth_a=synth(osc_mode="Fm"))
    assert "synth.osc.fm" not in keys(rec)
    assert "synth.osc.fm" in keys(record("synth_a", synth_a=synth(osc_mode="Fm")))


def test_organ_rules_use_the_layer_flags():
    rec = record("organ_b", organ={"percussion_on": True, "vibrato_on_b": True})
    found = keys(rec)
    assert "organ.vibrato.vox" in found and "organ.percussion.other_model" not in found
    rec = record("organ_a", organ={"percussion_on": True, "drawbars_a_morph": [MOVED] * 9})
    assert {"organ.percussion.b3", "organ.drawbar_morph"} <= keys(rec)


def test_synth_stage_waves_drop_unison_and_others_keep_it():
    stage = synth(osc_category=6, osc_wave=0, unison=2)
    assert "synth.unison.stage" in keys(record("synth_a", synth_a=stage))
    saw = synth(unison=2)
    found = keys(record("synth_a", synth_a=saw))
    assert "synth.unison.level" in found and "synth.unison.stage" not in found
    assert program_gap_synth.stage(synth(osc_category=5, osc_wave=9))
    assert not program_gap_synth.stage(synth(osc_category=3, osc_wave=1))


def test_unison_on_a_sample_layer_is_its_own_gap_closed_by_the_firmware_pitch():
    sample = synth(osc_mode="Sample", unison=2)
    found = keys(record("synth_a", synth_a=sample))
    assert "synth.unison.sample" in found and "synth.unison.level" not in found
    assert "synth.unison.sample" not in keys(record("synth_a", synth_a=synth(osc_mode="Sample")))
    rule = next(r for r in program_gap_synth.SYNTH_RULES if r.key == "synth.unison.sample")
    assert rule.optin == "sample_pitch_fw"


def test_sample_layers_ignore_glide_vibrato_and_legato():
    s = synth(osc_mode="Sample", glide=3.0, legato=True, vibrato_mode=1)
    assert {
        "synth.glide.sample",
        "synth.vibrato.sample",
        "synth.legato.sample",
        "synth.sample.pitch",
    } <= keys(record("synth_a", synth_a=s))


def test_lfo_to_osc_ctrl_reaches_pulses_only_on_analog():
    saw = synth(lfo_dest="OscCtrl", lfo_amount=0.3)
    assert "synth.lfo.ctrl" in keys(record("synth_a", synth_a=saw))
    pulse = synth(lfo_dest="OscCtrl", lfo_amount=0.3, osc_wave=3)
    assert "synth.lfo.ctrl" not in keys(record("synth_a", synth_a=pulse))


def test_sustain_pedal_counts_the_layer_bit():
    assert "synth.sustain_pedal" in keys(record("synth_a", sustain=True))
    assert "synth.sustain_pedal" not in keys(record("synth_a"))


def test_fx_rules_follow_the_block_of_a_sounding_layer():
    block = fx(delay_enabled=True, delay_mode=3, eq_mid_db=2.0, amp_enabled=True, amp_type_new=7)
    found = keys(record("synth_a", synth_fx=block))
    assert {
        "fx.delay.line",
        "fx.delay.analog",
        "fx.delay.ping_pong",
        "fx.eq.rate",
        "fx.eq.mid_words",
        "fx.amp.to_rotary",
    } <= found
    assert "fx.delay.line" not in keys(record("piano_a", synth_fx=block))
    off = fx(eq_mid_db=2.0)
    assert "fx.eq.rate" not in keys(record("synth_a", synth_fx=off))


def test_mod2_on_a_synth_layer_borrows_the_piano_words():
    block = fx(mod2_enabled=True)
    assert "fx.mod2.unit_words" in keys(record("synth_a", synth_fx=block))
    rec = record("piano_a")
    rec["program"]["piano"]["fx_a"] = block
    found = keys(rec)
    assert "fx.mod2.half_rate" in found and "fx.mod2.unit_words" not in found


def test_osc_env_velocity_counts_only_where_the_envelope_reaches_osc_ctrl():
    def found(**kw):
        s = synth(osc_env_amount=0.5, osc_env_velocity=True, **kw)
        return keys(record("synth_a", synth_a=s))

    assert "synth.osc_env.ctrl_velocity" in found(osc_mode="Wavetable")
    assert "synth.osc_env.ctrl_velocity" not in found(osc_mode="Analog")
    assert "synth.osc_env.ctrl_velocity" not in found(osc_mode="Fm", osc_env_to_pitch=True)


def test_mod2_variations_and_no_gap_for_the_default_reverb_words():
    for raw, expected in ((2, False), (3, True), (7, True)):
        block = fx(mod2_enabled=True, mod2_type_raw=raw)
        assert ("fx.mod2.variation_words" in keys(record("synth_a", synth_fx=block))) is expected
    # the firmware pointer words are the default (D1330), so no program lists them
    block = fx(reverb_enabled=True, reverb_type_raw=1)
    assert "fx.reverb.ring_words" not in keys(record("synth_a", synth_fx=block))


def test_ladder24_filter_envelope_runs_the_firmware_law():
    for model, expected in (("Lp24", True), ("Ladder24", False)):
        s = synth(filter_on=True, filter_env_amount=0.5, filter_model=model)
        assert ("synth.filter.env_amount" in keys(record("synth_a", synth_a=s))) is expected


def test_borrowed_fx_rows_count_synth_blocks_only():
    block = fx(amp_enabled=True, amp_type_new=1, mod2_enabled=True)
    borrowed = {"fx.amp.cabinet", "fx.mod2.unit_words"}
    assert borrowed <= keys(record("synth_a", synth_fx=block))
    piano_rec = record("piano_a")
    piano_rec["program"]["piano"]["fx_a"] = block
    assert not borrowed & keys(piano_rec)
    assert not borrowed & keys(record("organ_a", organ={"fx": block}))


def test_labels_and_opt_ins_match_what_main_ships():
    rules = {rule.key: rule for area in pg.AREAS.values() for rule in area}
    assert rules["synth.sustain_pedal"].ref == "docs/decisions/D97a"
    assert "app and plugin: on" in rules["synth.sustain_pedal"].label
    assert rules["synth.arp.walk"].optin.startswith("synth_arp_step_law")


def test_arp_kb_sync_is_engine_logic():
    arp = {"mode": 0, "direction": 0, "zigzag": False, "kb_sync": True, "range": 0}
    s = synth(arp_enabled=True, arp=arp)
    assert "synth.arp.walk" in keys(record("synth_a", synth_a=s))


def test_analyze_ranks_by_programs_then_uses():
    recs = [
        record("synth_a", synth_a=synth(osc_mode="Fm")),
        record("synth_a", "synth_b"),
        record("piano_a"),
    ]
    out = pg.analyze(recs)
    rows = {r["key"]: r for r in out["rules"]}
    assert rows["synth.envelope.rates"]["programs"] == 2
    assert rows["synth.envelope.rates"]["uses"] == 3
    assert rows["synth.osc.fm"]["programs"] == 1
    counts = [(r["programs"], r["uses"]) for r in out["rules"]]
    assert counts == sorted(counts, key=lambda x: (-x[0], -x[1]))
    assert out["with_gap"] == 3 and out["with_unmodelled"] == 1
    assert out["areas"]["synth"] == {"programs_using": 2, "with_gap": 2, "with_unmodelled": 1}


def test_main_writes_counts_and_no_program_names(tmp_path):
    lines = tmp_path / "sweep.jsonl"
    lines.write_text("note\n" + json.dumps(record("piano_a", "synth_a")) + "\n", "utf-8")
    data, doc = tmp_path / "gaps.json", tmp_path / "gaps.md"
    args = ["--jsonl", str(lines), "--data", str(data), "--doc", str(doc)]
    assert pg.main([*args, "--checked", "2026-01-01"]) == 0
    assert json.loads(data.read_text("utf-8"))["programs"] == 1
    text = doc.read_text("utf-8")
    assert "**Checked:** 2026-01-01" in text and "`piano.release`" in text
    assert "Test.ns4p" not in text + data.read_text("utf-8")


def test_dyno_timbres_name_the_firmware_timbre_switch():
    rules = {r.key: r for r in program_gap_voices.PIANO_RULES}
    dyno = rules["piano.timbre.dyno"]
    for name in ("Dyno1", "Dyno2"):
        assert dyno.test({"p": {"category": "Electric", "timbre": name}})
    assert dyno.optin == rules["piano.timbre"].optin == "piano_timbre_gain"


def test_rules_for_behaviour_already_checked_against_the_firmware_are_gone():
    # Tune: D1304. SHAPE triangle word: synth-shape-saw.md s2. Gate hardness: the DSP edge is
    # fixed and no Range word reaches it (gate-float-consumer.md s3).
    keys = {r.key for r in program_gap_synth.SYNTH_RULES}
    assert keys.isdisjoint({"synth.tune", "synth.osc.shape_tri", "synth.arp.gate_hardness"})
