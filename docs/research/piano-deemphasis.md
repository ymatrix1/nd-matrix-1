# The de-emphasis of the piano sounds

- **Checked date:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, the 38 `.npno` files of the factory bank. Nothing was checked on hardware and no audio was compared.
- **Question:** [piano-timbre-gain](piano-timbre-gain.md) s7.1 left section 0 of the layer filter open: a ROM row chosen by `[obj + 0x64]`. Who chooses it?

## Result

| Item | Result | Tag |
|---|---|---|
| Source of the row | header byte `0xB5` of the `.npno`: equal to `[obj + 0x64]` on 38 of 38 files, and the core follows a patched byte (0 and 2 on Velvet Grand) | VERIFIED (run) |
| When it is sent | at the sound select, with the timbre off (mode 0): the five words of section 0, `b0, 0, a1, 0, -0` | VERIFIED (run) |
| Edits and pedals | no piano edit id `0x150..0x19D`, `0xD8`, `0xE7`, `0xB4`, `0x1A7` (values 1, 2) nor CC64 / 66 / 67 changes it (Velvet Grand, Clavinet) | EMPIRICAL (one-off run) |
| Row 0 | unity: Clavinet D6, the three harpsichords, Ballad EP1, DigiGrand 1, Hybrid EP | VERIFIED (run) |
| Row 1 | `b0 = 0x3EBACD9F` (0.3649), `a1 = 0x3F229931` (0.6351): grands, uprights, EGrand, DigiGrand 2, DX, Vibraphone, Wurlitzer 2 | VERIFIED (run) |
| Row 2 | `b0 = 0x3E86CB53` (0.2633), `a1 = 0x3F3C9A56` (0.7367): EP1 to EP9, Wurlitzer 1, Marimba | VERIFIED (run) |
| Shape | one pole low-pass, unity at DC, about -3 dB at 3 kHz (row 1) and 2 kHz (row 2) at 43,402 Hz | ASSUMED: the word order of s7.2 |

Read as a de-emphasis of sample data stored with its highs raised, as the SY does per stroke for `.nsmp4` samples ([sample-deemphasis](sample-deemphasis.md)). That reading of the intent is ASSUMED; the words and when they are sent are not.

## Port

`--firmware-piano-deemphasis` (`PianoLayer::firmware_deemphasis`, default off, `piano/deemphasis.rs`): the sum of a layer's sample voices runs through the row of its sound, moved to the host rate by the all-pass substitution of the timbre filter. The modelled pedal noise is added after it. It needs no OS file.

## Reproduce

```bash
uv run --with unicorn python tools/arm_piano_deemphasis.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b"
```

## Implications

- 31 of the 38 factory sounds have row 1 or 2; 315 piano layers in 280 factory programs play one (test `factory_program_census_of_the_rows`). Under the assumptions above, the default render is brighter than the hardware on all of them.
- This is the largest default difference found for the piano by level of spectrum changed. Flipping it needs the owner's approval and a listening check.

## Follow-ups

- Compare a default and a flagged render of one grand note with a hardware clip or the LLE accelerator model ([smp-iir-accelerator](smp-iir-accelerator.md)).
- Re-read the piano brightness notes that measured the default as too bright with this filter in mind.
