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

- Under **Low** and **High** the return happens only if the key it would return to was pressed less than 80 ms before the release (section 2.1). The table above was captured with the events a fraction of a millisecond apart. Off has no such limit.
- Releasing a held key that is not sounding sends nothing.
- Mono and Legato give the same table.
- Example, priority Off: press 67 (velocity 100), 60 (80), 64 (60), then release 64. The word is note 60 with velocity byte `0x9d` (the byte of velocity 60). Release 60: note 67, `0x9d`.

### 2.1 Low and High return only within 80 ms

Checked 2026-12-26. The key release handler (`0xC01DBB9C`, v1.66; `[r5 + 0x10]` selects Off 0, Low 1, High 2) clears the released key and, if it was sounding, searches the 127 held entries for the lowest (Low, `0xC01DBCF8`) or highest (High, `0xC01DBDD4`) one. Each entry is `0x18` bytes with the press time at `+0x30` (24 kHz counter `0x80001DC0`, written at `0xC01DBB8C`). The handler plays that key only if `now - press < 0x780` (`0xC01DBD20`, `0xC01DBDFC`): 1920 ticks, **80 ms**. Otherwise it stores -1 as the sounding note and releases the voice; no other key is tried. **VERIFIED** (listing and run).

`tools/arm_voice_mode.py hold` (Mono, `Smooth Lead`): press the target, wait `g`, press the sounding key, wait `g`, release it.

| `g` | Target pressed before the release | Off | Low | High |
|---:|---:|---|---|---|
| 10 ms | 20 ms | returns | returns | returns |
| 35 ms | 70 ms | returns | returns | returns |
| 45 ms | 90 ms | returns | releases | releases |
| 200 ms | 400 ms | returns | releases | releases |

A Sample mode layer (`Acoustic Guitar`, no sample bound) and `E/Americana II` layer B gave the same pattern under Low, so the rule is not tied to the oscillator type. With a sample bound the harness sends no words for the later keys, as before. Why the firmware has the window is not known, and nothing is compared with hardware.

Under a full sustain pedal the window is counted at the **pedal lift**: nothing is sent at the key-up, and at the lift the firmware returns only to a key pressed less than 80 ms before it (Low and High; a key struck 20 ms before the key-up but 220 ms before the lift is not returned to). **VERIFIED** (run, same command, `pedal` lines: `close` returns, `old-target` and `late-lift` release).

Native has the same window by default since [D1706](../decisions/D1706-mono-hold-window.md) (`synth/press_order.rs`); `--legacy-synth-mono-hold-window` restores the unlimited return.

## 3. Envelopes

In both modes, with keys overlapping, the firmware sends an **in-place update** of the same voice: status stays `0B`, code `0x40`, no release word in between. The same holds for the return to a held key. A detached note sends `08` (release) and later `0B` with code `0x40` on the same voice.

**Retrigger rule (settled 2026-12-28).** `tools/synth_mono_restart.py` plays keys on the full machine (`lle_engine_run`, routing on, effects off) with the layer A voice bits patched, and reads the amp, filter and third envelope words of voice 0 (PNO core 2 `DM(0xC1174)`, `DM(0xC1180)`, `DM(0xC118E)`). Numbers: [data/synth-mono-restart.csv](data/synth-mono-restart.csv). `VERIFIED` (run), OS v1.66: analog layers, one FM layer (`Synth Clarinet`) and one Wavetable layer (`Dreamy Syn Tines`).

| Case | Plain Mono | Legato |
|---|---|---|
| Second key while the first is held | all three envelopes restart from their level (amp 0.994 against 0.944 without the key) | identical to one key alone |
| Release of the second key, first still held | restart | no restart |
| Key struck while the voice still releases | restart from the current level, no drop to zero | the same |

The native engine does this by default: the voice is kept (oscillator, filter and envelope level) and its envelopes go back to attack (`synth/mono_restart.rs`, `--legacy-synth-mono-restart` turns it off). Before, it started a fresh voice from zero. Not covered: sample layers, arpeggiator steps, hardware. The engine's decay-only `mod_env` is not restarted (it has no attack).

**The programs that move most.** Keys 60 (held) and 67 (overlapping), effects off, 20 ms amplitude envelope against the LLE after matching the level of the first note; mean / maximum gap over the overlap, dB, before and after ([data/synth-mono-restart-lle.csv](data/synth-mono-restart-lle.csv), `EMPIRICAL`, one run): `Phat 3 Osc MiniM` 0.42 / 0.72 to 0.41 / 0.72, `Daft Lead` 1.14 / 8.28 to 0.41 / 2.71, `Winter Breeze Db` 2.43 / 4.81 to 1.76 / 3.48, `Circus Box` 22.08 / 46.73 to 17.20 / 34.39. `Circus Box` stays far from the oracle for another reason, not traced.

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
- Low and High priority match since the 80 ms window of section 2.1; the glide rule already matched.
- Factory census (`ns4 convert` of the 384 programs): 58 programs have an enabled Mono or Legato layer. Priority is Off on 74 of those layers, High on 6 and Low on 1.

## Follow-ups

- Run the retrigger cases of section 3 on a sample layer.
- The update word of an overlapping key carries the new velocity byte; the engine keeps the first note's velocity in Legato. What the DSP does with the new byte is not measured.
- Sample voices: run the Mono restart path with a sample load that survives a second key.
