"""`arm_farfisa_tabs` on made-up boot logs (no firmware values)."""

import json

import arm_farfisa_tabs as ft
import pytest


def line(address: int, value: int, chip: str = "PNO") -> str:
    return json.dumps({"chip": chip, "dm": hex(address), "w2": hex(value)})


def full_log() -> list[str]:
    return [line(a, i) for i, a in enumerate(ft.ADDRESSES)]


def test_the_last_write_of_the_piano_chip_wins() -> None:
    first = ft.ADDRESSES[0]
    words = ft.last_words([*full_log(), line(first, 9), line(first, 5, "ORG"), line(0x1, 2)])
    assert words[first] == 9
    assert len(words) == 21


def test_a_missing_word_is_an_error() -> None:
    with pytest.raises(ValueError, match="no write"):
        ft.packed(ft.last_words(full_log()[1:]))


def test_main_prints_one_row_per_log_and_the_fingerprint(tmp_path, capsys) -> None:
    log = tmp_path / "boot_log.jsonl"
    log.write_text("\n".join(full_log()) + "\n", encoding="utf-8")
    assert ft.main([str(log)]) == 0
    out = capsys.readouterr().out.splitlines()
    assert len(out) == 2
    expected = ft.fnv1a64(ft.packed(ft.last_words(full_log())))
    assert out[1] == f"fingerprint {expected:#018x}"
