# Serving the sound library to the Rust ARM: the piano sound binds, the render is still silent

- **Checked:** 2026-11-29 (branch on top of PR #742, OS v1.66)
- **Sources (local, never committed):** the inputs of [a52-end-to-end](a52-end-to-end.md) plus `Piano/Clavinet/Clavinet D6  6.1.npno` from the factory backup. Code: `nord-arm` `machine/library.rs`, `Hook::LibraryRead/LibraryLookup/GpioReady/StatusReady`, `nord_lle::sound_bind`, `arm_sound_probe --npno`, `lle_engine_run --library`. Background: [piano-sound-load](piano-sound-load.md), [a52-end-to-end](a52-end-to-end.md).
- **Question:** If the ARM is given the library file the way the Python harness gives it, does the piano sound bind, does a note reach the voice, and does A:52 become audible in the exact LLE?

## 1. Answer

| Step | Result | Tag |
|---|---|---|
| Serve the file (native `LibraryStub`), load op 1 for entry 1 | status 0; pool: 1 loaded (id 1), 119 unloaded | EMPIRICAL (`arm_sound_probe`) |
| `select(core, 1, 0)` `0xC00AAA58` | returns 0; binder `0xC00A3988` called once; `[core+4]` = `0x9090FB10` (**bound**) | EMPIRICAL |
| Note 60 at tick 1000, DSP serial link modelled ready | key path DSP post `0xC00B6948` 2 calls (0 without the note), voice allocation `0xC00B64D8` 1, piano voice start `0xC00A9274` 1; comm 4 (SMP) messages 1,524 to 1,589 in 4,000 ticks | EMPIRICAL |
| Same without the two "ready" models | the ARM sits in the DSP serial-send GPIO poll `0xC006CD60` (19 sends, each waits for its 4,800-count timeout): voice start never runs in 12,000 ticks | EMPIRICAL |
| A:52 in the exact LLE (`--boot-log --volume --library --npno`), 108,000 ticks, 567.7 s wall | host 0 of 195,312 frames non-zero; pno1 in and out 0.0; SMP got a descriptor (`descriptors 1, placed 1, rec11 Some(28271)`) and 87 more messages (1,635 against 1,548), its output first differs from 0 at tick 4,345 (before the first note at 4,800, peak prints 0.000000, so not the note); FX1 in the same | EMPIRICAL |

So **serving the library alone is not enough, but it is the right first step**: it binds the sound (what #738 and #736 saw as `[core+4]==0`) and makes the note reach voice start. The render stays silent, and the next break is behind the bind.

## 2. What was added

- `machine/library.rs`: `Library` (files by entry, kind word), `device_image`, the two hooks and a call log with return values. Serving the library globally during the boot did not bind (the pool stayed empty): the boot's lookups arrive with storage `0x901CD960` and entry 1 (`arm_sound_probe` prints the last arguments of both functions: `[901cd960, 1, ..]`), and what that storage is was not decoded. ASSUMED: it is another consumer, not the sound volume; what would confirm it is the storage object's volume field or the caller of those lookups. So the library is installed after the boot and the load op is called on a manager (what the Python flow does).
- `nord_lle::sound_bind::bind_library(machine, npno, entry, kind)`: installs the library, the two "ready" models, calls `0xC00C0444(manager, 1, entry)` and `0xC00AAA58(core, entry, 0)`. The **caller** triggers load and select; this is not what the firmware does on its own.
- `lle_engine_run --library FILE [--library-entry N]`, `arm_sound_probe --npno FILE` (renamed from `a52_chain`: it is program independent).
- The DSP-ready models (`GpioReady` replaces the polled bit by the expected level, `StatusReady` sets the voice-allocation status word) are ASSUMED: the real DSP answers at once. They are the Python `install_dsp_ready`, as hooks.

## 3. What triggers select on a recall (OQ49)

The select is not triggered in the current boot path. Static ARM cross-reference finds three direct callers of `0xC00AAA58`:

| Call site | Static role | Boot count |
|---|---|---:|
| `0xC00BB4D4` | Object-update callback traversal; selects after matching a callback object's id/state | 0 |
| `0xC00BB610` | Second object-update callback traversal with a related matching check | 0 |
| `0xC011FDF8` | Per-layer program application loop; passes the layer selection arguments and consumes select's return in `r7` | 0 |

The disassembly exposes a program-layer path to select, but the boot does not execute it. The two callback paths are also not entered. `arm_sound_probe` installed `Hook::Count` at all three call sites and at the select entry before boot; on the A:52 EEPROM run all four counts were zero. Thus the EEPROM program bytes alone do not supply the event/state that reaches those callers in this harness. The precise missing harness input is a firmware-readable image of the instrument's mainboard Flash sound-library filesystem, including its directory/index data and `.npno` entries. The local factory `.ns4b` is a backup container, not a raw image of Flash or the runtime storage structures. Boot-time storage at `0x901CD960` therefore scans no usable sound entries, leaving all 120 pool ids at the unloaded sentinel and nothing for select to bind. The Nord Stage service manual v1.1 identifies the physical medium as mainboard Flash circuits U27-U34; it says OS and piano samples are stored there and uploaded via USB (printed pp. 7, 16; local-only source `.reference/785351857-Nord-Stage-Service-Manual-v1-1.pdf`). Firmware disassembly shows a FAT-like cluster-chain reader, but the Flash image and exact on-disk directory/filesystem layout are not available in this workspace.

The firmware's own lookup/read return registers are now captured at the real epilogues, without replacing either function. The run is against the boot's empty runtime storage, not an installed factory Flash image. Reproduction: `arm_sound_probe --dir target/a52/run-img --ticks 6000 --note-on 4800:60:100` (A:52 EEPROM, no served library). The two volume scans make 16 calls to `0xC0096264` and 18 calls to `0xC0094EA0`; the observed `r0` set is `{0}` across all 16 lookup returns and all 18 read returns. Entry arguments show storage `0x901CD960`, entry 1 for the final calls. These are the firmware functions' actual return-register values; the capture does not assign success/failure semantics to zero. The loader dispatch `0xC00C0444`, select and binder remain at zero calls, `[core+4]` and `[core+8]` remain zero, and the pool has 120 unloaded ids. This replaces the earlier assumption that own storage merely "returns nothing"; it shows the exact `r0` values while leaving the internal Flash filesystem layout open.

## 4. The next break (OQ50): the note-on path against the Python flow

Measured with `arm_sound_probe --dir IMG --ticks 4000 --note-on 1500:60:100 --npno clavinet_d6.npno --msgs-after-note 90` (logs `target/a52/probe_note_a.log` for the A:52 EEPROM and `probe_note_fac.log` for the factory EEPROM; local only). Counters and messages, EMPIRICAL:

| Item | Rust boot, library bound by `bind_library` | Python flow (`piano-sound-load.md` s3/s4, 40 ticks, kind 4) |
|---|---|---|
| Bound object `[P+0x6424]` / byte `[P+0x5EA2]` / info flag `[P+0x5F0E]` | 4 / 4 / 0 (kind branch `0xC00BCB14` reached once) | kind 4 / flag 0, same branch |
| Level method `0xC00A1EB4` (class row `0xC02A1D20`), other class `0xC00A1D5C` | 1, 0 | 2 (`x 2` for kinds 4, 7, 0xF, 0x10), never |
| Key path: slot 3 `0xC00BC7AC`, key event `0xC00BC8AC`, voice frame `0xC00AD5CC`, voice start `0xC00A9274` | 1, 1, 1, 1 | 1, 2, 2, 2 |
| Key path DSP post `0xC00B6948` (last args) | 2 calls, `[0,0,0,0]` | not listed |
| Messages caused by the note | 67 within 4 ticks (all on tick +1), **all comm 4 (SMP) path 1**; none to a PNO, ORG or SY chip | 58, SMP path 1 |
| First words | `0x90000000/0x03992772`, `0xA0000000/0`, groups of four at `0x92856`, `0x9288C`, `0x928C2`, `0x928F8` (stride `0x36`) with floats 1.0, 0, 0, 0.9793; then `0x925A6`, `0x92617`, `0x9252E..0x92530`, `0x92526` | same shapes; groups at `0x93936...` |
| Same with the factory EEPROM (no program) | same counts; 64 of the 67 messages identical, the other 3 differ in a float word (`0x3E93088C` against `0x3E800000` at `0x9252A`, `0x3E6411F0` against `0x3E800000` at `0x9252D` and `0x9284B`: program dependent) | |

Findings:

1. **There is no PNO key word to find on this path.** The piano note in both flows is sent to the SMP chip only. The "key-flag and weight words of PNO core 1" of [pno-full-pass](pno-full-pass.md) are the organ voice engine's weight sender `0xC0224468`; it is not part of the sample piano path. My earlier expectation (PNO core 1 must receive key words) was wrong for a Clavinet program, and the PNO chips staying at exactly 0.0 is expected here. Whether `White Grand XL` (piano B, not bound here) uses PNO is open.
2. **The note-on path matches the Python flow in kind and branch** (same kind test, same flag, same message shapes). It differs in three measured ways: the key event, voice frame, voice start and level method run once instead of twice; the voice records sit at `0x92856` instead of `0x93936` (`0x10E0` lower); 67 instead of 58 messages (the Python table is from a differently settled state and the default program). Neither the counts nor the address depend on the EEPROM program (factory and A:52 give the same). Not decided: whether the second run in Python is the second layer (`[core+8]` is 0 here, only layer 0 is bound), or a second note event of the harness.
3. **The silence is therefore further down: the SMP chip.** It gets the voice descriptor and messages, but its output first differs from 0 at tick 4,345, before the first note (section 1). A follow-up trace is recorded below.

## 5. OQ50 follow-up: SMP voice record, second select, timing and ready hooks

Exact A:52/Clavinet D6 run, one note at tick 4,800, with `lle_engine_run --trace-smp-voice` (trace capped at 4,096 accesses), EMPIRICAL:

- SMP reads DM `0x92856` 27 times at PC `0x1c06b6`, then walks descriptor records at stride `0x36` (`0x9288c`, `0x928c2`, `0x928f8`, ...). The first descriptor words are `3f800000 3e93088c 3f800000 3f800000 3f800000 70000000 70000000 00000000`; subsequent records include `0ccccccc 73333333`. The same run reads 14 words from flash bank 1 and 14,592 from bank 3, with 14,592 sample words in and 1,009 out through the EP chain. The chip consumes descriptors and sample data, but stream processing still produces silence at host output.
- A second `select(core,id,1)` is the method's third argument, not a layer number. Selecting entry 2 replaces `[core+4]` with `0x90915fe0`; `[core+8]` remains zero. Key event, voice frame, voice start, and allocation counters remain 1 each; no second layer voice appears. The argument's actual layer semantics remain unresolved.
- Replacing timer constants with PR #752 values (START 1, STOP 2) leaves the node digest, SMP digest, and first output difference at tick 4,345 unchanged.
- Omitting assumed `GpioReady` and `StatusReady` hooks prevents descriptor refill (zero descriptors placed) and leaves SMP output zero. With hooks, voice start and sample reads occur, but output remains silent. The hooks enable the path; they do not explain the missing note.

The OQ50 cause remains open: the chip reads descriptors and sample data but does not yield the note in host output. Next investigate the SMP stream decoding/output path and determine the firmware-valid way to populate a second layer.

## 6. Controlled late-open of the SMP output gates

The interrupt-driven SMP path is present, and a synthetic voice is audible when its post-stage controls are initialized (`crates/nord-lle/tests/isr_chips.rs::smp_plays_a_synthetic_piano_page_through_the_post_stage`). A new A:52 run tested the post-stage gates against that control; a later exact-engine recheck found that its MIDI note did not create a piano voice.

Without intervention, the ARM writes zero to the three post-stage gate words: `0x9403E` at +417 ticks, `0x94042` at +425, and `0x94046` at +433 after an early note-on. `0x9404A` is also zeroed at +441. All four writes are emitted through the generic DSP store instruction at PC `0xC0062E44`. The recorded boot stream initially writes `1.0` to `0x9403E`, `0x94042`, `0x94046`, and `0x9404A`; the running `Arm0` later overwrites them with zero. These timings and values are EMPIRICAL.

The generic helper's callers are now captured. The four clears come from state-dispatch sites `0xC00ABBF8` (`0x9403E`), `0xC00ABC08` (`0x94042`), `0xC00ABC18` (`0x94046`), and `0xC00ABBE8` (`0x9404A`) inside the dispatcher at `0xC00ABA1C`; that dispatcher is called from `0xC00A03F4`. The probe captured four dispatch objects in states `0x12`, `0x0F`, `0x0C`, and `0x09`. This identifies the gate clears as state-transition work, but does not show they cause the silence.

The first intervention showed nonzero frames in FX1's generic input FIFO but zero FX1 output. The listing explains that FX1 reads SMP from SPORT3B TDM blocks at `DM(0xC0234)` and `DM(0xC023E)`, not from the generic PNO 2D block at `DM(0xC01BC)` (`piano-receiver-scale.md` s1). `AudioBus` now has a distinct `NodePort` for those receive frames. Unit tests verify that auxiliary frames stay separate and that the FX node writes the documented frame layout. The frame-to-slot ordering remains ASSUMED because there is no hardware DMA capture.

A recheck with the current A:52 EEPROM, bound Clavinet, a note at tick 1,000, volume 127, and no recorded boot log remained digital silence: SMP peak 0, FX1 input/output peak 0, and 5,424 of 5,424 host frames zero. Forcing the six post-stage words `0x9403E..0x94048` to 1.0 both before the note and at tick 1,700 still left SMP and host output zero. This shows that opening those words alone is not sufficient in this reproduction.

Adding the recorded boot log changed the result, but the nonzero signal was on PNO1 before the test note (PNO1 peak 0.097543 at tick 905); FX1 received that PNO1 signal and output peak 0.014569. SMP stayed at zero. Therefore the earlier nonzero `oq50_route_fixed.wav` result cannot be attributed to the A:52 Clavinet or used to validate its SMP route. The separate run that writes synthetic frames directly into the SPORT receive cells is also not evidence of an SMP voice reaching FX1. OQ50 remains open: determine why firmware program recall does not create the expected voice in this exact-engine run, then trace a real SMP waveform into FX1.

## 7. Exact-engine note-path recheck (superseded by section 8)

Checked 2026-11-29 with the current `lle_engine_run`, A:52 image, bound Clavinet D6 library, and `--note-on 1000:60:100`. The 12,000-tick run without a boot log had zero SMP input/output and zero host samples. A 4,000-tick run with the recorded boot log had nonzero PNO1/FX1 output from tick 905, before the test note, while SMP remained zero.

The exact-engine run did not create a piano voice: the four initial records (`0x92848 + 0x36*k`) had zero step fields `-32/-31` and zero counter/phase fields; only list/ring pointers and fixed slew constants were nonzero. The captured SMP message stream contained no voice-record writes in `0x92800..0x92FFF`; its writes to the four gate words were the boot `1.0` values followed by the ARM clears at passes 377, 385, 392, and 399. The separate `arm_sound_probe` run saw the raw MIDI note handler once, but zero key-object, key-path, or voice-start calls. Therefore this run never reached the piano voice-start path. Binding the `.npno` directly is not equivalent to firmware program recall and piano-layer application.

This explains why the current exact reproduction stays silent before any SMP waveform can be tested. It does not explain the older, separately instrumented voice-start trace in section 4, and those harness results must not be conflated. The firmware-valid program-layer application remains the next dependency (OQ49); the firmware filesystem image needed to exercise it is still absent from this workspace. OQ50 remains open for an A:52 run that actually writes the voice step and sample fields, then carries SMP output to FX1.

## Implications

- The "library empty" blocker of the A:52 note is closed in the sense that matters for the exact path: a served library binds; the remaining silence is further down.
- Before any real-unit claim: the "ready" models and the caller-driven select are harness choices, not firmware behaviour.

## Follow-ups

Beans: ns4-a701 (SMP, item 1), ns4-c3lg (OQ49, item 2), ns4-z0mb (A:52 scoring, item 3), ns4-o9kr (B3 Old Forest null test).

1. Continue OQ50 by tracing why consumed descriptors/sample data do not produce host audio, and identify the firmware-valid second-layer binding path.
2. Decode the callers of `0xC00AAA58` (OQ49) so that a program recall binds without the harness.
3. Re-render A:52 once SMP carries the note, and score with `tools/wav_stats.py` and `audio_compare`.

## 8. Correct program EEPROM, delayed bind, and SMP gates (2026-11-29)

The earlier exact run used `target/a52/run-img/arm/eeprom.bin`, which did not contain the A:52 `.ns4p`. Rebuilding an EEPROM from the factory EEPROM with `arm_program_load.build_image(..., stereo_wah_clav.ns4p, "Stereo Wah Clav")`, and binding Clavinet D6 after 900 ARM ticks, creates the firmware voice descriptor. At tick 0 bind, the later note still produces no SMP output; at tick 900, the note places one sample page (`rec11=28271`).

The firmware clears the six SMP post-stage words during its startup state transitions. Reopening `0x9403E`, `0x94040`, `0x94042`, `0x94044`, `0x94046`, and `0x94048` to `1.0` at tick 4,000, before a note at tick 4,800, produces nonzero SMP and FX1 output. In a 108,000-tick run, only the first of the scheduled notes created a descriptor; later note voices and the White Grand B layer did not play. The gate reopen was diagnostic, not firmware-native. `lle_engine_run` now supports `--library-bind-after` (default 900) and `--library-layer A|B`; the layer-B core offset has a unit test.

This supersedes the no-voice conclusion in section 7. OQ50 remains open for normal firmware gate setup and subsequent voice/layer application; OQ49 remains open for the firmware select trigger. The full partial-render comparison is in [a52-end-to-end](a52-end-to-end.md) section 8.
