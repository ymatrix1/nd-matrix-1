# The synth voice output stage: where the amp gain multiplies the voice

- **Checked:** 2026-12-24, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run` (firmware routing, effects off, one note C4 velocity 100, ticks 1500 to 9500), `sharc-disasm` of the PNO core 2 image, three factory programs: `12dB Sweep`, `Snappy Syn Brass`, `Lush 12db Pad`. Tool: `tools/synth_voice_stage.py` (test `tools/tests/test_synth_voice_stage.py`).
- **Question:** which stage multiplies a synth voice by its amp gain (`DM(0xC1174)` times `DM(0xC10B4)`, stored in `DM(0xC10B6)`), and does it run in the LLE (OQ70)?

## 1. Answer

It is the Filter Drive stage ([synth-filter-drive](synth-filter-drive.md)). The loop around pc `0x127CE3` of PNO core 2 reads the voice record, multiplies by the gain word, reads the drive table and writes a slot. It runs on every audio pass, with Drive 0 too.

```
slot[n] = level * post * T(drive * gain * pre * x[n])
```

| Term | Word (voice 0, PNO core 2) | Value in the runs |
|---|---|---|
| `x` voice record, 8 words | `DM(0xC1F89)`, next voice `+0x36` | the filter stage output |
| `gain` amp chain times velocity | `DM(0xC10B6)` | 0.165 to 0.99999 |
| `pre` | `DM(0xC2952)` | 1.0 (meaning not traced) |
| `drive` | `DM(0xE002A)` | 0.5 (Drive 0), 0.85 (Drive 1) |
| `T` table, centre | pointer in `DM(0xC147E)`; index from bit `DM(0xC1482) & 0x3F` of the Q31 input, linear interpolation | identity `-1, 0, 1` (1 entry per unit) on Drive 0; `DM(0xB02E8)` (512 per unit) on Drive 1 |
| `post` | `DM(0xC10BC)` times `DM(0xC2954)` (the [Ladder24 makeup](synth-ladder-makeup.md)) | 1.0 |
| `level` | `DM(0xE002C)` | 2.0 (Drive 0), 1.0 (Drive 1) |
| `slot` | `DM(0xB135C)`, voice 1 at `+16` | |

## 2. Evidence

| Fact | How known | Tag |
|---|---|---|
| `slot` equals the formula, largest absolute difference 6.9e-9 for peaks of 0.028 to 0.083 | `tools/synth_voice_stage.py`, ticks 2000 and 9700 of the three programs (6 runs, voice 0, 8 words) | VERIFIED (run) |
| All 8 words of one pass take the same gain: no ramp inside a pass | the same check with one `gain` word | VERIFIED (run) |
| The gain word is loaded on every pass at pc `0x127CEC` (PNO core 2), `0x127D02` (ORG core 1), `0x127CE7` (ORG core 2) | `lle_engine_run --rwatch NODE:0xC10B4:4` | VERIFIED (run) |
| The arithmetic on the ORG cores is the same | not recomputed | ASSUMED (same load pattern) |

```bash
cargo build --release -p nord-tools --bin lle_engine_run
python tools/synth_voice_stage.py --runner target/release/lle_engine_run \
    --lle-dir LLE_DIR --program "Bank A/12dB Sweep.ns4p" --work target/voice_stage
```

```text
12dB Sweep tick 2000: gain=0.999938 drive=0.5 level=2 post=1 scale=1 peak=0.0362268 max_abs_err=3.15257e-09
12dB Sweep tick 9700: gain=0.945618 drive=0.5 level=2 post=1 scale=1 peak=0.071643 max_abs_err=4.16276e-09
Lush 12db Pad tick 2000: gain=0.164721 drive=0.85 level=1 post=1 scale=512 peak=0.0284536 max_abs_err=1.73166e-09
Lush 12db Pad tick 9700: gain=0.968978 drive=0.85 level=1 post=1 scale=512 peak=0.0825981 max_abs_err=6.26558e-09
Snappy Syn Brass tick 2000: gain=0.999938 drive=0.5 level=2 post=1 scale=1 peak=0.0477724 max_abs_err=2.86532e-09
Snappy Syn Brass tick 9700: gain=0.885123 drive=0.5 level=2 post=1 scale=1 peak=0.0728732 max_abs_err=6.93531e-09
```

## 3. The synth tap reads the bus behind this stage (2026-12-27)

The tap (`--synth-tap`, `NS4_LLE_SYNTH_TAP`) read the voice records, ahead of this stage, so it never released. It now reads the bus this stage adds into: `DM(0xB135C + 8 s)`, `s` = strip, on `pno2` and `org2`.

| Fact | How known | Tag |
|---|---|---|
| The bus sums the voices: peak 0.37 with one note, 0.79 with three (`Silk Pad`, `pno2`) | `lle_engine_run --probe pno2:0xB135C:8`, one run each | EMPIRICAL |
| Only strip 0 is nonzero on a one layer program; 6 strips are read (the 48 words cleared at pass start, [gate-float-consumer](gate-float-consumer.md)) | probes | EMPIRICAL |
| The tap releases: `Silk Pad` reads -35 dB held and under -100 dB 0.4 s later | `lle_golden`, 20 ms RMS | EMPIRICAL |
| The tap tracks the firmware routing: `Smooth Lead`, `Silk Pad`, `Lush 12db Pad` median offset at most 0.1 dB, spread SD 0.3 to 0.5 dB over windows above -80 dB; `12dB Sweep` +2.6 dB, SD 1.9 dB (not attributed) | same runs, with `NS4_LLE_FW_ROUTING=1` instead of the tap | EMPIRICAL |
| `Hot Brass` is silent with the tap and with the routing | same runs; not a tap fault, cause not looked for | EMPIRICAL |

```bash
NS4_LLE_SYNTH_TAP=1 NS4_LLE_KEYS="60:100:2000:9500" cargo run --release -p nord-tools --bin lle_golden -- \
  --dir DIR --scenario pno-key --ticks 30000 --check --pins pins.txt --wav OUT   # then NS4_LLE_FW_ROUTING=1 for the other column
```

`DIR/arm/eeprom.bin` holds the program (`tools/synth_voice_stage.py` `build_world`), `DIR/boot_log.jsonl` its boot stream (`tools/arm_bulk_tables.py capture --eeprom`). `--check` prints the digests and fails against an empty pin file; the WAV is written either way.

Two gaps seen on the way, neither fixed:

- The voices are also allocated to `org1` and `org2` (key words arrive with 16 held notes), and both render nothing: their records, gain words and buses stay at the image values. So a chord beyond the `pno2` share is quieter than it should be, with the tap and with the routing.
- `org1` is not in the tap's node list. It renders nothing today.

## Implications

- The amp gain of the LLE synth voice is computed by the firmware's own code. Synth levels from `--fx-routing firmware` include it.
- Until 2026-12-27 the unity gain tap (`--synth-tap`, `NS4_LLE_SYNTH_TAP`) added the records before this stage (s3). Levels measured with it then, such as [lle-synth-tap-census](lle-synth-tap-census.md), have no amp gain, velocity, drive or drive level.
- No native change: at Drive 0 the table is the identity, and [D1348](../decisions/D1348-filter-drive-after-envelope-and-velocity.md) already orders envelope and velocity before the stage under `--synth-filter-drive`.

## Follow-ups

- Not traced: the path from slot `DM(0xB135C)` to the strip transmit buffer, and what `pre` (`DM(0xC2952)`) and `DM(0xC10BC)` carry when they are not 1.0.
- Not compared with hardware.
