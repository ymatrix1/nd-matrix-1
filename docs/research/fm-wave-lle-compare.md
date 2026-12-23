# FM and WAVE oscillator stages: native engine against the LLE voice record, every factory layer

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 images (`ns4_dsp_images.py`, `ns4_dsp_ldr.py`, `ns4_dsp_raw.py`), factory bank `.ns4p` files, `lle_engine_run --synth-tap --master-clock` with `NS4_LLE_SY_LAYERS=1` and the new `NS4_VOICE_DUMP`, `ns4 render-patch --synth-fw-fm --synth-wave-tables`, `tools/synth_voice_compare.py`.
- **Question:** how far are the firmware FM and WAVE ports from the firmware, in pitch, level, spectrum and stereo?

Tags follow `.agents/rules/provenance-in-code.md`. The oracle is the LLE, not a recording.

## 1. Method

| Item | Rule |
|---|---|
| Program | One synth layer of a factory program: other layers, organ and piano muted, filter, FX and arpeggiator off, amp envelope flat, level 1, octave and coarse pitch 0. Oscillator envelope, LFO, Unison and detune stay as stored |
| LLE signal | `DM(0xC1F89 + 0x36 c)` of every pass: the oscillator stage, before layer gain, envelope and pan |
| Native signal | The engine at 48 kHz; its convention is `0.4 x` the stage (D140), `-7.96 dB` |
| Window | 0.89 s from 50 ms after each onset, note 60, velocity 100 |
| Shape | Mean absolute third-octave difference after removing total level, bands within 40 dB of the loudest |
| Width | `rms(L - R) / rms(L)` |

## 2. Results

Per layer: [data/fm-wave-lle-compare.csv](data/fm-wave-lle-compare.csv). `before` is the port of #1259 (FM only). `flat envelope` also sets the oscillator envelope to its flat setting (attack 0.5 ms, decay at the top) and the LFO amount to 0, which isolates the stage.

| Set | Layers compared | Median shape (dB) | Shape <= 1 dB | <= 3 dB | > 10 dB | Gain within 0.5 dB of -7.96 |
|---|---:|---:|---:|---:|---:|---:|
| FM before | 38 | 6.01 | 5 | 12 | 14 | 23 |
| FM after | 39 | 1.33 | 15 | 30 | 1 | 32 |
| FM with Unison, before | 24 | 9.72 | 1 | 5 | 12 | 14 |
| FM with Unison, after | 24 | 1.27 | 11 | 17 | 1 | 22 |
| FM after, flat envelope | 39 | 0.07 | 30 | 34 | 0 | 37 |
| FM with Unison after, flat envelope | 24 | 0.04 | 24 | 24 | 0 | 24 |
| WAVE after | 15 | 2.15 | 0 | 14 | 0 | 10 |

- **Programs stored with the Synth section off** (`section_enable_*`): `B3 Praise Split`, `Clav LFO Wah Whl`, `Felt Upright`. The tool switches the section on; all three sound and are in the table. This also explains the silent `Felt Upright` of [lle-synth-fm-wavetable-gaps](lle-synth-fm-wavetable-gaps.md) s3.3.
- **WAVE level** is `-7.99 .. -8.76 dB` on 14 of 15 layers (`Clav LFO Wah Whl` `-9.44`); the right channel shape equals the left within 0.3 dB.
- **Stereo:** before D1313 every WAVE Unison layer was mono (width 0, LLE 0.6 to 0.9). After it the widths agree within 0.02.
- **Pitch:** the strongest line agrees wherever the LLE has one above DC.

## 3. Depth `x` of the FM stage (VERIFIED, LLE `pno2:0xC1F91`)

Variants of `Synth Clarinet`, envelope level 1 (decay at the top) or 0 (decayed), read after the run.

| Osc Ctrl | Env amount | Level | Velocity on | x |
|---:|---:|---:|---|---:|
| 0 / 2.5 / 5 / 7.5 / 10 (of 10) | 0 | n/a | no | 0.000 / 0.252 / 0.504 / 0.748 / 1.000 |
| 0 | +0.5 / +1 | 1 | no | 0.500 / 1.000 |
| 5 | +0.5 | 1 | no | 1.000 |
| 5 | -0.5 | 1 | no | 0.504 |
| 0 | -0.5 / -1 | 1 | no | 0.000 |
| 0 | -0.5 | 0 | no | 0.500 |
| 2.5 | -0.5 | 0 | no | 0.752 |
| 2.5 | +0.5 | 0 | no | 0.252 |
| 0 | +1 | 1 | yes (100) | 0.766 (`98 / 128`) |
| 0 | -0.5 / -1 | 1 | yes (100) | 0.000 / 0.000 |
| 0 | -0.5 / -1 | 0 | yes (100) | 0.383 / 0.766 |
| 2.5 | -0.5 | 1 / 0 | yes (100) | 0.252 / 0.635 |

