# Synth vibrato: depth and delay laws

Checked date: 2026-12-23.

## Sources

- ARM image v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`): edit handler `0xC011DBF0`, depth routine `0xC011521C`, strip setter `0xC0017088` (parameters `0x35`, `0x36`).
- LLE: `lle_golden --scenario pno-key`, PNO core 2 synth tap, factory `Smooth Lead` with patched vibrato bits (filter and LFO off).
- `tools/arm_vibrato.py` (`law`, `depth`, `patch`, `fit`). No hardware.

## Question

The engine's depth (92 cents at full) and fade-in (0.45 s) come from one public video. What does the firmware do?

## 1. Depth

The ARM sends one parameter `floor(source * amt / 50)`, `amt` the stored `0..=50`. The DSP word is that parameter `<< 23` (strip word 53). The pitch swings `parameter / 128` semitones, sine, symmetric in cents. VERIFIED.

| Mode | `source` |
|---|---|
| Off | parameter 0 |
| ON, DLY | 127 |
| A.T. | `clamp(pressure * (s + 10) / 10, 0, 127)`, `s` = edit id `0x8A` (default run: `pressure`) |
| WHL | **parameter = wheel value**; `amt` is not used |
| PED | 127 or 0 from a flag, scaled by `amt` (listing; no wheel, pedal or aftertouch message set it) |

| `amt` | Parameter | Law, cents | LLE peak, cents |
|---|---|---|---|
| 5 | 12 | 9.375 | 9.39 |
| 10 | 25 | 19.53 | 19.55 |
| 25 (default) | 63 | 49.22 | 49.23 |
| 50 | 127 | 99.22 | 99.23 |

## 2. Delay (DLY)

The stored delay is `D = 1..=30`. Two 31-entry ARM tables give DSP strip words 59 (start level) and 60 (step per pass). Read as a level `w59 + w60 n` after `n` passes, `gain = clamp(0.5 + 32 level / 2^31, 0, 1)`:

- The fade starts after `0.1 D` s (all 30 settings, to 0.3 ms).
- It is linear and lasts `T = 2^26 / (w60 * 21701.17)` s.
- `T(D) = 0.149994 + 0.0235313 D + 0.000788671 D^2 - 0.0000265078 D^3` fits all 30 words (max error 0.1 ms; `arm_vibrato.py law`: start word 2.7e-5, step word 1.1e-4 relative). The tables are not tracked.

LLE fade, measured: 0.375 s (`D` 8), 0.500 (12), 0.620 (16), 0.724 (20), 0.850 (30); law: 0.375, 0.500, 0.620, 0.724, 0.850.

## 3. When the fade restarts

| Case (LLE, `D` 8) | Result |
|---|---|
| Poly, second key | the new voice fades in; the first stays at full |
| Mono or Legato, overlapping key | the fade restarts |
| Mono or Legato, release back to a held key | the fade restarts |

The sine itself is not restarted by a note.

## 4. LLE setup

The LFO lives on PNO core 1, which writes its phase into core 2's data memory. The LLE does not model that window, so the vibrato stands still (it then shows the depth as a constant pitch offset). The runs above copy the records:

```bash
python tools/arm_vibrato.py patch SmoothLead.ns4p out.ns4p --mode 1 --amount 25 --lfo-amount 0 --filter-on 0
```

```bash
NS4_LLE_DM_COPY=pno1:a2c00c8:pno2:c00c8:64 NS4_LLE_SYNTH_TAP=1 NS4_LLE_KEYS=69:100:2000:58000 lle_golden --dir "$WORLD" --scenario pno-key --ticks 60000 --pins none.txt --check --wav out
```

`$WORLD` is a copy of the LLE image directory with `arm/eeprom.bin` from `tools/make_program_eeprom.py` and `boot_log.jsonl` from `tools/arm_bulk_tables.py capture` for that EEPROM. The depth and delay words travel in that bulk transfer, not as DSP messages.

## 5. Rate

`kVibRate` `0..=127` sends one word to PNO core 1 `DM(0xB00E6)` ([synth-knob-laws](synth-knob-laws.md) s3). Over all 128 harness rows

```text
word = 256 (1546 + 76 n + (n + 4) // 23),   n = round(60 raw / 127)
```

VERIFIED (`fw_vibrato.rs` test `rate_words_match_the_arm`). PNO core 1 reads the rate words at pc `0x1211F0` and adds them to 32 bit phase words at `DM(0xB00EC..)`, once per pass of two SY frames (21,701.17 Hz). In the LLE (`Smooth Lead`, 14,000 ticks, 12,659 passes by the load watch) the phases read `0x506CC100` and `0x2AA07E00`, exactly `word x 12,659 mod 2^32` for the words `0xBFB00` and `0x60A00` (`lle_engine_run --probe pno1:0xB00E6:2 --probe pno1:0xB00EC:2`). So

```text
f = word x 21,701.17 / 2^32 Hz      1.9997 .. 7.9006 Hz
```

The engine's `2 + 6 raw / 127` is off by 0.9 % on the mean of the factory vibrato layers, 2.1 % at most (0.13 Hz).

## Against the video measurements

| | Video ([synth-0x2f-ns4decode-crosscheck](synth-0x2f-ns4decode-crosscheck.md)) | Firmware |
|---|---|---|
| Depth at 5.0 / 10.0 | 46.5..47.5 / 92.5 cents | 49.2 / 99.2 |
| Delay 0.7 s: onset, fade | 0.74 s, 0.40..0.45 s | 0.70 s, 0.344 s |

The video reads 5 to 7 % less depth and a longer fade. The cause is not known.

## Implications

`--synth-vibrato-law` (`synth/fw_vibrato.rs`) ports sections 1 to 3 and 5. With the switch, the vibrato rate of 125 factory layers (vibrato mode not Off, 88 programs, layer enable not checked) moves by the amounts of section 5.

## Follow-ups

- A clean hardware recording at two amounts and two delays would settle the difference above.
- Find the writer of the PED flag, and capture A.T. with a non-default aftertouch setting.
- Sample voices: the manual says the range differs per sample. Only an analog oscillator was rendered.
