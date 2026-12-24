# Delay on the FX bus: the dry note with a feedback effect, and the bus scale

- **Checked date:** 2026-12-23; section 2 and 3 rewritten 2026-12-24 (the scale is settled).
- **Sources (local, never committed):** OS v1.66 ARM and DSP images; ARM boot captures of the factory programs `Sidechain Whl II` (`CHOR` on the delay), `B3 Jazz Split` (`SPACE`) and `B3 Old Forest` (`tools/arm_bulk_tables.py capture --eeprom`); `lle_golden` scenario `pno-key` with `NS4_LLE_BOOT_POOLS=1` (D312); `tools/lle_fx_bus.py`; for section 2 also ARM boot captures of `B3 Jazz Split` and `Vintage Vox J3` with `tools/lle_fx_delay_scale.py`. Numbers and addresses only.
- **Question:** the delay-feedback ports and `delay_line` rest on two ASSUMED points: that the hardware colours the dry note, and that the engine's sample scale is the FX bus scale. What can the firmware say about each?

## 1. The dry note: the ARM links the effect after the delay, on the same buffer

`lle_fx_bus.py links`. The earlier notes installed the two records in the harness rig; here the ARM itself links them from the recalled program.

| Program | Delay record | Next record | Input buffer of both |
|---|---|---|---|
| `Sidechain Whl II` | `0x1208AF` (synth), `0x1206B0` (piano) | `0x123798` (`CHOR`, [fx-delay-chorus](fx-delay-chorus.md)) | the same (`0xC0460`, `0xC0470`, `0xC0478`) |
| `B3 Jazz Split` | `0x1208AF`, `0x1206B0` | `0x123C0F` (synth), `0x123ABE` (piano) (`SPACE`, [fx-delay-space](fx-delay-space.md)) | the same (`0xC0458`, `0xC0460`, `0xC0470`) |

The delay rewrites its buffer with dry plus repeats, so the second record processes the dry note. **VERIFIED** (LLE, ARM-linked, `CHOR` and `SPACE`). `VIBE`, `FLAM` and `ENS` were wired in the harness only ([fx-delay-vibe](fx-delay-vibe.md), [fx-delay-flam](fx-delay-flam.md), [fx-delay-ens](fx-delay-ens.md)). No hardware recording.

## 2. The bus scale: settled by the words on each side of the delay

The delay routine keeps a peak meter of its own input (context words `+7..+0xA`). `lle_fx_delay_scale.py` changes one level word and reads that meter and the host output. A word in front of the delay moves the meter; one behind it leaves the meter bit-identical.

| Unit (delay record, chip) | Word changed | Delay input meter | Host output | Side |
|---|---|---:|---|---|
| Synth A (`0xC1D0A`, FX core 1) | row 2, `0.25`, x2 | x1.9964 | moves by one bus signal | in front |
| | row 7, `3.25`, x2 | **x1.0000** | the same change | behind |
| | layer level `(v / 127)^2`, x4 | **x1.0000** | moves by about three | behind |
| Piano B (`0xC1E22`, FX core 1) | row 1, `1.14`, x2 | x1.9997 | moves | in front |
| | row 6, `2.5`, x2 | **x1.0000** | moves | behind |
| | layer level, x0.25 | **x1.0000** | moves | behind |
| Organ A (`0xB289A`, PNO core 1) | layer word `1.6 (v / 127)^2`, x0.5 | x0.5040 | moves | in front |
| | second word `1.3` (`DM(0xB2FF0)`), x0.5 | **x1.0000** | the same change | behind |

VERIFIED (LLE, one program per unit; `python tools/lle_fx_delay_scale.py {synth,piano,organ} DIR --out OUT`). Two more readings of the same harness, same tag:

- A constant 0.25 on the piano B slots with the chain cut after the delay record approaches `0.25 * 1.14 * 2.5 = 0.7125` on the bus (0.7109 after 3,000 ticks, still rising): no other gain sits between the slot and the bus.
- With a constant input the piano level word at 0.25 scales the host's DC by 0.2507, and host over bus is the master word 0.1866.

So, with `M = 0.1866` (`DM(0xB651A)`) and the DAC's x2, the dry output of a delay input `d` is `2 M w d`:

| Unit | `w`, the word behind the delay | Fader | `2 M w` | Bus value per unit of DAC fraction |
|---|---:|---|---:|---:|
| Synth | 3.25 | behind the delay | 1.2129 | **0.8245** |
| Piano | 2.5 | behind the delay | 0.9330 | **1.0718** |
| Organ | 1.3 | **in front** of the delay | 0.4852 | **2.0611** x the layer's `(v / 127)^2` |

The engine's sample is a DAC fraction (`level_chain.rs`), so those are the factors between the engine and the firmware at the delay input for the same output level. The earlier candidates, 2.68 and 0.135, are both wrong: 2.68 left out the word behind the delay.

**Cross-check (arithmetic on earlier measurements).** `Velvet Grand` C4: the SMP ring peaks at 0.138 ([organ-fx1-bus](organ-fx1-bus.md) s4), so the piano delay reads `0.138 * 1.14 = 0.157`. The native `--firmware-piano-chain --firmware-piano-fx1` render is 0.151 of the DAC, which times 1.0718 is 0.162: 0.3 dB apart.

