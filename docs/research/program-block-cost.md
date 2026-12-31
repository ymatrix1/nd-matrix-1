# Block cost of every factory program, 2026-12-23 against 2026-12-26

- **Checked:** 2026-12-26.
- **Sources:** factory backup v1.66 (local, never committed), OS v1.66 update file as `NS4_WAVE_TABLES`; `main` @ `25e15915` (2026-12-23) against `main` @ `4a39194d`; `program_cost` (`crates/nord-tools`); `ns4 bench`; `valgrind --tool=callgrind`. Linux x86_64 KVM guest, 4 vCPUs, release build. Bean `ns4-c882`, TD-14.
- **Question:** did any program or stage get slower, what can be recovered bit for bit, and what would changing bits buy?

```bash
NS4_WAVE_TABLES="<update .exe>" cargo run --release -p nord-tools --bin program_cost -- "<backup>.ns4b"
```

`program_cost` renders each program on one thread (no FX workers), 10 keys and the sustain pedal, 400 blocks of 128 frames, and prints mean, p50, p99, max and a hash of the output.

## 1. All 384 programs

One pass, ms per block ([data/program-cost-2026-12.csv](data/program-cost-2026-12.csv)).

| Build | mean: median | p95 | max | sum of means | programs with mean > 1.6 ms | with p99 > 2.6 ms |
|---|---|---|---|---|---|---|
| 2026-12-23 | 0.80 | 1.69 | 2.94 | 337 | 25 | 12 |
| `main` | 0.91 | 1.82 | 2.68 | 377 | 35 | 20 |
| optimised | 0.84 | 1.69 | 2.23 | 345 | 20 | 15 |

`main` against 2026-12-23: median ratio 1.12, sum +12 %. A single pass on a shared guest has outliers of tens of percent per program; use section 2 for named programs.

## 2. Programs that got slower

Median of 3 runs, builds alternated, mean ms per block.

| Program | 12-23 | `main` | change | optimised |
|---|---|---|---|---|
| Distorted Whl II | 1.33 | 2.29 | +73 % | 1.37 |
| Dynamic Trumpet | 0.63 | 1.06 | +69 % | 0.69 |
| Vibra-Spin Whl | 2.29 | 3.28 | +43 % | 2.25 |
| Eddie OB | 1.28 | 1.72 | +34 % | 1.37 |
| Silk Pad | 0.63 | 0.79 | +26 % | see note |
| Pizz Quintet Spl | 0.78 | 0.97 | +25 % | 0.94 |
| Space Bass | 0.78 | 0.97 | +24 % | 0.82 |
| Santoor Pluck | 1.11 | 1.35 | +22 % | 1.05 |

Silk Pad: the optimised repeat read 0.95; five further alternated runs gave 0.61 to 0.62 (`main`) and 0.60 to 0.61 (optimised) with one outlier of 1.02, and it executes fewer instructions, so 0.95 is host noise.

## 3. Stage that got slower

Instruction counts inside `process_block` (`callgrind`), four of the programs that grew: +16 to +40 %. All hashes differ between the two dates, so the programs also sound different.

| Stage | What is new |
|---|---|
| Canonical and firmware rate converters (`fx/canon_rate.rs`, `fx/fw_rate_match.rs`) | converter streams that did not run on 12-23, from the Mod 2 at the DSP frame rate default ([D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md)) |
| Firmware Mod 1 / Mod 2 ports (`fw_chorus4`, `fw_chorus5`, `fw_spin`, `fw_vibe`) | 1.5 to 2 times the effect steps per block (call rate and frame rate defaults, [D1314](../decisions/D1314-ported-switches-with-a-firmware-check-on-by-default.md), D1467) |

The attribution to a decision is inferred from the flag names and the functions that grew; it was not bisected.

## 4. Bit-identical changes

Output hashes equal for 384 of 384 programs, and for `ns4 bench` `worst`, `typical`, `worst-fw-chorus`, `worst-fw-spin`.

| Change | Effect (instructions in `process_block`, programs that use the path) |
|---|---|
| `Pe::apply` inlined, so each call site's constant effect list compiles to plain moves | Mod 1 / Mod 2 ports 1.6 to 3 times cheaper (615 to 225 M on Vibra-Spin Whl) |
| `f32::floor` / `round` inline (`exact_round.rs`), casts in place of `floor` before an integer cast, `SincKernel::interpolate` reads an in-range window without a clamp per tap | 40 to 250 M fewer per program |
| `canon_rate` uses the shared FIR of `rate_fir.rs` | converter 20 to 25 % cheaper |

Whole bank: median ratio 0.94 against `main`.

