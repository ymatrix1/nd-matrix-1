from pathlib import Path

import lle_pump_clock as lpc
import pytest

R1 = 0x32BC1C
STEP = 12988


def trace_text(word, c0230, c0c70, pointer=None, second=None) -> str:
    lines = []
    for tick, row in enumerate(zip(word, c0230, c0c70, strict=True)):
        values = {
            0xB0164: row[0],
            0xB0166: second[tick] if second else 0,
            0xB0168: 0,
            0xB016A: 0,
            0xB016E: R1,
            0xB0162: pointer[tick] if pointer else 0xB0164,
        }
        lines += [f"{tick} dm pno1 {base:#x}: {value:08x}" for base, value in values.items()]
        lines.append(f"{tick} dm fx1 0xc0230: {row[1]:08x}")
        lines.append(f"{tick} dm fx1 0xc0c70: {row[2]:08x}")
    return "\n".join(lines)


def test_the_word_steps_r1_shr_8_and_the_fx_copies_trail_it():
    word = [0, STEP, STEP, 2 * STEP, 3 * STEP]
    text = trace_text(word, [0, 0, STEP, STEP, 2 * STEP], [0, 0, 0, STEP, STEP])
    got = lpc.summary(lpc.parse_trace(text))
    assert (got["ticks"], got["step"], got["step_law"], got["restarts"]) == (5, STEP, True, [])
    assert got["lags"] == {0xC0230: [0.0, 1.0], 0xC0C70: [1.0, 2.0]}


def test_a_word_off_the_law_and_a_missing_fx_copy_are_reported():
    word = [0, STEP, 2 * STEP + 1]
    got = lpc.summary(lpc.parse_trace(trace_text(word, [0, 0, 0], [0, 0, 0])))
    assert got["step_law"] is False
    assert got["lags"] == {0xC0230: None, 0xC0C70: None}


def test_a_moved_pointer_restarts_the_live_word():
    word = [STEP, 2 * STEP, 2 * STEP, 2 * STEP]
    second = [0, 0, 0, STEP]
    pointer = [0xB0164, 0xB0164, 0xB0166, 0xB0166]
    fx = [STEP, 2 * STEP, 2 * STEP, 0]
    trace = lpc.parse_trace(trace_text(word, fx, fx, pointer, second))
    assert lpc.live_word(trace) == [STEP, 2 * STEP, 0, STEP]
    assert lpc.pointer_changes(trace) == [(0, 0xB0164), (2, 0xB0166)]
    got = lpc.summary(trace)
    assert got["restarts"] == [2] and got["step_law"] is True
    # tick 2 holds the old count and is left out; the FX copy drops at tick 3
    assert got["lags"][0xC0230] == [0.0]
    assert got["fx_restarts"] == {0xC0230: [3], 0xC0C70: [3]}


def test_a_wrap_of_the_word_is_not_a_restart():
    word = [(0x1_0000_0000 - STEP), 0, STEP]
    got = lpc.summary(lpc.parse_trace(trace_text(word, [0, 0, 0], [0, 0, 0])))
    assert got["restarts"] == [] and got["step_law"] is True


def test_a_run_gets_only_its_own_switches():
    base = {"PATH": "p", "NS4_LLE_FX_INSTALL": "1000,25", "NS4_LLE_BOOT_POOLS": "1"}
    off = lpc.environment(base, Path("t"), False, None)
    assert "NS4_LLE_BOOT_POOLS" not in off and "NS4_LLE_FX_INSTALL" not in off
    assert "NS4_LLE_TEMPO_BPM" not in off and off["PATH"] == "p"
    assert off["NS4_LLE_DM_TRACE"] == lpc.TRACE and "NS4_LLE_KEYS" not in off
    assert lpc.TRACE.startswith("pno1:B0164:1,pno1:B0166:1,pno1:B0168:1,pno1:B016A:1")
    keyed = lpc.environment(base, Path("t"), False, None, "60:100:1:2")
    assert keyed["NS4_LLE_KEYS"] == "60:100:1:2"
    on = lpc.environment(base, Path("t"), True, 90.0)
    assert (on["NS4_LLE_BOOT_POOLS"], on["NS4_LLE_TEMPO_BPM"]) == ("1", "90.0")