Law: `x = clip(knob + lfo + e, 0, 1)`, `e = g a L` (`a >= 0`), `g |a| (1 - L)` (`a < 0`), with `g = G / 128` under Osc Env velocity, else 1. The velocity factor scales the whole term (the negative case was first reported by the session working on Osc Ctrl and reproduced here). The `lfo` term is that of [synth-osc-ctrl-law](synth-osc-ctrl-law.md); it did not move in these runs and was not re-measured here.

`--synth-fw-osc-ctrl` applies the same envelope term (`fw_osc_ctrl::env_term`, [synth-osc-ctrl-law](synth-osc-ctrl-law.md) s1.1).

## 4. What still differs

| Item | Evidence | Tag |
|---|---|---|
| Oscillator envelope time | `Synth Clarinet` 8.97 dB as stored, 0.01 dB with a flat envelope. LLE `x` rises linearly over the stored attack (84 ms) and decays with `tau = 0.217 x` the displayed time (the `--measured-laws` constant is `0.2171`); the engine's attack is exponential and its default decay factor `0.18` | VERIFIED (LLE readings); owned by the envelope work |
| Level on moving programs | `-9.0 .. -11.2 dB` as stored on `FM Harpies` C, `Dyn FM Keys` B, `Digi Keys Pad`, `Aeon Pad Whl`; with a flat envelope only `FM Harpies` C is left (`-9.1`) | the envelope model; `Harpies` not isolated |
| Five Unison 0 layers, 3 to 6 dB with a flat envelope | `Digi Heaven` A and C, `Digi Keys Pad`, `Dyn FM Keys` B, `FM Harpies` C | ASSUMED: the note-on operator phases (next row) |
| Note-on operator phases | Not ported ([fm-banks-1-2](fm-banks-1-2.md) s11) | open |
| WAVE shape `~2 dB` | Images of the stage above 5 kHz differ (LLE near `F_SY / 4`, native near `F_SY / 2`), 40 dB under the fundamental; harmonics 1 to 8 agree (checked on `90s Organ`, `Gravity Whl`) | not diagnosed |
| Hardware | No clip of an FM or WAVE program exists | open (D22) |

## 5. What the WAVE change does to whole programs (D1313)

`ns4 render-patch`, note 60, velocity 100, 2 s, the factory program as stored, v1.66 update file; `before` is `main` at `fd8173f1` (with #1259), `after` this branch merged with it. Native against native, EMPIRICAL. Per program: [data/wave-rate-stereo-before-after.csv](data/wave-rate-stereo-before-after.csv).

| Item | Result |
|---|---|
| Mix level change, 13 WAVE programs | `-0.12 .. +0.02 dB` |
| `rms(after - before)` under `rms(before)` | `-13.8 dB` (`Broken Chip`) to `-43 dB`; three programs under `-100 dB` (no audible change) |
| Without the OS file | byte identical on all 13 |

## Implications

- **FM (`--synth-fw-fm`)**: stage, level, Unison and depth are proven against the LLE where the envelope is steady (34 of 39 layers within 3 dB of shape, median 0.07 dB). As a default it is better than the placeholder; the remaining error on moving programs is the oscillator envelope model.
- **WAVE**: proven against the LLE in level, Unison stereo and harmonics. Without the OS file the placeholder stays (the tables cannot be committed, D128); D127 is the owner's call.
- The LLE shares the model "4 stage samples per pass of 2 SY frames" with the port (D440, EMPIRICAL); pitch at MIDI 60 is the independent check.

## Follow-ups

- Oscillator ADR: linear attack and the `0.217` decay factor by default.
- Note-on operator phases.

## Reproduce

```bash
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run
uv run --with numpy python tools/synth_voice_compare.py --images target/img \
    --eeprom target/oled/eeprom.bin --programs target/progs/p --work target/voice \
    --os-exe "Update Nord Stage 4 OS v1.66.exe" "Synth Clarinet:a" "Pillow Fight:a" "Gravity Whl:a"
```

A flat envelope is the override `:osc_env_attack_ms=0.5:osc_env_decay_ms=45000.0:lfo_amount=0.0` on a layer. Image directory and EEPROM: [golden-audio](golden-audio.md) s2 and [lle-synth-fm-wavetable-gaps](lle-synth-fm-wavetable-gaps.md) s6.