**What this does not settle.**

| Open | Why |
|---|---|
| Native voice level | The factors assume the native voice is as loud as the hardware's. Where it is not, the delay sees the same offset (default piano and organ against the firmware chain: [organ-fx1-bus](organ-fx1-bus.md) s5) |
| Stages in front of the delay | Mod, amp / EQ and compressor gains are the native chain's own ports; their levels were not compared here |
| Program Level | Where the firmware applies it (before or behind the delay) is not traced; the port assumes behind |
| Piano layer A, synth B and C, organ B | The same rows and the same code, not run: ASSUMED |
| Hardware | No recording |

## 3. How much the scale matters to the delay

`cargo test -p nord-core --lib tests_delay_bus_scale -- --nocapture`: the engine delay (`delay_line`, feedback 0.8, 20 ms), each `delay_filter` mode, run with its samples at each unit's scale and back; level of the difference from the unscaled run after the burst, in dB.

| Burst level | Scale (unit) | Mode | Off | Low-pass | High-pass | Band-pass |
|---|---|---|---|---|---|---|
| 0.05 | 0.8245 (synth) | Digital | -51.2 | -22.1 | -52.1 | -24.0 |
| 0.05 | 1.0718 (piano) | Digital | -60.1 | -32.6 | -60.9 | -34.1 |
| 0.05 | 2.0611 (organ, level 127) | Digital | -54.1 | -24.7 | -55.1 | -24.0 |
| 0.05 | 0.524 (organ, level 64) | Digital | -36.8 | **-4.9** | -37.6 | **-5.2** |
| 0.3 | 2.0611 (organ, level 127) | Analog | -35.1 | -34.8 | -36.7 | -40.4 |
| 0.3 | 0.524 (organ, level 64) | Analog | -42.0 | -39.9 | -43.7 | -46.6 |

On synth and piano units the engine's own scale was within 1.7 dB of the firmware's, and the difference stays 22 dB or more under the signal. It is large on an organ unit with the fader down, where the firmware delay gets a much quieter signal than the engine's.

In the delay, the level stage's floor and cap and the Analog shaper see the absolute level; its line also stores 16 bit short floats, whose step is relative to the value. `CHOR` and `SPACE` were **not** run at another scale: that they do not depend on it is **ASSUMED**.

## 4. Port

`FirmwareFx::delay_bus_scale` (`--fx-delay-bus-scale`, off by default, `fx/fw_delay_bus.rs`, [D1430](../decisions/D1430-the-delay-bus-scale-is-an-opt-in-switch.md)): the delay stage multiplies its input by the factor above and divides its output by it. What the firmware has in front of its delay (the organ layer's fader, the 2.85 of `--firmware-piano-fx1`) is applied by the rack ahead of the delay and skipped by the mix, so the organ delay hears a quiet fader as the firmware does and a fader move never rescales what the line or the reverb already hold (`engine/tests_fx_bus.rs`). Limit: the program level is taken as behind the delay.

## Implications

- The wiring premise of `--fx-delay-fb-chorus` and `--fx-delay-fb-space` is confirmed against the firmware: the ARM links them after the delay. D1223 and D1227 still keep both off until a hardware recording shows the colour, and that condition stands. Their independence of the bus scale is ASSUMED.
- The bus scale no longer blocks `--fx-delay-line` and `--fx-delay-analog`: run them with `--fx-delay-bus-scale`. A default flip still needs matched voice levels on organ and piano, or a recording.

## Follow-ups

1. A hardware recording of one short note with a feedback effect.
2. The same ARM-linked check for `VIBE`, `FLAM`, `ENS`.
3. Where the Program Level word sits relative to the delay.

## Reproduce

```bash
cargo build --release -p nord-tools --bin lle_golden
cargo build --release -p nord-core --bin ns4
# the native level of the same program and note
target/release/ns4 render-patch "B3 Old Forest.ns4p" --note 60 --velocity 100 --frames 17000 --hold 17000 --wav native.wav
# one EEPROM and boot capture per program
uv run --with unicorn --with capstone python tools/lle_pump_clock.py patch --eeprom BASE.eeprom \
    --program P.ns4p --value 0 --out P.eeprom
uv run --with unicorn --with capstone python tools/arm_bulk_tables.py capture \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --eeprom P.eeprom --out BULK
# DIR: arm/bank0_*.bin, arm/eeprom-organ.bin = P.eeprom, FX/, PNO/, boot_log.jsonl
NS4_LLE_BOOT_POOLS=1 NS4_LLE_DM_TRACE=fx1:C0458:64 NS4_LLE_DM_TRACE_FILE=T \
    target/release/lle_golden --dir DIR --scenario pno-key --ticks 6000 --write --pins PINS --wav WAV
python tools/lle_fx_bus.py links WAV/pno-key_6000
python tools/lle_fx_bus.py gain T WAV/pno-key_6000.wav
python tools/lle_fx_bus.py scale WAV/pno-key_6000.wav native.wav
# section 2: DIR as above with the EEPROM and boot log of `B3 Jazz Split` (synth, piano) or `Vintage Vox J3` (organ)
python tools/lle_fx_delay_scale.py synth DIR --out OUT
```

The `--value 0` of `patch` is the stored keyboard-sync value of these programs, except where the program stores another.
