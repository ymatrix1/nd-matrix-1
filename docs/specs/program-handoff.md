# Program Edit Hand-off (TD-12)

Status: v1.0. Implementation: `crates/nord-core/src/engine/handoff.rs`, `crates/nord-gui/src/audio/control/`.

Rule ([dsp-and-realtime](../../.agents/rules/dsp-and-realtime.md)): the audio callback never allocates, frees, locks or does I/O. Layer init, copy / paste / swap, Undo / Redo snapshots, STORE and recall build or drop whole layers, so they run on a control thread.

## Flow

```
UI / MIDI thread                                   audio callback
AudioHandle::send_command(cmd)
  ControlLink (Mutex, control threads only)
    plain command  -> replay on shadow, forward ------------------> apply_audio_command
    control op     -> shadow edit + capture
                      SwapState{Box<ProgramState>, mask} -------->  Stage4Engine::swap_state (mem::swap)
    Undo / Redo slots <---- Retired{old Box, ticket} (bounded) ----  try_send
```

| Item | Rule |
|---|---|
| Control ops (`ProgramEdit::is_control_op`) | `LayerInit`, `Undo`, `Redo`, `Copy`, `Paste`, `Swap`, `ClearMorph`, `Snapshot`, `Recall`, `LoadPreset` |
| Shadow engine | `standalone_engine(sample_rate)` replays every command and every non-note MIDI event. Created when the audio thread knows the sample rate (`ControlLink::attach`); earlier commands are recorded (cap 8192) and replayed in order |
| `StateMask` | which parts a swap exchanges: per layer panel / fx / level (+ Synth cutoff), `MORPH` (all depths), `SCENE` (scene masks, split router, keyboard zones and active split points), `PROGRAM` (transpose, level, tempo, compressor, FX sharing). A LAYER INIT of Piano B swaps only Piano B, so other layers keep sounding |
| Undo / Redo | single level as before. The box the audio thread returns holds the replaced parts (the exact truth, not the shadow's copy); the control thread releases its voices (`ProgramState::release_voices`) and stores it with its mask. Undo sends it back and receives the post-edit parts as the Redo snapshot. Tickets drop stale answers |
| Audio side | `SwapState::apply`: `swap_state`, `set_undo_hint`, `try_send` of the old box. If the bounded return channel is full the box is leaked (never freed on the audio thread) and `Stage4Engine::retire_overflow` counts it; a control op that reaches the callback anyway is dropped the same way |
| Undo availability | the engine's `undo_available` / `redo_available` report the control thread's `UndoHint` when its own slots are empty |
| Snapshot (STORE, Live auto-store) | answered immediately from the shadow; no audio round trip |
| Headless handles | `AudioHandle::new()` has no control link and forwards everything unchanged (tests); `AudioHandle::standalone()` is what `start_audio_and_midi` uses |

## Firmware options on the audio thread (D1200)

`FirmwareOptions::apply_exact` runs in the callback (`SetFirmwareOptions`, the plugin's `LoadJob::Firmware`, the restore on `reset()`). On a reserved engine (`Stage4Engine::reserve_audio_stages`) a switch moves prebuilt parts; it does not read the OS update file, the environment or the image cache.

| Item | Rule |
|---|---|
| Built at reservation, when an OS update file is named | per organ layer: B3 wheel law, key taper and percussion weight tables; Farfisa, B3 Bass and B3 processor stages (`organ/firmware_parts.rs`) |
| No file named | nothing is built; the switch records the option and the layer plays the non-firmware model (D22) |
| Layer replaced (Layer Init, paste, swap, undo, `apply_state`) | the parts stay with the engine (`swap_engine_owned`); an installed stage moves to the new layer's parts with its keys released, and is installed at once if the new layer has the option on (an unreserved layer moves the stage only then). Snapshots and clipboards copy no parts |
| Run options and Global values on Layer Init | each fresh organ, piano and synth layer takes the run options from the old one (`keep_run_switches`; organ before the parts are handed over, so the stages stay on) and `layer_init` applies the Global settings again. The standalone sends `SetFirmwareOptions` only at start-up and on a new audio stream, so nothing else would restore them |
| Run options and Global values on restore (Undo, Redo, recall, program paste, layer paste and swap) | a stored layer is a clone with the options of the moment it was stored, so the layer put back takes the options the engine has now (`swap_state`, `apply_state`, `write_layer`; organ `exchange_run_switches`: swaps only, no allocation or free in the callback) and the Global values are applied again. VERIFIED: `engine/tests_run_switches_survive.rs`, `crates/nord-gui/tests/no_alloc_program_ops.rs`. Panel and plugin sound edits (Rotary Close mic, mic angle, stop angle and stop mode, detuned copies, crosstalk) are not run options: they travel with the stored layer and Layer Init resets them |
| Reused stage | keeps the machine's filter memory, as switching the option off and on does (ASSUMED inaudible after a key release; not measured) |
| Unreserved engine (offline tools, tests) | loads at the switch, as before |

VERIFIED: 0 allocator calls per switch, `crates/nord-core/tests/no_alloc_organ_parts.rs` with the v1.66 update file (84,448 on the first switch without the reservation). Cost of the reservation with the v1.66 file, measured once on a Linux cloud host, release build: about 1.1 s for the first engine of a process (the file is read once per table kind), a few ms and about 5 MB for each engine.

Start-up cost of the reservation (release, v1.66 file, one host): 1.07 s before, 57 ms now. The loaders unpack the update file once (`dsp_image::share_reads`, the bytes are dropped at the end, D22), the firmware container's tag scan is one pass, and a delta `A` line is first checked at its written offset (or a known v1.68 shift) before `bank0_CODE` is searched. VERIFIED: the Bass image fingerprint guard accepts v1.66 and v1.68 (`cargo test -p nord-core` with each file).

## Provenance

| Tag | Item |
|---|---|
| ASSUMED | `SETTLE_TIMEOUT` 250 ms (Undo waits for the returned snapshot), `SEND_TIMEOUT` 50 ms, return capacity 16, backlog cap 8192: sizes chosen for button-press rates, no measurement |
| VERIFIED | audio-side allocation freedom: `crates/nord-gui/tests/no_alloc_program_ops.rs` (79 allocator calls for the old path, 0 for every control op) |

## Limits

- The shadow only knows what commands and non-note MIDI tell it. A change made solely by the audio thread without a command is not in a STORE snapshot.
- `LoadProgram`, sound swaps and the critical-MIDI retry in `send_midi` are outside this spec (see TD-12 "Remaining").
