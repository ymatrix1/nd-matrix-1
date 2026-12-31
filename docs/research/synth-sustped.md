# Synth SUSTPED: the firmware default and the per-program bit

- **Checked:** 2026-11-15 (OS v1.66).
- **Sources (local, never committed):** `docs/research/arm-edit-params.csv` (firmware edit-parameter table, row 307), `docs/research/data/synth-edit-messages.csv` (ARM captures of id `0xF8`), `tools/ns4_fw_order_check.py` (firmware field order of the `0x32` Layer buffer), the factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (384 programs) read by `tools/synth_sustped.py`, the manual (v1.6X, p. 28), [grand-pad-leftovers](grand-pad-leftovers.md).
- **Question:** is the sustain pedal on for the Synth layers by default and per program (D93 left it open), so that `--synth-sustain-pedal` can be judged for promotion (D22)?

Tags follow `.agents/rules/provenance-in-code.md`. The ARM program-load run (about 4 minutes of boot per program) was not repeated: the flag has no DSP message, so the evidence is the static firmware table plus the program bits.

## 1. Answer

| Item | Result | Status |
|---|---|---|
| Firmware default | `Edt_Syn_kSustainEnable` (id `0xF8`, domain `0x11`) range 0..1, **default 1**; piano `0x150` default 1; organ `0x164` default 0 | VERIFIED (firmware table) |
| Program storage | 1 bit at block offset **+71** of each Synth layer block (after `kPStickEnable` 66 and `kPitchStickRange` 67..70, before `kVibMode` 72); blocks at section byte 327, bits 248 / 656 / 1064 | VERIFIED (order, width: `ns4_fw_order_check.py`), EMPIRICAL (position, below) |
| Factory programs | synth A set in **381 of 384**, B and C in **383 of 384**; the 5 programs off the default are `Cathedral Pipes`, `Wormhole Organ`, `J3 Split Special` (A off), `Forever Split` (B off), `ScissorSplit Whl` (C off). Grand Pad, Horizon Whl, Leaky Stabs II: 1, 1, 1. Per-program numbers: [data/synth-sustped-programs.csv](data/synth-sustped-programs.csv) | VERIFIED (run: `python tools/synth_sustped.py`) |
| DSP side | silent: the id sends identical words for 0 and 1 (`synth-edit-messages.csv`, words `0xE02E8/9`), so the hold is ARM-side note logic | VERIFIED (capture) |
| Engine before | `PedalState::sustped` of the synth layers false; a program's bit was ignored | |
| Engine now | the bit is decoded (`cbin/synth_sustain.rs`, `GlobalProgramDecoded::synth_sustain`, serde default on) and, under the opt-in `--synth-sustain-pedal`, applied to the three synth layers at program load; without a program the opt-in uses the firmware default (on) | |

## 2. Reading and verdict for the promotion (D22)

1. The hardware default is **on** and Grand Pad stores 1: the demo clip was played with the synth layers on the pedal. The D93 reading (hardware default unknown) is answered: `--synth-sustain-pedal` is the hardware behaviour for the factory programs.
2. D22 is still not met: the ARM note logic that holds a synth note on the pedal (the consumer of the `0xF8` flag) was not traced; the clip comparison is mixed (Grand Pad tail 6.7 to 10.9 s against 13.4 s, hold and release closer, but the spectral score 1.42 to 1.68 and width 0.46 to 0.40: the held pad piles up below 130 Hz). The default render stays unchanged; the opt-in now follows the program bit.
3. The position evidence is consistency, not a firmware read: a wrong position would give a random bit, not 99 percent ones equal to the default.

## 3. Load-path check on the real bank (2026-11-28, issue #678)

`cargo test -p nord-core --release --test real_bank_sustped` (needs the factory backup in `.reference/` or `NS4_FACTORY_BACKUP`; skips cleanly without it) loads all 384 factory programs of `Nord Stage 4 Factory Restore RevK v1.66.ns4b` through `Stage4Engine::apply_program` with `synth_sustain_program` on. Result: `pedals.sustped[4..7]` equals the decoded program bit for every program; the counts are 381 / 383 / 383 set and the five exceptions above are the only zeros. `python tools/synth_sustped.py` on the same file gives the same counts. VERIFIED (run). The OS v1.68 update was downloaded too, but the ARM harness addresses are v1.66 ones (`os-update-input.md`), so the ARM hold trace (follow-up 1) is still open.

