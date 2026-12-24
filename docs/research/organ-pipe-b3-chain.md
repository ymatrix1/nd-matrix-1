# Pipe and B3 under the LLE: the key velocity term and the boot Swell word

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 images, factory bank v1.66, `lle_engine_run --fx-routing firmware` (note 60 at tick 2,000 of 12,000, `--keep-boot-ports --volume 127 --fx-reverb off --cc 1000:4:127`, `--dump-msgs`, `--probe`), `ns4 render-patch`, `ns4 store-program`, `tools/organ_pipe_weights.py`, `tools/lle_piano_organ_balance.py`. Numbers only.
- **Question:** why does native `--organ-level chain` read 5.3 to 7.6 dB under the LLE for Pipe and B3 ([piano-organ-lle-balance](piano-organ-lle-balance.md) finding 5)?

Tags per `.agents/rules/provenance-in-code.md`. No default changed. Decision: [D1394](../decisions/D1394-organ-chain-operands-are-opt-in.md).

## 1. Short answer

| # | Finding | Tag |
|---|---|---|
| 1 | **Pipe: the ARM posts `wB = d7 * 2032 * 2^-23`**, `(256 * 127) >> 4`, not the `(127 * 127) >> 4 = 1008` the native bank takes: `256 / 127`, +6.09 dB. Read for `d7` = 3, 13, 22, 62, 127 on four programs; velocity 30 and 100 post the same words. | VERIFIED (run) |
| 2 | The 1008 came from a harness that passed velocity 127 to the key-down handler (ASSUMED there). The B3 key words already carry the 256 term (`taper * 127 / 2^19`). | VERIFIED (code), history |
| 3 | **B3: the engine's captured tables hold the boot Swell word** (`DM 0xB44CD = 0x3F1EB100`, pedal 100; `b3-fw-install-delta.csv`), and the chain law does not take it out, as it does for Vox. The LLE word reads 0.6199 at boot and 1.0 at `CC4 = 127`; the LLE lane rises 3.94 dB (`b3_swell_gain`: 3.92). The native processor path equals the LLE at pedal 100 within 0.02 dB. | VERIFIED (run) |
| 4 | So `CC4` does reach `0xB44CD` (open ASSUMED of [D495](../decisions/D495-firmware-swell-midi-volume-and-pitch-bend-laws-opt-in.md)). | VERIFIED (LLE run) |
| 5 | Ported opt-in: `--firmware-pipe-velocity` and `--firmware-b3-chain-swell` (B3 under the chain law only; B3 Bass not measured, excluded; only on the tail tables or the processor stage, which carry the word). | VERIFIED (tests) |

## 2. Native minus LLE (dB), note 60

`chain` = `--organ-level chain`; "both" adds the two flags. LLE host x 2.

| Program | chain | both | both + `--b3-processor on` |
|---|---|---|---|
| 90s Organ (Pipe1) | -6.79 | -0.70 | -0.70 |
| Rehearsal Pipes (Pipe1) | -6.80 | -0.71 | -0.71 |
| Cathedral Pipes (Pipe2) | -5.62 | +0.47 | +0.47 |
| Space Drama II (Pipe2) | -5.27 | +0.82 | +0.82 |
| B3, one 8' drawbar on layer A, no percussion, no vibrato | -4.17 | -0.25 | -0.04 |
| B3, all drawbars, no percussion, no vibrato | -3.70 | +0.22 | -0.29 |
| B3 Old Forest, percussion and vibrato off | | -0.05 | |
| B3 Old Forest, as stored | -6.58 | -2.66 | -5.03 |
| Vibra-Spin Whl, as stored | -7.41 | -3.50 | -4.36 |
| Vintage Vox J3, Door Knob (Vox, control) | -0.04, +0.06 | unchanged | unchanged |

With `--b3-tail off` and no stage, one 8' drawbar reads -11.1 dB (no `G(f)`, so no word either); the switch is inert there.

## 3. What is left of the B3 gap

With `--firmware-b3-chain-swell` and the existing opt-ins (native minus LLE, dB):

| Case | wheels | `--b3-processor on --b3-scanner on` | Reading |
|---|---|---|---|
| Old Forest, percussion off (vibrato on) | -2.67 | +0.02 | the vibrato / chorus: covered by the scanner opt-in |
| Old Forest, vibrato off (percussion on) | -0.12 | -2.35 | the processor path dips the dry gain for percussion; the LLE program recall never writes it ([organ-level-lle-grid](organ-level-lle-grid.md) finding 8) |
| Old Forest, as stored | -2.66 | -2.59 | both of the above |
| Vibra-Spin Whl | -3.50 | -1.18 | -1.18 not explained |

`--b3-percussion-gain` and `--b3-percussion-envelope` do not move these figures.

## 4. Not covered

- Pipe residual: -0.7 dB (Pipe1) and +0.5 to +0.8 dB (Pipe2) are not explained; Pipe2 also differs per harmonic.
- Which ARM value gives the key-down handler 256 is not traced.
- One note (60); B3 Bass, rotary on and Farfisa not measured. No hardware recording.

## 5. Factory programs

With an organ section on in scene I or II: 7 Pipe (changed by `--firmware-pipe-velocity` under any level law), 24 B3 without Bass (changed by `--firmware-b3-chain-swell` under `--organ-level chain` only, on the tail tables or the processor stage: not with `--b3-tail off` and no stage).

## 6. Reproduce

Images and EEPROM as in [piano-organ-lle-balance](piano-organ-lle-balance.md) s7; `W` is a world directory of one program (`make_program_eeprom.py`), organ only with FX off (`store-program --organ-only --organ-fx off`).

```bash
./target/release/lle_engine_run --dir W --ticks 12000 --runs 1 --note-on 2000:60:100 --cc 1000:4:127 \
  --keep-boot-ports --volume 127 --fx-reverb off --fx-routing firmware --wav W/lle.wav \
  --dump-msgs W/msgs --probe pno1:0xB44CD:1
python3 tools/organ_pipe_weights.py W/msgs/pno1.msgs        # 90s Organ: 256.016 at 8, 124.984 at 6
ns4 render-patch W/nofx.ns4p --note 60 --velocity 100 --frames 24000 --hold 12000 --organ-level chain \
  [--firmware-pipe-velocity --firmware-b3-chain-swell] [--b3-processor on --b3-scanner on] --wav out.wav
# level: mono RMS 0.0875 to 0.2375 s after onset (`organ_level_census.held_rms_db`), LLE + 6.02 dB
# single drawbar: ns4 store-program BASE OUT --drawbars 0,0,8,0,0,0,0,0,0 --percussion off --vibrato off
# pedal 100: the same run without --cc
```

The B3 render needs the OS update file (`NS4_WAVE_TABLES`).

## Implications

- Against the piano (+0.42 dB with `--firmware-piano-fx1`), Pipe and plain B3 registrations now sit within about 1.2 dB with these flags.
- No default follows (D22): the default law carries `K`, and there is no hardware recording.

## Follow-ups

1. The Pipe residual and the Pipe2 harmonics.
2. Vibra-Spin (-1.2 dB).
3. Trace the ARM value behind the 256.
