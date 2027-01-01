import synth_layer_pan_place as place


def report(left: float, right: float) -> str:
    lines = [
        f"probe fx1:{base + i:#x}+1: peak {left if i % 2 == 0 else right:.6f}, x"
        for base in place.BLOCKS.values()
        for i in range(place.VOICE_WORDS)
    ]
    return "\n".join(lines + ["rwatch pno2:0xc1390+2: 1 load sites"])


def test_reports_are_parsed():
    peaks = place.parse_probes(report(0.5, 0.25))
    assert len(peaks) == 3 * place.VOICE_WORDS
    assert place.sides(peaks, place.BLOCKS["pno2"]) == (0.5, 0.25)
    assert place.parse_readers(report(0.5, 0.25)) == {"pno2": 1}


def test_a_silent_left_side_at_the_fx_input_means_the_pan_is_ahead_of_it():
    centre = place.parse_probes(report(0.28, 0.28))
    right = place.parse_probes(report(0.0, 0.37))
    assert all(place.panned_at_entry(centre, right).values())
    assert not any(place.panned_at_entry(centre, centre).values())
    silent = place.parse_probes(report(0.0, 0.0))
    assert not any(place.panned_at_entry(centre, silent).values())


def test_the_command_probes_every_voice_word_and_holds_the_chord():
    tail = place.command_tail()
    assert tail.count("--probe") == 3 * place.VOICE_WORDS
    assert tail.count("--rwatch") == 3
    assert tail.count("--note-on") == len(place.NOTES)