## 4. ARM consumer of `0xF8`: first trace (2026-11-28, OS v1.66)

Static scan of `bank0_CODE.bin` (v1.66, `tools/arm_xref.py dis`, capstone, one throw-away scan script, no firmware bytes kept). VERIFIED (disassembly):

| Item | Result |
|---|---|
| Subscription | the layer class constructor `0xC00166EC` subscribes its object to id `0xF8` with `0xC00D57F0(this, 0xF8)` at `0xC00168D0` (260 subscribe call sites in the image; `0xF8` once) and registers it again through `0xC00F05C4(this, 0xF8)` at `0xC0016BCC` |
| Readers | two event handlers read the value with the store getter `0xC00D04D0` (id in `r2`): `0xC011D53C` at `0xC011E054` and `0xC0113758` at `0xC01138CC`. Both turn it into the boolean `value == 1` (`sub 1; clz; lsr 5`) next to `0xF6` (read the same way) and `0xF7` (a 0..9 switch), then go on to build layer configuration flags |
| Pedal path | not found yet. The booleans are consumed inside these layer-configuration handlers; the note-off deferral (where a released key is kept while the pedal is down) is a later consumer of those flags and was not reached |

So the flag is read by the ARM layer logic (matches the silent DSP side of s1), but the hold semantics (release timing, retrigger of a held key, pedal-up release) are still not confirmed against the firmware. Next step: run the edit-capture harness (`tools/arm_edit_capture.py`, needs the settled snapshot) with id `0xF8` at 0 and 1, diff the layer object memory to find the field the flag lands in, then find that field's readers in the note-off path.

Run results (2026-11-28, `tools/arm_edit_capture.py` machinery, `tools/arm_keydown.py` rig, v1.66; derived numbers only):

| Experiment | Result | Status |
|---|---|---|
| `Edt_Syn_kSustainEnable` 0 vs 1 on each Synth layer store, memory diff of the settled emulator | per layer exactly two bytes flip 0 to 1: `layer + 0x5EB8 + 2 (k - 4)` and its mirror `+ 0x290` (`k` = layer index 4..6), written by the change-detecting per-layer byte-table setter `0xC00C801C` (it compares the new byte with the old one and returns when equal); the rest of the diff is the value cell, scratch and stack | VERIFIED (run) |
| Note On, CC64 down, Note Off, 60 ticks, CC64 up through the real MIDI parser (UART2), flag 0 vs 1 | DSP messages identical in every phase. Inconclusive: in the settled state without a program only the piano path runs (`piano_key_event` fires, `synth_voice_event` `0xC01EC690` never does), so the flag cannot show an effect | VERIFIED (run), no conclusion |

Open: the same test needs a recalled program with an active Synth layer (`tools/arm_program_load.py` puts a factory `.ns4p` into the EEPROM image and boots the full machine, see `tools/arm_program_synth_velocity.py`), then Note On / CC64 / Note Off on UART2 and a diff of the Synth voice messages for flag 0 vs 1, plus the five exception programs.

## 5. The ARM hold logic (2026-12-23, OS v1.66)

`tools/arm_synth_sustain.py` sends MIDI bytes through the firmware parser on the settled harness, with `0xF8` applied through the edit dispatcher, and prints the DSP messages. A held key shows as a key-off word (`0x08`) that leaves only when the hold ends.

| Case | Firmware | Status |
|---|---|---|
| Flag 1, pedal 127, key release | no message; `0x08` at CC64 = 0. No pedal word is sent: the hold is ARM note logic | VERIFIED (run) |
| Flag 0 | `0x08` at once | VERIFIED (run) |
| CC64 = 64 (half), from up or from full | **holds**; released only at 0. Pressed after the release it does not catch the note | VERIFIED (run) |
| CC64 = 40 or 100 | ignored | VERIFIED (run) |
| Sostenuto (CC66), flag 1 | holds the keys down, and the sustain-held notes, at the press; later notes release | VERIFIED (run) |
| Sostenuto pressed on a full sustain pedal | latches it: after CC64 = 0 old and new notes stay held until CC66 = 0. Not from half | VERIFIED (run) |
| Second CC66 press before a release | captures nothing: a note struck after the first press releases at its key-up | VERIFIED (run, script below) |
| Two CC66 presses, one release | the release ends the hold | VERIFIED (run, script below) |
| Re-strike | a new voice slot each strike, the old one keeps sounding (with or without pedal) | VERIFIED (run) |
| Re-strike under the pedal, pedal up with the second key still down | no `0x08` for either voice; both leave when that key is released | VERIFIED (run, script below) |
| Organ (`0x164` set) | wheel releases wait for pedal up, at 127 and at 64; sostenuto holds and latches too | VERIFIED (run, s6) |
| Voices | 48 slots shared by the three layers in the harness; a stolen voice gets `0x0C` | EMPIRICAL (one-off script; no DSP feedback in the harness) |

