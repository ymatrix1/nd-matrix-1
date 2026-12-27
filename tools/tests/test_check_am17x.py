import check_am17x as c


def _row(name):
    return next(r for r in c.ROWS if r.name == name)


def test_rust_consts_evaluates_sums_shifts_and_skips_the_rest():
    src = (
        "const A: u32 = 0x01C1_4000;\npub const B: u32 = A + 0x184;\n"
        "const C: u32 = 1 << 17;\nconst D: [u8; 2] = [1, 2];\nconst E: u32 = f(3);\n"
    )
    assert c.rust_consts(src) == {"A": 0x01C1_4000, "B": 0x01C1_4184, "C": 1 << 17}


def test_an_address_row_reads_the_captured_instance_and_reports_a_mismatch():
    text = "      0x01C4 1040                0x01E1 2040                  SPIBUF     Buffer\n"
    row = _row("SPI1 SPIBUF")
    assert c.check(row, text, {"SPI1_SPIBUF": 0x01E1_2040}) is None
    assert "source 0x1c41040" in c.check(row, text, {"SPI1_SPIBUF": 0x01C4_1040})
    assert c.check(row, "nothing", {}) == "not found in the manual"
    assert "not found in" in c.check(row, text, {})


def test_an_offset_row_subtracts_the_base():
    text = "  0x01C1 0800-   0x01E2 7800-     MDSTAT0-MDSTAT15 Module Status\n"
    assert c.check(_row("MDSTAT offset"), text, {"MDSTAT": 0x800}) is None


def test_a_bit_row_needs_the_field_line():
    row = _row("ICSTR bit 12 is BB")
    assert c.check(row, "\n   12   BB    Bus busy bit. x\n", {"STR_BB": 0x1000}) is None
    assert c.check(row, "\n   11   BB    Bus busy bit.\n", {"STR_BB": 0x1000})


def test_every_row_with_a_constant_finds_it_in_the_sources():
    for row in c.ROWS:
        if row.const:
            consts = c.read_consts(c.ROOT, row.file)
            assert row.const in consts, row.name


def test_missing_manuals_are_skipped(tmp_path, capsys):
    assert c.main(["--dir", str(tmp_path)]) == 0
    assert capsys.readouterr().out.startswith("SKIPPED")


def test_py_consts_reads_plain_and_tuple_assignments():
    src = "A = 0x10\nB, C = 1, 2\nD = 'x'\ndef f():\n    E = 3\n"
    assert c.py_consts(src) == {"A": 0x10, "B": 1, "C": 2}


def test_device_word_names_are_read_from_the_table():
    src = '(0x01C1_0120, "PSC0 PTCMD", Config),\n(0x6000_0010, "EMIFA CS2 +0x10", Board),'
    assert c.device_words(src) == [(0x01C10120, "PSC0 PTCMD"), (0x60000010, "EMIFA CS2 +0x10")]


def test_a_name_needs_a_data_sheet_line_with_its_address():
    ds = "0x01C1 0120   PTCMD   command\n0x6000 0000   0x61FF FFFF 32M EMIFA async data (CS2)\n"
    assert c.check_word(0x01C10120, "PSC0 PTCMD", ds, "") is None
    assert "0x01C1 0128" in c.check_word(0x01C10128, "PSC0 PTCMD", ds, "")
    assert c.check_word(0x60000010, "EMIFA CS2 +0x10", ds, "") is None
    assert c.check_word(0x62000010, "EMIFA CS2 +0x10", ds, "") == "outside its block"
    assert c.check_word(0x01E260B0, "GPIO DIR8", ds, "B0h  DIR8  direction") is None
    assert c.check_word(0x01E260B0, "GPIO DIR8", ds, "") == "not in the TRM"


def test_the_register_models_resolve_addresses_built_from_i2c_names():
    consts = c.read_consts(c.ROOT, c.REGS)
    assert consts["I2C0_PDIN"] == consts["I2C_BASE"] + consts["I2C_PDIN"]
    assert consts["I2C0_PDIN"] == 0x01C2_2050
