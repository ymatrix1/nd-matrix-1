# Synth Mono / Legato: what the firmware does

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `target/fw_unpacked/bank0_CODE.bin` and `bank0_SRAM.bin` in the Unicorn harness (`tools/arm_voice_mode.py`), factory programs from `.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b` with the layer A voice bits patched, and the LLE (`lle_golden --scenario pno-key`, PNO core 2 synth tap).
- **Question:** For a synth layer in Mono or Legato, what are the note priority, the envelope retrigger rule and the glide rule between notes? Bean `ns4-cog8` (audit G24). [synth-voice-control](synth-voice-control.md) had not recovered them.

## 1. What differs between Mono and Legato

Strip words of synth layer A, posted at program load and by the voice mode edit (`arm_voice_mode.py strip`, value cell in Q16.16):

| Mode | `DM(0xE0039)`, `DM(0xE003A)` | `DM(0xE0024)` |
|---|---|---|
| Poly | `0x80000000` | `0` |
| Mono | `0` | `0` |
| Legato | `0` | `1` |

The key status words are identical in Mono and Legato for every sequence of section 2. So the single fact the DSP gets about Legato is `DM(0xE0024) = 1`.

On PNO core 2 a load watch (`NS4_LLE_DM_RWATCH=pno2:e0024:1:2000000`, 16,000 passes) records two readers, pc `0x12098e` and `0x1209da`, both in the glide block ([synth-glide-law](synth-glide-law.md) names pc `0x1209e0`). No other code path of that run reads it.

## 2. Priority

`arm_voice_mode.py keys`. Sequences press keys out of pitch order. A key status word is `status << 24 | (note - 60) << 16 | velocity byte << 8 | code`; status `0B` = down, `08` = up.

| Priority | A new key | Release of the sounding key with keys still held | Velocity byte of that word |
|---|---|---|---|
| Off | always sounds | back to the **previously pressed** held key | of the **last pressed** key (unchanged) |
| Low | sounds only if lower than every held key | the lowest held key | that key's own |
| High | sounds only if higher than every held key | the highest held key | that key's own |

- Releasing a held key that is not sounding sends nothing.
- Mono and Legato give the same table.
- Example, priority Off: press 67 (velocity 100), 60 (80), 64 (60), then release 64. The word is note 60 with velocity byte `0x9d` (the byte of velocity 60). Release 60: note 67, `0x9d`.

## 3. Envelopes

In both modes, with keys overlapping, the firmware sends an **in-place update** of the same voice: status stays `0B`, code `0x40`, no release word in between. The same holds for the return to a held key. A detached note sends `08` (release) and later `0B` with code `0x40` on the same voice.

The retrigger rule itself is **not settled**:

- The ARM cannot make Mono and Legato envelopes differ through these words.
- On PNO core 2 the Legato word reaches only the glide block, so the envelope code cannot branch on it through `DM(0xE0024)`.
- The LLE synth tap is taken before the amp envelope: with decay 50 the level stays flat for the whole note and after release, so it cannot show a restart.
- The manual says (p.35) Legato does not retrigger. If that holds, and the DSP cannot tell the modes apart at the envelope, plain Mono would not retrigger an analog envelope either. This is an inference, not a measurement, and the engine is not changed on it.

**Missing:** the DSP code that starts the amp, filter and oscillator envelopes from a key status word, or a hardware recording of overlapping notes in Mono and in Legato with a slow attack. Readers of the ADR strip words on PNO core 2, found with the same load watch on `DM(0xE001A..0xE0022)`: per pass at pc `0x127222..0x1272a5`, and a few times per run at pc `0x1205ed..0x1207f2`. Neither block was decoded.

Sample voices: the ARM voice update branches on a per-event type (2 = Legato with a key already held, 1 otherwise) near `0xC01E251C`; the type 1 path restarts voices that hold sample records. This is read from the listing only. The harness run with a bound sample produced no words for an overlapping key in either mode, so it is **ASSUMED**, not verified.

## 4. Glide

LLE pitch of the PNO core 2 synth tap, glide knob 90, notes 48 and 72, filter and vibrato off:

| Case | Mono | Legato |
|---|---|---|
| Detached (48 released before 72) | glides 131 Hz to 523 Hz | **jumps** to 523 Hz |
| Overlapping (48 held) | glides | glides |

This is the engine's existing rule (`SynthLayer::trigger_voice`: Mono glides on every note, Legato only between overlapping notes), now VERIFIED. The speed law is [synth-glide-law](synth-glide-law.md).

## 5. The pedals

`arm_voice_mode.py pedal` (the same patched program, plus CC64 and CC66). In the cases below 67 and then 60 are held, so 60 sounds under Off and Low and 67 under High.