`ns4 bench`, 1500 blocks, median of 5, ms per block:

| Scenario | workers | mean: `main` | optimised | p99: `main` | optimised |
|---|---|---|---|---|---|
| worst | 0 | 2.10 | 2.05 | 3.38 | 3.13 |
| worst | 3 | 0.99 | 1.01 | 1.16 | 1.16 |
| worst-fw-chorus | 0 | 2.61 | 2.25 | 3.98 | 2.74 |
| worst-fw-chorus | 3 | 0.99 | 0.97 | 1.39 | 1.22 |
| worst-fw-spin | 0 | 2.99 | 2.44 | 3.96 | 3.36 |
| worst-fw-spin | 3 | 1.13 | 0.94 | 1.51 | 1.26 |
| typical | 0 | 0.70 | 0.70 | 0.90 | 1.02 |
| typical | 3 | 0.43 | 0.48 | 0.57 | 0.58 |

With 3 workers this host meets 1.6 ms mean / 2.6 ms p99 in every scenario, on `main` too. It is about twice as fast as the guest that recorded 1.78 / 3.26 ms ([fx-worker-pool](fx-worker-pool.md) section 6), so that record is not comparable.

## 5. Options that change bits or CPU support (not applied, owner's choice)

12 heavy programs, mean of 400 blocks (best of 3), one thread. "Band" is the largest third-octave level difference per program over 1 s (bands within 40 dB of the loudest); "diff" is the power of the sample difference against the signal, which for a changed latency or LFO phase is large even when the bands are not.

| Option | time: median / best | band: median / worst | diff |
|---|---|---|---|
| Firmware reverb in `f32` instead of the 40-bit format (`Reverb<f32>`, `ReverbMulti<f32>`, both already in the code) | -9 % / -42 % | 0.00 / 0.00 dB | -102 dB (-96 dB over 8 s, -10 % / -44 %) |
| Build for `x86-64-v3` (AVX2, needs a CPU from about 2013) | -4 % / -8 % | bit identical on these 12 | none |
| Rate converters with 8 zero crossings instead of 16 | -5 % / -8 % | 0.20 / 1.46 dB | +3 dB (latency changes) |
| `--legacy-fx-rate` | -5 % / -9 % | 1.85 / 5.66 dB | +3 dB |
| `--legacy-reverb` | -26 % / -68 % | 1.72 / 4.60 dB | +3 dB |
| `--legacy-fx-ports` | -41 % / -75 % | 3.33 / 7.26 dB | +4 dB |
| `--legacy-mod2-fw-rate` | 0 % / -4 % | 1.80 / 2.43 dB (4 of 12 change) | -3 dB |
| `--legacy-mod-call-rate` | 0 % / -3 % | 0.96 / 2.86 dB (6 of 12) | -12 dB |

The `--legacy-*` switches give up firmware matches; their errors are distances from the current default, not from hardware. No listening test was run.

## Implications

- The reverb in `f32` is the one option with a large gain and no measurable error. It would give up the word for word match with the DSP (`tests_fw_rvb_golden.rs`) as the default.
- The worst programs on one thread are still over 1.6 ms (20 of 384).

## Follow-ups

- Not measured: Windows, macOS, aarch64, a DAW, the FX workers per program, block rate control updates.
- The Leslie routine and the B3 were left alone (other sessions own them).

## 6. Second round (2026-12-26, W23)

- **Sources:** `main` @ `be066b4c`, factory backup and OS v1.66 update file (local), `callgrind` toggled on `process_block`, `ns4 bench`, `program_cost`. Same kind of guest as above.
- **Baseline here:** `ns4 bench`, 1500 blocks, 128 frames, mean / p99 ms: `worst` 2.87 / 4.23 on one thread and 1.02 / 1.53 with 3 FX workers; `typical` 0.89 / 1.50 and 0.52 / 1.05; `worst-fw-spin` 3.58 / 5.58 and 1.35 / 2.05. With workers this host meets 1.6 / 2.6 ms; `worst` does not meet 0.8 ms.

### Applied, bit identical (384 of 384 program hashes)

| Change | PR | Gain |
|---|---|---|
| SMP piano kernel: the six taps rounded in vector form, no per tap clamp inside the recording | #1703 | kernel -33 % instructions, block -3 % on a piano program |
| Firmware reverb kernels also built for AVX2 and BMI2, chosen at run time | #1722 | block 0 to -3 % (`worst`, one thread: 2.92 to 2.85 ms median mean) |

`callgrind` 3.22 stops with SIGILL in the wide multi-tap wrapper (an encoding it does not decode).

### Hot spots left for later

Share of `process_block` instructions in `ns4 bench --scenario worst` on one thread. These files were changed by open pull requests or other sessions.

