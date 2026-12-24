import arm_piano_unison as au
import arm_smp_slew_init as si


def test_step_and_level_words_keep_the_send_order():
    words = [(0x9251D, 0x80000000), (0x9251E, 0x3F000000), (0x92529, 0x40000000)]
    words.append((0x9252A, 0x3E800000))
    assert au.step_ratios(words) == [0.5, 0.25]
    assert au.levels(words) == [0.5, 0.25]


def test_pan_pairs_need_consecutive_addresses_and_pan_values():
    words = [
        (0x93000, 0x5A000000),
        (0x93001, 0x26000000),
        (0x93010, 0x26000000),
        (0x93012, 0x5A000000),
        (0x93020, 0x70000000),
        (0x93021, 0x12345678),
        (0x93030, 0x26000000),
        (0x93031, 0x5A000000),
    ]
    assert au.pan_pairs(words) == [(0x5A, 0x26), (0x26, 0x5A)]


def test_pan_targets_names_the_record_fields_of_the_pan_words() -> None:
    address = si.addr(80, 19)
    words = [(address, 0x5A000000), (address + 1, 0x26000000), (address + 2, 123)]
    assert au.pan_targets(words) == [(80, 19), (80, 20)]
