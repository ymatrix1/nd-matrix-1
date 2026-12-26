# Firmware Leslie: cheaper executor, same bits (page table of the memory windows)

- **Checked:** 2026-12-05
- **Sources (local, never committed):** `crates/nord-core/src/fx/fw_leslie*.rs` (this branch), a scratch benchmark (not committed) calling `FwLeslie::process_block` 20,000 times on a sine input, `ns4 render-patch "Program/Bank A/B3 Chords n Solo.ns4p" --backup ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --wav out.wav --notes 48,60,64,67,72 --frames 480000 --hold 450000 --firmware-all --firmware-routing [--leslie firmware ...]` (release, process CPU time) of `origin/main` against this branch. Numbers only.
- **Question:** the firmware Leslie costs 1.2 s of CPU per second of audio ([leslie-default-flip-evidence](leslie-default-flip-evidence.md) s3); can its executor be made cheaper while every output bit stays the same?

## What was done

The generated port (`fw_leslie_main_*.rs`, 1,886 straight-line steps per call, only two loops of 62 iterations) looked up every address by scanning up to 15 memory windows. `fw_leslie_pages.rs` maps each 64 word page to the (at most 3) windows that overlap it, in window order, so the first hit equals the scan; a page with more overlaps makes the map fall back to the full list. `Leslie::set_speed_words` and `set_drive` store a word only when it changed (the organ layer calls both every frame; the routine never writes these words). No allocation on the audio path; the generated files are untouched (`tools/fx_leslie_rust_gen.py` still reproduces them).

## Results

| Measure | Before (`origin/main`) | After | Status |
|---|---|---|---|
| Executor, one call (2 frames), single precision, ring `advance` | 13.4 us | **9.0 us** (-33 %) | EMPIRICAL (release, 20,000 calls, loaded host) |
| Same, 40 bit path (`FwLeslieE40`) | 18.8 us | 14.8 us | EMPIRICAL |
| `render-patch`, 10 s, engine rotary | 4.1 s CPU | 4.1 s CPU | EMPIRICAL |
| `render-patch`, 10 s, `--leslie firmware` | 16.5 s CPU | **13.2 s CPU** | EMPIRICAL |
| Leslie share (both organ layers), CPU per second of audio | 1.24 s | **0.90 s** (-27 %) | EMPIRICAL |
| Per 128 frame block (2.67 ms of audio) | 3.3 ms | 2.4 ms | derived |
| Output hashes | identical WAV hashes for default ring, `--leslie-ring firmware` and `--leslie-drive program`; 20,000 call hashes of the executor equal for the three rings and the 40 bit path | | VERIFIED (run, tests `tests_fw_leslie_speed`) |

Equal bits: `the_single_precision_path_keeps_its_output_bits_for_every_ring`, `the_40_bit_path_keeps_its_output_bits` (hashes taken before the change), `redundant_word_writes_change_nothing`, `the_page_table_gives_the_same_slot_as_the_window_scan` (every address around the Leslie windows and around adjacent, overlapping and over-full window sets), and the existing oracle goldens (`tests_fw_leslie_golden`: bit exact against the oracle, all pass).

## What did not help

| Try | Result |
|---|---|
| `#[inline(always)]` on every access and operation helper | slower: 12.9 to 14.6 us, 40 bit path 50 us (code growth) |
| `#[inline(never)]` on them | slower warm (13.2 us), no gain in the full render (13.3 s CPU) |
| `codegen-units = 1` | no change (9.1 to 10.4 us) |
| Removing the window lookup altogether (ablation, wrong output) | 7.2 us: the lookup is now at most 20 % of the call |

## Blocker that remains

The budget is **not met**: 0.90 s of CPU per second of audio is 2.4 ms per 128 frame block, three times the 0.8 ms of the whole engine (TD-14). The cost is spread over about 1,400 straight-line steps of about 5 ns (typed `V` register pairs, 835 float operations in two lanes, 475 pair loads, 203 stores); there is no hot loop to cut. The next step is an executor that does not interpret tagged registers: a planner that types every register (word or float) at generation time, resolves the constant addresses (`I1`-relative rows and the fixed windows) to memory offsets, and keeps the registers in plain `f32` / `u32` arrays, the way the B3 Bass stage was made fast (D192, D198, D208). That is a change of `tools/fx_leslie_rust_gen.py` and of the 140 KB of generated code, checked by the same oracle goldens and the fingerprints added here. Not done in this change; done in D302 (section below), with the generator in `tools/fx_leslie_typed_gen.py`.