The re-strike row, after the `arm_zones` cache of the tool's header:

```bash
uv run --with unicorn --with capstone python tools/arm_synth_sustain.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap "redo=on:60:100:120,cc:64:127:60,off:60:0:120,on:60:100:120,cc:64:0:240,off:60:0:120"
```

Step 4 (pedal up) sends nothing; step 5 (the second key up) sends `0x08` for both voice slots. So the engine keys the hold by note, as the firmware does.

The two sostenuto rows:

```bash
uv run --with unicorn --with capstone python tools/arm_synth_sustain.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap "second=on:60:100:120,cc:66:127:60,off:60:0:120,on:64:100:120,cc:66:127:60,off:64:0:120,cc:66:0:240" "count=on:60:100:120,cc:66:127:60,cc:66:127:60,off:60:0:120,cc:66:0:240"
```

In `second`, `off:64` sends `0x08` at once and `cc:66:0` sends it for note 60. In `count`, the single `cc:66:0` sends it. The key manager keeps one sostenuto flag, the word at `+0xA48` of its object (`0xC00C73EC`, VERIFIED static read, command below): the press branch at `0xC00C75F8` returns when it is 1, the release branch at `0xC00C7430` returns when it is 0. Two pedals assigned Sostenuto were not run (no pedal board in the harness): ASSUMED to reach it as the same presses and releases. Pianos were not checked for a second press; the engine's piano rule is unchanged.

```bash
uv run --with capstone python tools/arm_xref.py dis target/fw_unpacked/bank0_CODE.bin 0xC00C73EC 0xC00C7650
```

Reader of the flag: the layer pedal handler `0xC00C7CE0` reads client `+0x5EB8` (sustain) and `+0x6148` (sostenuto) at `0xC00C7D3C` (read watch); the hold levels sit in one key manager (`0xC00C73EC`, `0xC00C7160`, `0xC00C7650`, EMPIRICAL). Two programs recalled through the firmware's own loader (`Forever Split`, `ScissorSplit Whl`) set the flags to the program bits of s1.

Engine: opt-in `Stage4Engine::firmware_sustain_hold` / `--firmware-sustain-hold` (half pedal and sostenuto for organ and synth layers, with the latch) and `SynthLayer::firmware_restrike` / `--firmware-synth-restrike` (a new voice per strike). Both off by default (D22); since D1599 the default voice pool re-strikes by itself in Poly and KB Hold (Mono and Legato keep their voice), on all but sample layers.

Mono and Legato under the pedal were run by booting a patched program instead ([synth-voice-mode](synth-voice-mode.md) section 5); editing the voice mode had no effect in this harness. The "pedal full" flag named there is one consumer of the word below. Not settled: sample-wave voices (the voice record carries a "pedal full" word whose consumer was not traced) and release timing on hardware. Arpeggiator, KB Hold and organ are in s6.

## 6. The cases left open, and the LLE (2026-12-26, OS v1.66)

ARM runs. The program is "Smooth Lead" with layer A patched.

