# Stress sweep of the native engine over the factory programs

Checked date: 2026-12-27
Sources: factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (local, `.reference/`), `main` at `9cdbb32f`, default `FirmwareOptions` without an OS update file, `crates/nord-tools` `stress_sweep`, `tools/stress_report.py`; Nord Stage 4 User Manual (v1.4x, "Seamless transitions").
Question: does the native engine survive busy MIDI on every factory program at several host rates and block sizes, and what would a player hear?

## 1. Method

| Item | Value |
|---|---|
| Programs | all 384 |
| Script | seeded per program (`stress::script`): 6 note chord, fast repeats of one key, sustain pedal with a 30 ms re-pedal, random keys, pitch bend, mod wheel, aftertouch, a program change to another program at 2.4 s with notes sounding, everything released by 4 s, 5 s tail |
| Rates, blocks | 48 kHz at 32, 64, 512 and irregular (1 to 1024); 44.1 and 96 kHz at 64 and irregular |
| Engine | built as the standalone builds it (`reserve_audio_stages` and preloads), program change as the app does it (`apply_program`, then every sound bank replaced) |
| Host | 4 vCPU Intel Xeon 2.1 GHz cloud VM, Linux, release build |

Thresholds are tool conventions (ASSUMED). Rerun:

```bash
cargo build --release -p nord-tools --bin stress_sweep
for s in 0 1 2; do ./target/release/stress_sweep <backup.ns4b> --every 3 --skip $s > shard$s.jsonl & done; wait
python tools/stress_report.py shard*.jsonl
```

About 70 minutes on the host above. Each shard holds about 4 GB (decoded pianos).

## 2. Findings, ranked by audible impact

| Rank | Finding | Extent | Audible |
|---|---|---|---|
| 1 | A program change cuts or jumps sounding notes and clicks | 100 of 384 programs have a step over 0.1 full scale at the change, at least 3 times the largest step in the 100 ms before | Yes |
| 2 | 96 kHz block time exceeds the block on this host for heavy programs | 9 of the 12 heaviest programs over 1.3 at p99.9 with 3 workers | Dropouts on a host this slow |
| 3 | Host rate differences | `ScissorSplit Whl` 3.3 dB at 44.1 kHz (known, bean `ns4-7l7r`); `Space Drama II` 5.7 dB in a quiet release tail; 14 other programs differ in one band at -40 to -49 dBFS | Level: yes. Bands: unlikely |
| 4 | Output limiter | acts on 128 of 384 programs at 48 kHz, over 0.1 % of frames in 6, at most 0.59 % (`Synth Clarinet`) | Unlikely |

Nothing found in: panics, NaN or Inf, differences between block sizes (bit identical in every take), stuck synth gates or piano voices, output that keeps sounding after release, allocator calls in `handle_midi`, `process_block` or the program change (0.21 ms at most).

### 2.1 Program change

The manual says sustaining notes are maintained across a program change. The engine does not do this: `PianoLayer::replace_sound` and `SynthLayer::replace_sample` deactivate every voice at once, and `apply_program` applies the new levels and parameters to voices that are sounding, with no ramp. Both the standalone (`audio/callback.rs`) and the plugin (`loader.rs`) take this path.

Largest steps at 48 kHz (full scale 1.0): `PWM Pan Pad` 0.90, `FM Cloud Whl` 0.74, `Fan Club Piano` 0.52, `Choral Pad` 0.51, `Distorted Whl II` 0.49.

Attribution on 8 of the worst, with one half of the change at a time: `apply_program` alone reproduces the step in 7 (or most of it), the bank swap alone in 1 (`70s CP Strings`, 0.46). So a fade in `replace_sound` would not be enough. The step metric does not separate a click from a sharp new attack; the change script starts no note at the change frame.

No fix PR: keeping old voices on the old program's sound, filter and FX is a design change across piano, synth, organ and the FX racks.

### 2.2 Block time

Share of the block duration, `--workers 3`, 64 frames, the 12 heaviest programs, one process:

| Rate | p99.9 | Worst block |
|---|---|---|
| 48 kHz | 0.31 to 1.07 | up to 2.44 |
| 96 kHz | 0.71 to 2.20 | up to 10.19 |

The single worst block is sensitive to the VM's scheduling; use p99.9. Not measured on a user class desktop, and not with real-time thread priority. Single core figures (no workers) are higher and are not what the app runs.

### 2.3 Host rate

The rate comparison takes the script's one second windows. A held chord (`fw_parity_sweep --rates`) on six of the outliers is flat across rates to 0.6 dB, except the quiet air band at 96 kHz (up to 4.9 dB on `Crunch Synth`). Removing the program change (`--without change`) removes the difference for `C and G`, `The Long Dark Whl` and `Space Drama II`, so those come from state carried across the change, not from the target program. `Space Drama II` 5.7 dB is one release tail window with the band at -62 dBFS. The other outliers were not attributed.

## 3. Limits

- Default engine options only; the opt-in firmware paths, the LLE engine, multitimbral routing, the four output pairs and MIDI program change through the host's library were not exercised.
- No OS update file, so file backed tables are absent.
- Stuck organ notes are caught only by the sustaining output check (the organ has no voice gate to read).
- Each program changes to one seeded other program.
- A take's limiter figure depends on this script's density.

## Implications

The engine is robust under this load. The one defect most players would hear is at a program change. `reserve_audio_stages` is required for an allocation free audio path: an engine built without it allocates the firmware reverbs and delay stages on their first frame.

## Follow-ups

- Decide the program change design (seamless transitions, or at least a short declick of the outgoing sound). Bean `ns4-st7r`.
- Measure 96 kHz block time on a desktop CPU.
