# Sounding voices through a program change

- **Checked:** 2026-12-27, OS v1.66.
- **Sources (local, never committed):** the booted ARM in the Unicorn harness; factory programs `Smooth Lead` (synth) and `Pinky Lead` (two pianos and a synth); `tools/arm_program_switch.py`; the manual (v1.6X, p.7).
- **Question:** what does the firmware do to sounding voices when the program changes (manual audit gap)?

## Run

Key 60 down, MIDI Program Change while it is held, key up. Voice words are `0xC1DC0..0xC1DFF`.

```bash
uv run --with unicorn python tools/arm_program_switch.py target/fw_unpacked/bank0_CODE.bin \
  target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program PinkyLead.ns4p
```

| Program | Voice words written by the key and released at key up | Written by the program change | Status |
|---|---|---|---|
| `Smooth Lead` | PNO core 2 `0xC1DCC`, `0xC1DCD` | none of them | VERIFIED (run) |
| `Pinky Lead` | ORG core 1 `0xC1DCC`, `0xC1DCD`; PNO core 2 `0xC1DCD` | none of them (it writes idle slots) | VERIFIED (run) |

So the change sends no release, kill or new parameters to a sounding voice, and the release at key up is the ordinary one.

## The second parameter set

Once a key has been played, the program load writes a different set of DSP addresses than before any key: more words on every chip, and FX core 2 where it had written FX core 1. Together with the second lane of LFO words ([synth-lfo-law](synth-lfo-law.md) section 4) this reads as the new program going into a second set while old voices and tails run on the first. **EMPIRICAL** (address sets compared, meaning of the words not decoded).

## Not determined

| Item | State |
|---|---|
| Which of the voice words is a piano, a sample or a synth voice | not identified. That piano and sample voices behave the same is ASSUMED from this run and the manual |
| What a third change does while two sets sound | not run; the engine keeps one older bank |
| A change that turns a layer off | not run |

## Implications

- Engine: a new sound bank no longer stops the voices that read the old one (`PianoLayer::replace_sound`, `SynthLayer::replace_sample`); `--legacy-sound-change-cut` restores the cut. Synth voices that play no sample still end at a sample change: kept, they would take the new program's oscillator, which the firmware does not do (step at the change on `FM Cloud Whl` 0.735 to 0.862 in `stress_sweep` when they were kept).
- A layer that the new program turns off is not rendered, so its old voices are not heard. Not changed.
- **Not ported:** old voices and tails keeping their old **parameters**. `apply_program` still applies the new levels, filters and effects to what is sounding, which is the larger source of jumps at a program change. The firmware's second set points to keeping a second copy of the layers and effects until the old voices end.

## Follow-ups

- Decode which words of the second set belong to which layer, then design the parameter side.