## Typed port and direct address table (D302, 2026-12-07): about 1.9x cheaper per call, same bits

- **Reproduce:** `python tools/fx_leslie_typed_gen.py --check` (the typed files equal the generator output); `cargo test --release -p nord-core --lib tests_fw_leslie` (tagged against typed state after every call, goldens); the per-call time is a scratch test that builds `Core::<f32>::new()`, sets the speed words `0x22b00, 0x26000, 0x15d00` and times `Core::call` over 3,000 rows of the test generator (best of 40, release), once with `native = false` (tagged) and once with `native = true`; the render is `ns4 render-patch "Program/Bank A/B3 Chords n Solo.ns4p" --backup ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --wav out.wav --notes 48,60,64,67,72 --frames 480000 --hold 450000 --firmware-all --firmware-routing --leslie firmware` on `origin/main` (before D302) and on this branch, WAV hashes compared and process CPU time read. The scratch timer is not committed, so the per-call figures are EMPIRICAL on one loaded host and not reproducible from the repository alone.

- **Checked:** 2026-12-07. **Sources (local):** `tools/fx_leslie_typed_gen.py` (reads only the model's syntax tree, `tools/fx_model_leslie.py`), `crates/nord-core/src/fx/fw_leslie_typed_*.rs`, a scratch timing of `Core::call` on 3,000 rows (best of 40, release, loaded host), `ns4 render-patch "Program/Bank A/B3 Chords n Solo.ns4p" --backup ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --wav out.wav --notes 48,60,64,67,72 --frames 480000 --hold 450000 --firmware-all --firmware-routing --leslie firmware` of `origin/main` against this branch (process CPU time). Numbers only.
- **Question:** the cost of the port is its executor (the register tags and the window lookup per access), not the number format (the f64 registers of D300 did not help). Does resolving the tags when the code is generated, plus a direct address table, make the port cheaper while every state bit stays the same?

What was done:

1. The register tags (`V::W` word / `V::F` float per lane) are resolved at generation time: a lane is a `u32` local, an `F` local, or a `V` where two kinds join (a conditional move of a word and a float, the entry of the routine). Flags, `I/M/L/B`, the pair stores and the loop counts keep the model's semantics. A loop carries the joined type of the lanes it assigns. The callee (two nested `do` loops) is typed the same way.
2. A direct table from word address to `mem` index over the span of the windows (5,734 words in 15 windows over 0x4E000 addresses, 1.2 MB, only the touched entries are hot), first window wins, the same words as the window scan; a pair is read or written in one go when the window that serves its first word holds both words (the `left >= 2` case of the tagged `ld` and `wr2`), otherwise as two single accesses. The window scan stays as the fallback for a span over 2 M words.

| Measure | Tagged port (`origin/main`) | Typed port | Status |
|---|---|---|---|
| `Core::call`, single precision, one call (2 frames) | 14.4 to 15.0 us | **7.9 to 8.2 us** (1.8 to 1.9x) | EMPIRICAL (best of 40, loaded host) |
| the direct address table alone (tagged port) | 16.0 us | 14.8 us | EMPIRICAL |
| State after every call | | every register with its tag, `I/M/L/B`, flags and every memory word equal: 600 + 300 + 400 + 200 calls single precision (slow speed words, x3 / x12 speed words, two more rings, drive words, 200 at zero speed), 300 calls on the 40 bit path | VERIFIED (`tests_fw_leslie_native.rs`) |
| Oracle goldens and fingerprints | pass | pass with the typed port on (the default) | VERIFIED (`tests_fw_leslie_golden`, `tests_fw_leslie_speed`) |

Render numbers (`render-patch` of `B3 Chords n Solo`, five notes, 480,000 frames, `--firmware-all --firmware-routing`, process CPU time, alternating the two binaries): `--leslie firmware` 19.2 and 19.9 s on `origin/main`, 18.8 and 18.9 s on this branch; engine rotary 10.0 s on both. The WAV hashes are identical (`A20A62AF706263FB` for `--leslie firmware` on three runs of the two binaries, `07A1D25102715305` for the engine rotary). EMPIRICAL (loaded host). The render gain is small because the processor is only about a third of the difference between the two runs (240,000 calls of 14.8 us is 3.6 s; the rest is the stereo path and the stages after it that the firmware Leslie turns on); per 128 frame block the processor is now 64 calls of about 8 us, 0.5 ms (derived, was 0.95 ms).

What it does not do: about 5 ns per step remain. The lookups were 20 to 25 % of a call in the earlier tagged port (an ablation of the page table work, not repeated on the typed port; the typed-path cost breakdown was not measured); the rest is the flush of a denormal at every read and every result (the DSP's rule, needed for the same bits) and the memory traffic of the pair loads; not profiled step by step. A one block probe (PR 877, hand written flat arrays, same bits) was 13x on the simplest block, so flat hand written kernels on the hot blocks can still beat the typed port, at the price of their own window checks and tests. The 40 bit path is also typed and bit identical but is not the default and was not timed.

## Second attempt: f64 registers (D300, 2026-12-07): no gain, not pursued

- **Checked:** 2026-12-07. **Sources (local):** a scratch `Fp` implementation on plain `f64` (registers `f64`, a store rounds to the 32 bit significand and keeps the stored `f32`, the technique of the Bass fast mode, D299) run through the same generated port, `FwLeslie::process_block` with the deterministic input of `tests_fw_leslie_speed`, 3,000 calls, best of 7, four runs on a loaded host (release). Not committed.
- **Question:** can the Bass fast mode (hardware f64, rounding only at stores) make the Leslie cheap enough to be a default, with the exact path as an opt-out?

| Path | us per call (four runs) | RMS error against the 40 bit path |
|---|---|---|
| 40 bit (`FwLeslieE40`, exact) | 17.3 to 29.5 | 0 |
| single precision (`FwLeslie`, what `--leslie firmware` runs) | 15.4 to 17.1 | -87.9 dB |
| plain f64 registers | 24.6 to 27.1 | -113.5 dB |

- **Result:** the f64 registers are not faster. The single precision path already is hardware float, and the 40 bit path already adds in `f64` (`fw_ext40.rs`, the integer path is only taken on a tie or a far add). A call is about 1,900 straight line steps of 5 to 8 ns each (tagged `V` registers, the window and page lookup of every access, flags per instruction); single precision and the 40 bit path are within 1.5x of each other although their arithmetic differs a lot, which suggests the arithmetic is a small part of a call (not profiled step by step). The f64 variant measured 7.5 us per call above the top of the single precision range (24.6 to 27.1 against 15.4 to 17.1 us, about 1.5x slower); the rounding of every float that becomes a word is a likely cause, also not profiled. Projected gain of the Bass technique here: below 1.0x. The gate (at least 1.5x) fails and nothing was implemented.
- **Side result:** f64 registers are 25.6 dB closer to the exact path than the single precision default (-113.5 against -87.9 dB RMS) at 1.5x the cost; not worth a mode.
- **What would pay:** the Bass route, hand written equations with untyped registers and direct memory (no tags, no lookups, constant addresses), est. 3 to 5x. It is safest written by hand: a typed generator would emit a second, larger set of firmware derived code, and D128 only lets that baseline shrink (`tools/fw-derived-baseline.txt`; the existing `fw_leslie_main_*.rs` are not listed there, so check `tools/check_fw_derived.py` before adding generated code). About 1,900 steps; one section at a time against the generated port as oracle, the same method as D299.

## Probe: one hand written step against the generated one (2026-12-07)

- **Checked:** 2026-12-07. **Sources (local, scratch test, not committed):** the 7-step interpolation block that `fw_leslie_main_a.rs` repeats (`MODIFY I6 += 0x41`, two pair loads, two multiplies, the PE swap, the add, a pair store; 8 blocks per run), copied verbatim from the generated port and run on `Core<f32>`, against the same equations on flat `u32` arrays with constant offsets and the single precision flush of `fw_ext40.rs`. 200,000 runs, best of 5, release, loaded host.
- **Question:** is the hand written route faster than the generated executor, as the Bass was (D299)?

| Version | ns per step | ns per 7-step block |
|---|---|---|
| generated (`Core<f32>`) | 6.39 | 44.7 |
| hand written, flat memory | 0.50 | 3.5 |

- **Equal bits:** all 64 words of the written window are identical after the run (asserted in the probe). EMPIRICAL for the one block shape; the whole routine is not ported.
- **Result:** about **13x** on this block. It is the simplest shape in the routine (no flags, no conditional moves, no circular pointers, one lookup free address pattern), so the whole routine will gain less; the 3 to 5x estimate is not contradicted and is probably conservative for the straight arithmetic parts. Not measured: the conditional steps, the circular buffers of the cabinet rows, the 40 bit path.
- **Implication:** the estimate that was based on the Bass now has a Leslie specific data point; the full port is worth doing section by section if the 0.8 ms budget matters. Not started.
## Implications

- The Bass fast mode (D299) does not transfer to the firmware Leslie: its cost is the executor, not the number format. The firmware Leslie stays at about 0.90 s of CPU per second of audio (2.4 ms per 128 frame block) and the 0.8 ms budget stays unmet.
- Single precision stays the `--leslie firmware` path; f64 registers are 25.6 dB closer to the exact path but 1.5x slower, so no mode is added.

## Follow-ups

- Flat hand written kernels on the hot blocks (the table interpolation groups of the first chunk, the FIR rows of the callee) if the 0.8 ms block budget still matters after D302; each against the typed port as the oracle.
- The earlier 8 minute render of `--leslie-ring firmware --leslie-drive program` came from a binary built with a deliberately broken window lookup (a scratch ablation), not from the Leslie; it is not reproducible on `origin/main`.

## Flat kernel for the callee FIR loop: not built (2026-12-07)

- **Checked:** 2026-12-07. **Source:** a scratch test counting the pc log of one call of the typed port (`Core::<f32>`, speed words `0x22b00, 0x26000, 0x15d00`, 40 rows). Numbers only.
- **Question:** is a hand-written flat kernel for the hot callee loop worth building (stop rule: under 1.5x on the Leslie share)?
- **Result:** one call is 1,886 steps. Only the FIR accumulate loop (pcs `0x12383c`, `0x12383f`) repeats: 62 iterations, 124 steps, **6.6 %** of the call. Every other pc runs once or a few times (nothing else above 8). The rest is 1,760 straight-line steps.
- **Bound (EMPIRICAL, derived):** an infinitely fast FIR kernel makes a call at most 1.07x faster (about 7.0 us to 6.5 us). That is under the 1.5x stop rule, so no kernel was written.
- **Block time:** the Leslie processor stays at about 0.5 ms per block (derived, 2 frames per call). The 0.8 ms whole-engine budget is **not met** and this path cannot meet it.
- **Implications:** the cost is the straight-line steps (about 3.7 ns each: denormal flush, tag stores, `dag_next`). Further gain needs per-step work removed in the generator (for example dropping the denormal flush where an operand is provably normal, or dropping `dag_next` when `l` is 0), not loop kernels.
- **Follow-ups:** those two generator ideas, each bit-exact against the tagged port.

Update 2026-12-08: the pair flag in the table entry (one lookup per pair, measured on the earlier version of this branch as 1.47, 3.75, 1.72, 1.91, 1.35 us to 1.25, 3.41, 1.51, 1.61, 1.22 us per chunk a..e, about 10 to 15 %) is now part of D302 itself, with the exact tagged rule (the window that serves the first word holds both words), after a review found the first version differed on overlapping windows. This branch holds no code change; those figures are from the first version and were not re-measured with the final one (EMPIRICAL, scratch timer, not committed). The result of the FIR kernel above stands: no kernel was built.

## Cold memory paths out of line, and the engine with the Leslie on (2026-12-24)

- **Checked:** 2026-12-24. The times were measured on `main` at `63337fe2`; the branch was rebased afterwards, without a new measurement.
- **Sources (local):** `crates/nord-core/src/fx/fw_leslie_access.rs`, `fw_ext40.rs`, `ns4 bench --scenario typical` and `organ-leslie` (new: `typical` with `--leslie firmware`), `valgrind --tool=callgrind`, a scratch timer of `FwLeslie::process_block` (3,000 calls, best of 40, not committed), `tools/pgo_release.py` with the `ns4` graph only. Numbers only.
- **Question:** does the firmware Leslie fit the 0.8 ms block budget, so that it can become the default later, without changing a bit?

### What changed

| Change | Why |
|---|---|
| A typed pair access inlines only the direct table hit; the window scan fallback is a `#[cold]` call (`fw_leslie_access.rs`) | The fallback was inlined about 700 times; the typed code was about 370 KB and is about 200 KB (`nm -S`, non-PGO) |
| The single precision flush compares in the float register (`flush_float`), same bits as the word flush | No float to integer round trip on every result |

Output: `ns4 bench` hashes equal before and after (`0x1338673fcf6c2a15` for `organ-leslie`, every run, release and PGO); the scratch timer hash equal; the oracle goldens and tagged-against-typed state tests pass. No allocation or lock added. No default changed.

### Processor alone

| Build | us per call (2 frames) | Status |
|---|---|---|
| release, before | 5.32, 5.34 | EMPIRICAL (scratch timer, two runs) |
| release, cold paths out of line | 3.94, 3.96 | EMPIRICAL |
| release, plus `flush_float` | 3.79 to 3.90 | EMPIRICAL |
| instructions in `Core<f32>`, release, 120 blocks | 417 M to 358 M (-14 %) | callgrind |
| instructions in `Core<f32>`, PGO, 120 blocks | 393 M to 368 M (-6 %) | callgrind |

### Engine, mean ms per 128 frame block

Host: 4 vCPU Xeon 2.1 GHz cloud VM, shared. 4 outputs, 2,000 blocks, median of 9 interleaved runs. "0" and "auto" are `--fx-workers`. EMPIRICAL.

| Build | Scenario | workers | unpaced before | unpaced after | paced before | paced after |
|---|---|---|---|---|---|---|
| release | `typical` | 0 | 0.840 | 0.837 | 1.143 | 1.140 |
| release | `typical` | auto | 0.521 | 0.534 | 0.776 | 0.786 |
| release | `organ-leslie` | 0 | 1.605 | **1.269** | 1.824 | **1.687** |
| release | `organ-leslie` | auto | 1.195 | **0.958** | 1.338 | **1.169** |
| PGO | `typical` | 0 | 0.959 | 0.835 | 1.149 | 1.173 |
| PGO | `typical` | auto | 0.543 | 0.530 | 0.740 | 0.737 |
| PGO | `organ-leslie` | 0 | 1.437 | 1.392 | 1.639 | 1.625 |
| PGO | `organ-leslie` | auto | 0.996 | 0.953 | 1.200 | 1.168 |

The absolute times move between sessions on this host. An earlier session of the same day, same code, read for `organ-leslie` with `auto`: release 1.005 to 0.714 unpaced and 1.291 to 1.107 paced; PGO 0.855 to 0.823 and 1.138 to 1.117.

### Same change in `bench --gui` (the app callback path)

`ns4 bench --gui --layers 3 --paced --blocks 3000`, with and without `--leslie firmware`, same VM. Callback path mean in ms. Output hashes equal before and after (`0xe40123a709a42acb` off, `0xc3fdfd2bf2eff757` on). EMPIRICAL.

| Build | Runs | Leslie off, before / after | Leslie on, before / after | Leslie cost, before / after |
|---|---|---|---|---|
| release | median of 7 | 0.717 / 0.731 | 1.056 / 0.893 | 0.34 / 0.16 |
| PGO | median of 5 | 0.649 / 0.673 | 0.889 / 0.852 | 0.24 / 0.18 |

- The worst block is block 0, 7.3 to 10.1 ms in the PGO runs, with and without the Leslie: it is not a Leslie cost.
- On the owner's PC (Ryzen 9 5900XT, `main` at `d89ca1f5`, reported by the coordinating session, not re-run here): off 0.771 ms (p99 1.031), on 1.299 ms (p99 1.900), 10 late blocks of 3000, block 0 at 8.1 ms. This branch has not been measured there.

### Result

- **The budget is not met.** `organ-leslie` with workers: 0.71 to 0.96 ms unpaced (under 0.8 in one session only), 1.11 to 1.17 ms paced. Without workers 1.27 to 1.69 ms.
- **The releases gain little.** They are PGO builds, and PGO already moved the cold paths out of line: -6 % instructions, 1 to 4 % of the block time, within the noise. The large gain is for plain release builds.
- On this host `typical` without the Leslie already costs 0.74 to 0.79 ms paced with workers and 1.14 to 1.17 ms without, so the whole preset cannot be under 0.8 ms there whatever the Leslie costs.
- `-Ctarget-cpu=x86-64-v3` (AVX2) reads about 10 % off a call (3.42 to 3.63 against 3.78 to 3.85 us). Not done: releases target the baseline CPU and run time dispatch needs `unsafe`.

### Implications

- Do not flip the default on this evidence.
- A larger gain needs a change of the generator (resolve constant addresses at generation time) or hand written equations (bean `ns4-swb2`). Neither was built or measured here.

### Follow-ups

- Measure `organ-leslie` on the owner's machine with a release build.

## The cabinet routine as hand written equations (2026-12-26)

- **Checked:** 2026-12-26.
- **Sources (local):** `crates/nord-core/src/fx/fw_leslie_eq_cabinet.rs`, `fw_leslie_eq_cascade.rs`, `tests_fw_leslie_eq.rs`; `ns4 bench`; `valgrind --tool=callgrind`; scratch timers, not committed. Numbers only. Measured on `main` at `9c81d5ae`; rebased afterwards without a new measurement.
- **Question:** do hand written equations (bean `ns4-swb2`) bring the firmware Leslie within the block budget?

### What was done

The cabinet routine `0x1237F8` (111 static steps, run twice per call, with its loops) is written as four stages: input to the history ring, FIR, second ring, section cascade with output gain. `Core::cabinet` runs them for the firmware's shape (one block, linear `I0`, `I1`, `I2`, `I8`, `I9`), and the typed steps otherwise. The main body (1,440 steps) is still generated, so no generated file was removed.

Registers with their tags, pointers, flags and every memory word equal the typed steps, single precision and 40 bit, for both boot contexts and four other tap and section counts. The goldens and the typed-against-tagged tests pass. The step count test now runs the tagged port, since the equations log no steps.

### Results

| Measure | Before | After | Status |
|---|---|---|---|
| Cabinet routine alone, one run, release | 791 ns | 327 ns (2.4x) | EMPIRICAL (best of 50) |
| `FwLeslie::process_block`, one call, release | 3.52, 3.61, 3.61 us | 3.43, 2.86, 2.86 us | EMPIRICAL (best of 60, three interleaved runs) |
| Instructions in `Core<f32>`, release, 120 blocks | 358 M | 344 M (-4 %) | callgrind |
| Instructions in `Core<f32>`, PGO, 120 blocks | 368 M | 344 M (-7 %) | callgrind |

Engine, mean ms per block, 4 vCPU cloud VM, median of 7 interleaved runs, EMPIRICAL:

| Scenario | release before / after | PGO before / after |
|---|---|---|
| `--gui --layers 3 --paced`, Leslie on | 0.783 / 0.838 | 0.804 / 0.756 |
| `--gui --layers 3 --paced`, Leslie off (code not touched) | 0.657 / 0.778 | 0.618 / 0.629 |
| `organ-leslie`, workers auto, unpaced | 0.616 / 0.606 | 0.616 / 0.586 |
| `organ-leslie`, workers auto, paced | 0.776 / 0.772 | 0.765 / 0.745 |
| `organ-leslie`, no workers, unpaced | 1.042 / 1.028 | 1.027 / 0.978 |

Output hashes are equal before and after in every run (release and PGO).

The "Leslie off" row moves by 0.12 ms with no code change on that path: the engine numbers cannot resolve a gain of this size on this VM. The call timer can: about 0.6 to 0.75 us per call, i.e. 0.04 to 0.05 ms per 128 frame block (derived).

### What did not help

Switching the denormal flush off, or the direct table check of the pair accesses, did not change a call of the typed port (scratch ablations, wrong output, timing only). The D300 estimate of 3 to 5x was made against the tagged port and does not hold against the typed port for the whole call.

### Budget

**Not met.** On the owner's PC the last report was 1.299 ms with the Leslie and 0.771 ms without (`main` at `d89ca1f5`, before this and #1561, relayed by the coordinating session): 0.50 ms over, and only 0.03 ms of headroom for the Leslie even before it is added. No speed up of the Leslie alone closes that unless it becomes almost free.

### Follow-ups

- The main body (1,440 steps) as equations, then delete the generated files (`ns4-swb2`). Gain not measured.
- Measure `bench --gui --layers 3 --paced --leslie firmware` on the owner's machine.