def test_the_work_directory_holds_the_program(tmp_path):
    src = tmp_path / "src"
    for chip in ("FX", "PNO"):
        (src / chip).mkdir(parents=True)
        (src / chip / "core1_sram.bin").write_bytes(chip.encode())
    (src / "arm").mkdir()
    (src / "arm" / "bank0_CODE.bin").write_bytes(b"c")
    (src / "arm" / "bank0_SRAM.bin").write_bytes(b"s")
    (tmp_path / "p.eeprom").write_bytes(b"e")
    (tmp_path / "log").write_bytes(b"l")
    world = lpc.work_dir(src, tmp_path / "p.eeprom", tmp_path / "log", tmp_path / "out")
    assert (world / "arm" / "eeprom-organ.bin").read_bytes() == b"e"
    assert (world / "boot_log.jsonl").read_bytes() == b"l"
    assert (world / "PNO" / "core1_sram.bin").read_bytes() == b"PNO"


def test_the_keyboard_sync_bits_are_read_from_the_global_block():
    program = bytearray(lpc.apr.HEADER + 8)
    program[lpc.apr.HEADER + 5] = 0b0001_0111
    assert lpc.kbd_sync(bytes(program)) == 2


def test_the_census_counts_synced_mod1_of_sounding_layers_only():
    pump = {"mod1_enabled": True, "mod1_clock_sync": True, "mod1_type_raw": 10}
    free = {"mod1_enabled": True, "mod1_clock_sync": False, "mod1_type_raw": 11}
    program = {"piano": {"fx_a": pump, "fx_b": pump}, "synth": {"fx_a": free}}
    views = {"organ": (0, 0), "piano": (1, 0b001), "synth": (1, 0b001)}
    assert lpc.synced_mod1_types(program, views) == {10}
    off = views | {"piano": (0, 0b011)}
    assert lpc.synced_mod1_types(program, off) == set()
    got = lpc.census([(2, {10}), (0, {0}), (2, set())])
    assert got["all"] == {2: 2, 0: 1}
    assert got["synced PUMP"] == {2: 1} and got["synced Mod 1"] == {2: 1, 0: 1}


def test_a_key_script_run_does_not_write_pins():
    plain = lpc.command(Path("g"), Path("w"), 1500, Path("p"), None, Path("v"))
    keyed = lpc.command(Path("g"), Path("w"), 1500, Path("p"), "60:100:1:2", Path("v"))
    assert plain[plain.index("--wav") + 1] == "v"
    assert "--write" in plain and "--check" not in plain
    assert "--check" in keyed and "--write" not in keyed


def test_a_run_must_finish_and_trace_every_tick():
    trace = {lpc.PNO_POINTER: [1, 1]}
    lpc.check_run(0, trace, 2, None)
    lpc.check_run(1, trace, 2, "60:100:1:2")
    for code, ticks, keys in ((1, 2, None), (2, 2, "k"), (0, 3, None)):
        with pytest.raises(RuntimeError):
            lpc.check_run(code, trace, ticks, keys)


def test_only_post_boot_writes_to_the_clock_words_are_listed():
    posts = "pass dm_addr word2 value\n0 0xB016E 002EB54F 1e-39\n33 0xB0166 00000000 0e0\n"
    posts += "33 0xB0162 000B0166 1e-39\n40 0xB2F26 00026000 1e-40\n"
    assert lpc.arm_writes(posts) == [(33, 0xB0166, 0), (33, 0xB0162, 0xB0166)]


def test_linked_stages_are_counted():
    posts = "\n".join(f"0 0x{a:X} {v:08X} 0" for a, v in ((0xB6400, 0x120630), (0xB6401, 1)))
    assert lpc.stages(posts) == 1
    assert lpc.stages("") == 0


def test_the_patched_keyboard_sync_value_reads_back():
    program = bytes(lpc.apr.HEADER + 8)
    for value in (0, 1, 2):
        assert lpc.kbd_sync(lpc.patch_kbd_sync(program, value)) == value
    with pytest.raises(ValueError):
        lpc.patch_kbd_sync(program, 3)


def test_the_standins_can_be_left_out():
    env = lpc.environment({}, Path("t"), False, None, standins=False)
    assert "NS4_LLE_STRIP_TX" not in env and "NS4_LLE_CORE_ALIAS" not in env


def test_a_long_program_name_is_cut_to_the_record():
    assert lpc.record_name("Calling Whl") == "Calling Whl"
    assert lpc.record_name("x" * 40) == "x" * 23
