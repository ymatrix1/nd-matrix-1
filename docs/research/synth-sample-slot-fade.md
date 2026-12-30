# Sample octave slots: what a silent slot reads and how a change of slot fades

- **Checked:** 2026-12-29, OS v1.66.
- **Sources (local, never committed):** the factory bank and its samples; the LLE (ARM and SY chip) through `lle_engine_run --trace-sy-store`; `tools/sample_slot_fade_check.py`. Derived values only (D20).
- **Question:** with four octave slots loaded at note on ([sample-pitch-census](sample-pitch-census.md) s8), where does a slot read when it takes over, and what is the shape of the change? Both were `ASSUMED` (OQ80).

## 1. Short answer

| Item | What the SY chip does | Port before |
|---|---|---|
| Ramp at a change | the old slot's gain words go to 0 and the new slot's to its own gain, both in straight lines: `0.004651` of the change per frame, 216 frames (215 full steps and the rest), 4.95 ms | linear, 10 ms |
| Silent slot | its step word is one source frame per SY frame (`0x2000000`) from note on, whatever its zone's rate and the pitch | "as far past its start as the old zone past its own" |
| Unison pan pair | the voice's gain word `+0x08` takes the first word of the pair (`+0x09` the second); `+0x08` is the left output ([sy-smp-audio](sy-smp-audio.md) s4) | the same (`ASSUMED`) |

## 2. Evidence

Each run holds key 48, plays 60 in Legato and lets it go, and reads the voice records `0x92400 + 0x38 k`: gain words `+0x08` / `+0x09` (written at `0x1C0700` every frame) and the step word `+0x2D` (`0x1C06F7`).

| Check, five factory samples | Result | Tag |
|---|---|---|
| Both slots start their ramps on the same frame, one down and one up, at both changes | 5 of 5 | VERIFIED (run) |
| Every frame of a ramp but the last moves `0.004651` of the change (within 1e-3) | 5 of 5 | VERIFIED (run) |
| The three silent slots step one source frame per frame until the first change | 5 of 5 | VERIFIED (run) |
| Unison 1: the own zone's voice has `+0x08 > +0x09`, its neighbour the reverse | 5 of 5 | VERIFIED (run) |

The two slots ramp to their own zones' gains, so their sum stays constant only when the gains are equal.

## 3. Port

`synth/sample_slot.rs`, under the opt-in `--sample-octave-slots-fw` (the ramp and the positions also act on Unison voices under `--sample-unison-fw`):

- The fade is the ramp above.
- A slot that has not played starts `age` source frames past its zone's start, `age` being the SY frames since note on. A slot gone back to goes on from where it was left.

| ASSUMED | Why |
|---|---|
| A silent slot's start includes the Fast Atk offset | not traced |
| A slot left goes on at one source frame per frame from where its ramp ends | the check reads the step word of slots before their first turn |
| Two slots that play the same zone still crossfade, from the one position to the other | a slot is its own SY voice, but the five samples have a zone per octave |
| Unison voices ramp and idle like plain ones | the run with a change of slot had Unison off |
| A non-looped zone read past its end ends the voice, as before | the chip's voice stays allocated |

## Implications

- Off by default, as before. A default needs the D22 guard on the owner's PC.

## Follow-ups

- A Unison change while a note sounds is still not measured (OQ80).

## Reproduce

```bash
cargo build --release -p nord-tools --bin sample_pitch_native --bin lle_engine_run
target/release/sample_pitch_native BACKUP.ns4b target/sample_pitch --limit 40 --keys 48,60
uv run python tools/sample_slot_fade_check.py target/sample_pitch/cases.jsonl target/lledir --slug SLUG
cargo test -p nord-core --lib sample
```

`target/lledir` is the image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6; a blank `arm/eeprom.bin` (`tools/make_program_eeprom.py - - PATH`) is enough.