| Hot spot | Share | Blocked by |
|---|---|---|
| `synth`: `SynthLayer::render_voices` (with `FwStageState::sample_at`, 12 % on Calling Whl) | 24 % | #1706, #1678, #1595, #1558, #1541 |
| `piano.rs`: `render_frame`, `sample_stroke_stereo_at` | 14 % | #1444 |
| `fx/mod.rs`: `LayerFxChain::process_frame_stages`, `apply_morph` | 11 % | #1723, #1717, #1371 |
| `organ`: tonewheel render | 7 % | organ sessions |

### Bit-changing option, re-measured with both changes' reverb kernels

Reverb in `f32` (`FwReverb = Reverb<f32>`, `FwReverbMulti = ReverbMulti<f32>`), against the AVX2 build of this round, nine heavy programs, one thread, median of 3: block mean **-9 % median, -4 to -14 %**. Level and sample error are those of section 5 (0.00 dB, -102 dB), not measured again. The other rows of section 5 were not re-measured. Not applied: the owner decides.

## 7. Third round (2026-12-31)

- **Sources:** `main` @ `47e74ac7`, `ns4 bench`, `render_hash`, `callgrind` toggled on `process_block` (300 blocks, one thread). Linux x86_64 KVM guest, 4 vCPUs (Intel Xeon, 2.1 GHz), release, rustc 1.100.1. No factory backup and no update file: `program_cost` and the scenarios `organ-b3-scanner-only` / `organ-b3-exact` were not run.
- **Scope:** only files that no open pull request changed that day.

### Applied, bit identical

`render_hash` (`8e4bdf6e...f069f7`) and the hashes of 16 `ns4 bench` scenarios at 0 and 3 FX workers are equal before and after.

| Change | Where |
|---|---|
| Rate matcher and converter FIR: four taps per SSE2 operation, both channels in one register, same additions in the same order | `fx/rate_fir.rs` |
| Chorus / delay ring read and scanner ring read without `fmodf`; scanner `floor` once, inline | `fx/mod.rs`, `organ/scanner.rs`, `phase_wrap.rs` |
| Resonance smoother parity test without `fmod` | `synth/fw_res_smoother.rs` |
| Filter Drive step rounded inline | `synth/fw_voice_drive.rs` |

| Instructions in `process_block` | before | after |
|---|---|---|
| `worst` | 11,873 M | 11,366 M (-4.3 %) |
| `worst-fw-chorus` | 13,237 M | 12,542 M (-5.2 %) |
| `typical` | 4,079 M | 3,864 M (-5.3 %) |

`ns4 bench`, 2000 blocks, median of 5, builds alternated, ms per block:

| Scenario | workers | mean before | mean after | p99 before | p99 after |
|---|---|---|---|---|---|
| worst | 0 | 2.260 | 2.200 | 2.901 | 2.637 |
| worst | 3 | 0.881 | 0.842 | 1.065 | 1.007 |
| typical | 0 | 0.723 | 0.698 | 0.803 | 0.772 |
| typical | 3 | 0.499 | 0.488 | 0.602 | 0.589 |
| worst-fw-chorus | 0 | 2.583 | 2.467 | 2.910 | 2.907 |
| worst-fw-chorus | 3 | 0.953 | 0.956 | 1.241 | 1.305 |
| worst-fw-spin | 0 | 2.754 | 2.718 | 3.151 | 3.213 |
| worst-fw-spin | 3 | 1.038 | 1.002 | 1.342 | 1.227 |

The time gain (0 to 5 %) is close to the run to run spread of this guest; the instruction counts are the firmer figure.

### Measured, not applied: profile-guided optimisation

`-Cprofile-generate`, trained on `ns4 bench` `worst` and `typical` (1000 blocks each), then `-Cprofile-use`, on the source before the changes above. All 32 hashes equal the plain build (`render_hash` not run on this build). One run per scenario:

| Scenario | workers | mean: plain | PGO |
|---|---|---|---|
| worst | 0 | 2.12 | 1.89 |
| worst | 3 | 0.86 | 0.80 |
| typical | 0 | 0.70 | 0.65 |
| release | 0 | 0.86 | 0.72 |
| organ-farfisa | 0 | 0.82 | 0.61 |

It changes the release builds, not the source, so it is the owner's choice. Not measured: Windows, macOS, the plugin and the app binaries, a training set other than the bench.

### Left

`synth/render.rs` (`render_voices`, 31 % of `worst`), `piano.rs`, `organ/tonewheel.rs`, `organ/b3_wheels.rs` and `synth/fw_ladder.rs` were changed by open pull requests.

