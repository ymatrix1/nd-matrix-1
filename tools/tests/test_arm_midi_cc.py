from arm_midi_cc import RULES, Hit, merge, nrpn_bytes, scaled, signed, write_csv


def test_scaled_matches_the_thresholds_seen_on_the_firmware():
    # organ model 0..=5 and piano unison 0..=3
    assert [scaled(v, 0, 5) for v in (21, 22, 63, 64, 127)] == [0, 1, 2, 3, 5]
    assert [scaled(v, 0, 3) for v in (31, 32, 64, 96)] == [0, 1, 2, 3]
    assert scaled(64, 1, 30) == 16
    assert scaled(100, -64, 63) == 36


def test_signed_cells_and_nrpn_bytes():
    assert signed(0xFFFFFFFF) == -1
    assert signed(7) == 7
    assert nrpn_bytes(2, 16, 64) == bytes([0xB0, 99, 2, 0xB0, 98, 16, 0xB0, 6, 0, 0xB0, 38, 64])


def test_rows_merge_without_duplicates_and_write_as_csv(tmp_path):
    rows: dict[tuple[str, int], str] = {}
    hit = Hit(0x166, "Edt_Org_kModel", 1)
    merge(rows, "nrpn", 2 << 7 | 16, [hit, hit])
    merge(rows, "cc", 13, [Hit(0xB1, "Edt_OrgCom_kLayerLevelOrgA", 100)])
    path = tmp_path / "m.csv"
    write_csv(path, rows)
    assert path.read_text(encoding="utf-8").splitlines() == [
        "kind,number,parameters",
        "cc,13,0xb1 Edt_OrgCom_kLayerLevelOrgA",
        "nrpn,2:16,0x166 Edt_Org_kModel",
    ]


def test_data_entry_rules_cover_both_orders():
    order = [[c for c, _ in messages if c in (6, 38)] for _, messages, want in RULES if want]
    assert order == [[38], [6]]