| Case | Firmware | Status |
|---|---|---|
| Organ A, `0x164` = 1: full, half, full then half, sostenuto, latch | release waits for the pedal up (or the sostenuto release); CC64 = 40 is ignored; with `0x164` = 0 it releases at key-up | VERIFIED (run) |
| SUSTPED edited to 0 while a full pedal holds | released at once. Mono priority Off does not return to the held key (a lift); Low returns | VERIFIED (run) |
| SUSTPED 0 while a half pedal holds | released at once; Mono returns to the held key | VERIFIED (run) |
| SUSTPED 0 on a latched sostenuto, pedal already up | released at once; Mono priority Off does **not** return. The engine returned (fixed under the switch) | VERIFIED (run) |
| Arpeggiator (mode 0), poly and mono voice mode, full pedal | the arpeggio runs on over the held keys and drops them at pedal up | VERIFIED (run) |
| KB Hold, poly and mono voice mode, full pedal | the pedal changes nothing; the keys stay latched | VERIFIED (run) |
| Re-strike, Poly and KB Hold | a new voice each strike | VERIFIED (run) |
| Re-strike, Mono and Legato | the same voice | VERIFIED (run) |
| Arpeggiator steps | one key over 0.6 s used two voices; which steps take a new voice was not settled. `--firmware-synth-restrike` leaves arpeggiator steps on the default rule | open |
| Full pedal held 1 s after key-up | still held; released at pedal up | VERIFIED (run) |

```bash
C=target/fw_unpacked
```

```bash
uv run --with unicorn --with capstone python tools/arm_pedal_cases.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/Smooth Lead.ns4p" --group edit
```

Groups: `poly`, `mono`, `edit`, `arp`, `kbhold`. Organ and the 1 s hold:

```bash
uv run --with unicorn --with capstone python tools/arm_synth_sustain.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap --layers 0,0,0 --organ 1,0 "latch=cc:64:127:60,cc:66:127:60,cc:64:0:60,on:60:100:120,off:60:0:120,cc:66:0:240"
```

```bash
uv run --with unicorn --with capstone python tools/arm_synth_sustain.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --cache target/keydown.snap "long=on:60:100:120,cc:64:127:120,off:60:0:24000,cc:64:0:240"
```

### LLE gate and release

`lle_golden --scenario pno-key --ticks 42000` with `NS4_LLE_SYNTH_TAP=1`, `NS4_LLE_KEYS` and `NS4_LLE_CC`, the same program; the key words are read from `pno2_posts.txt`.

| Run | Result | Status |
|---|---|---|
| Full or half pedal pressed after tick 20,200, key-up under it, lift at tick 36,000 | key-off at the lift | VERIFIED (run) |
| CC64 = 64 or 127, lift at tick 15,000 | key-off at the lift | VERIFIED (run) |
| CC64 = 40 | key-off at key-up | VERIFIED (run) |
| Pedal pressed early and held past about tick 20,190 | the held note was released there: the firmware's startup read of the pedal jack. A run with a scripted pedal now runs that read first ([lle-pedal-jack](lle-pedal-jack.md)) | fixed 2026-12-26 |
| Release envelope | with the synth tap, the tap lane, the host and FX1 do not decay after key-off, even with no pedal. With the firmware routing they do ([lle-pedal-jack](lle-pedal-jack.md) s2): judge release there | EMPIRICAL |

The native render (same program, key-up at 0.375 s) with `--firmware-sustain-hold` holds on full and half and ignores 40, as the LLE key words do. By default it releases on half.

Since [D1599](../decisions/D1599-synth-voice-pool-on-by-default.md) the default 48 voice pool re-strikes into a new voice by itself (not in Mono or Legato); the re-strike switch matters only for sample layers and under `--legacy-synth-voice-pool`.

## Implications

- D1314 (2026-12-23) turns the program bit on by default in the engine and the offline renders, as the app and the plugin already did. `--legacy-synth-sustain-pedal` restores the released layers.
- The ARM hold logic is traced (s5). The second clip with the pedal and a synth layer was not measured and the release timing against hardware stays open, so merging D1314 is where the owner accepts or rejects this default.
- The five exception programs are the check for the trace: their synth layer must not hold.
- The piano (default 1) and organ (default 0) bits are not decoded by this change. The organ bits are since ([organ-sustped](organ-sustped.md)).

## Follow-ups

- The hold switch stays opt-in (s6, [D1590](../decisions/D1590-pedal-hold-and-restrike-stay-opt-in.md)); re-strike came with the voice pool ([D1599](../decisions/D1599-synth-voice-pool-on-by-default.md)) except on sample layers. Missing for a hold flip: two pedals assigned Sostenuto, SUSTPED changed by a program load, the Aux KB half pedal.
1. Voice count and steal order under the pedal (audit G21).
2. A clip with a synth layer, the pedal and a program whose synth bit is 0.