| Case | Firmware, Mono and Legato alike | Tag |
|---|---|---|
| A key the pedal holds | still counts for priority: a pedal-held 60 keeps a new 72 silent under Low, a pedal-held 72 keeps a new 60 silent under High | VERIFIED (run) |
| Release of the sounding key under the pedal | nothing until the pedal moves | VERIFIED (run) |
| Pedal up from **full** (127), priority **Off** | the voice is released and **does not return** to 67. 67 stays known: a later key press and release goes back to it | VERIFIED (run) |
| Pedal up from half (64), priority Off | returns to 67 | VERIFIED (run) |
| Full then half then up; half then full then up | returns; does not return. The level before the lift decides | VERIFIED (run) |
| Sostenuto release, priority Off | returns to 67 | VERIFIED (run) |
| Sostenuto holds 67, full pedal lift releases the sounding 60, priority Off | releases the voice although 67 is sostenuto-held; the later sostenuto release sends nothing | VERIFIED (run, `sostenuto-other`) |
| Latched sostenuto (pressed on a full pedal), priority Off | the pedal lift sends nothing; the **sostenuto release** releases the voice without returning, as a full lift. Low returns | VERIFIED (run, `latched`) |
| Latched, then the pedal to half, then up (`latched-half`), priority Off | as `latched`: the sostenuto release releases without returning | VERIFIED (run) |
| Arp Gate mode (`pedal --arp-gate`) | the same key words as above in every `pedal` sequence (the High-priority script below was not run with the Gate) | VERIFIED (run) |
| Full pedal up, priority Low | returns to the lowest key still held | VERIFIED (run) |
| Full pedal up, priority High, sounding key released under the pedal | returns (run with 60 then 67) | VERIFIED (run, script below) |

Why the full pedal differs: the ARM's last voice stage stores a "pedal full" flag from the pedal state call (`0xC01E8978`: set only above the half level), and the key manager sends the released-note list **before** it sends the new pedal state (`0xC00C7160`), so the flag is still set while the list is processed (`0xC01EC358`). Static read plus the runs above; the path from the flag to the missing return was not traced instruction by instruction.

The High row's run:

```bash
uv run --with unicorn python - <<'EOF'
import sys
from pathlib import Path
sys.path.insert(0, "tools")
import arm_voice_mode as vm
program = vm.patch_program(Path("target/programs/Program/Bank A/Smooth Lead.ns4p").read_bytes(), mono=1, legato=0, prio=2)
session, rig = vm.boot(Path("target/fw_unpacked/bank0_CODE.bin"), Path("target/fw_unpacked/bank0_SRAM.bin"), Path("target/oled/eeprom.bin").read_bytes(), program)
steps = [("on", 60, 100), ("on", 67, 80), ("sus", 127), ("off", 67), ("sus", 0)]
print(vm.format_result(vm.play(session, rig, steps)))
EOF
```

Engine: under `--firmware-sustain-hold`, a Mono or Legato layer with priority Off releases without returning when a full pedal lifts or a latched sostenuto is released (`synth/pedal_release.rs`, `engine/tests_pedal_mono.rs`). Priority by pedal-held keys already matched. The arpeggiator, KB Hold and SUSTPED switched off are run in [synth-sustped](synth-sustped.md) s6; the Poly arpeggiator mode was not.

## 6. Reproduce

```bash
C=target/fw_unpacked
```

```bash
P="target/programs/Program/Bank A/Smooth Lead.ns4p"
```

```bash
uv run --with unicorn python tools/arm_voice_mode.py strip $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap
```

```bash
uv run --with unicorn python tools/arm_voice_mode.py keys $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "$P"
```

Glide: write a patched program (`arm_voice_mode.py patch "$P" p.ns4p --legato 1 --mono 0 --glide 90`), boot it into a copy of an LLE world (`make_program_eeprom.py`, then `arm_bulk_tables.py capture` for its `boot_log.jsonl`), and render with `NS4_LLE_SYNTH_TAP=1 NS4_LLE_KEYS="48:100:2000:12000,72:100:20000:36000"` for 40,000 passes (overlapping: `"48:100:2000:30000,72:100:12000:36000"`). `p.ns4p` also needs filter and vibrato off to read the pitch cleanly.

## Implications

- Engine against firmware: the one provable difference is priority Off, where the engine returned to the **highest** held key with that key's velocity. Ported as the opt-in `--synth-mono-return-law` (`synth/press_order.rs`, [D1283](../decisions/D1283-mono-priority-off-return-opt-in.md)).
- Low and High priority and the glide rule already match.
- Factory census (`ns4 convert` of the 384 programs): 58 programs have an enabled Mono or Legato layer. Priority is Off on 74 of those layers, High on 6 and Low on 1.

## Follow-ups

- Decode the PNO core 2 envelope start (section 3) to settle Mono retrigger.
- The update word of an overlapping key carries the new velocity byte; the engine keeps the first note's velocity in Legato. What the DSP does with the new byte is not measured.
- Sample voices: run the Mono restart path with a sample load that survives a second key.
