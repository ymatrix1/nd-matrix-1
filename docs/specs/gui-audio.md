# GUI audio callback and underrun meter

Checked: 2026-12-23. Code: `crates/nord-gui/src/audio/{callback,meter,meter_ui,io,output,handoff,buffer,buffer_ui,priority,garbage,probe}.rs`, bench `crates/nord-core/src/bench_gui*.rs`.

## Callback

`output.rs` opens the chosen CPAL output with the driver's default buffer unless a size was picked in Settings or given as `--audio-buffer <frames>` ([Buffer size](#buffer-size)). `AudioCallback::run` (`callback.rs`) does, per device buffer:

| Step | Work |
|---|---|
| drain | `rx.try_recv()` loop, `apply_realtime` (control ops that would allocate are dropped and counted) |
| render | `apply_fx_sharing()`, then `Stage4Engine::render_frames` for the whole buffer, x master volume 0.85, written as F32 or I16 |
| publish | `publish_telemetry()` (seqlock write) |
| record | `AudioMeter::record` |

The GUI path applies FX sharing but does not call the rest of `begin_block` (extern volume sync, organ sharing), which `process_block` and `process_block_multi` run once per block. Known difference, not changed here (it would change the sound).

The callback renders through `Stage4Engine::render_frames`, the same bits as frame by frame. The FX racks run on worker threads (`NS4_FX_WORKERS`; on by default on Windows and Linux) ([fx-worker-pool](fx-worker-pool.md)).

## No output stream

When the audio thread has reported an error and no stream is open, the standalone shows a strip above the UI, "No audio output. <error>", with a button that opens Settings > Audio (`audio_devices::show_no_output_notice`). It goes when a stream opens. Not in screenshot runs, and not in the plugin.

## Buffer size

Standalone only: the plugin's buffer is the DAW's. Decision: [D1351](../decisions/D1351-keep-the-engine-across-an-audio-stream-rebuild.md).

| Item | Behaviour |
|---|---|
| Control | Settings & Diagnostics > Audio, card "Audio buffer size": driver default plus 64, 128, 256, 512, 1024, 2048 inside the range the device reports, plus any other size in use (`--audio-buffer`) |
| Start-up choice, first match wins | `--audio-buffer <frames>`, `audio_buffer_frames` in `modern_ui.json`, driver default |
| Saved | Only a size picked in the control (written on exit, like the output device). The flag is never written back |
| Live change | The stream is closed and opened again with the new size. The `AudioCallback` (engine, loaded program, edits, command queue) moves to the new stream (`handoff.rs`); audio is silent in between |
| Not live | When the device's default sample rate differs from the engine's, or its configuration cannot be read, the running stream is kept and the card says the size applies at the next start |
| Rejected size | The driver default is used (`with_buffer_fallback`) and the card says so |
| Shown | The size the open stream accepted, and the frame count of the last callback. They can differ (ALSA calls back in periods of the buffer; WASAPI shared mode treats the size as a request) |

Hand-back: the control thread raises an atomic flag, the next callback moves its boxed state into a preallocated one-slot channel and writes silence; a stream that no longer calls back hands it over when its closure is dropped. The audio thread does one atomic load per block and one pointer move per rebuild: no allocation, lock or I/O. The flag is needed because cpal 0.15.3 on CoreAudio never drops the closure of a non-default device (the disconnect listener holds the stream).

The same path serves an output device change at an unchanged sample rate, so the engine is now kept there too. A device with another rate still gets a new engine (only the firmware switches are replayed).

## Repaint

The standalone app draws a frame only when something can have changed (D462, `idle_repaint.rs`). The plugin editor has its own host-driven frame loop.

| Trigger | Frame |
|---|---|
| pointer, key, window events | egui's own |
| MIDI-held keys, level meter crossing 0.002, engine MIDI input count (program change, pedal step) | watcher thread, sampled every 16 ms |
| level meter moving | at most 60 Hz (`modern_ui/meter.rs`) |
| toast expiry, parameter hint expiry | scheduled for that moment |
| file dialog open | 100 ms |
| background decode | 50 ms |
| settings drawer open (audio counters) | 200 ms |
| `--screenshot`, `--program` load | 16 ms |
| nothing | 1 s heartbeat |

## Meter

`AudioMeter` is atomics only (no allocation, lock or I/O); the callback is the single writer. The header level meter reads `live_peak()`, the peak of the last block. The standalone callback writes it through `record`; the plugin writes it from `process()` through `record_peak` (peak of the main outputs, issue #968), and the meter shows 0 when the peak is below 0.002 (no stand-in level while keys are held). Checked: `record_peak_follows_the_last_block_and_keeps_the_session_maximum`, plugin test `test_editor_keybed_note_reaches_process_output` assertion on `meter.live_peak()`. Not checked: the drawn meter in a DAW.

| Field | Meaning |
|---|---|
| late blocks | callback time (drain + render + publish) greater than `frames / sample_rate` |
| mean / worst ms | callback time; worst drain and worst publish are kept separately |
| load | total callback time over total audio time (sum of `frames / sample_rate`) since reset, so it stays right if the device changes the buffer size |
| peak, over 0 dBFS | post master-volume sample magnitude; count of samples with abs > 1 or NaN |

The GUI shows it in the bottom bar (`late n/blocks  worst x/deadline ms  load  peak`), amber above 70 % load or over 0 dBFS, red after a late block; Reset asks the audio thread to zero the counters at its next block. The summary line is also printed to stderr on exit. A late block is a lower bound on a dropout: the driver may hold more than one buffer.

## Findings (bench `ns4 bench --gui`, GUI default options, 128 frames, 48 kHz, one noisy Windows host)

The figures in this section are from the earlier frame by frame path on one core; `--gui` now renders in blocks with the app's workers (see Callback path bench below), so they do not compare with new runs.

| Workload | mean | p99 | max | late of 4000 |
|---|---|---|---|---|
| 7 layers, 88 keys | 1.2 to 1.4 ms | 2.0 to 2.5 | 3 to 5 | 7 to 21 |
| 3 layers, 20 keys | 0.5 to 0.65 ms | 0.9 to 1.0 | 1.4 to 2.1 | 0 |

- Flush-to-zero: held chords and key churn show no timing difference, but the release tail costs 16 to 18 ms per 128-frame block without it and under 1 ms with it. The callback holds `FlushDenormals` (D441, [release-tail-denormals](../research/release-tail-denormals.md)); `ns4 bench --scenario release` times that case.
- Voice start: `--churn 8` (release the oldest held key, press a free one, every 8th block; 7 layers, 88 keys, 200 warm-up blocks, 3000 blocks, same noisy host, three runs) gave press blocks mean 1.80 / 1.81 / 2.05 ms against 1.80 / 1.76 / 2.06 ms for the others, so a voice start adds no visible mean cost. Worst press block was 3.4 to 8.2 ms, in the range of the worst block of runs without churn (6 to 34 ms on this host), so one voice start is not isolated as a spike source either; the sample is small and the host was loaded. An earlier version of the bench pressed keys that were already held (fixed: the chord is tracked and keys stay inside the 21..=108 keybed).
- Worst block index changes from run to run, also with no key held or one layer, so tail spikes are host scheduling, not a render stage. Remaining lever: device buffer size (`--audio-buffer`; a size the device rejects is reported and the default buffer is used instead, a size outside the supported range is clamped).
- **Firmware FX load (2026-11-17, D161):** the tail of the status bar is not a render stage, but the render itself can exceed the buffer: with `--firmware-fx` a program whose seven racks run a firmware reverb (A:16 Horizon Whl) costs 12 to 15 ms per 480 frame block, against 10 ms of audio. `ns4 bench --gui --backup <.ns4b> --program <entry> --arp up --repeat 3` reproduces it (`--repeat` keeps each block's fastest time to remove host noise); `--fx-idle-skip` stops the racks of silent layers (opt-in), see [gui-audio-glitches](../research/gui-audio-glitches.md). The master bus clamps hard at 1.0 before the meter, so the meter's over-0-dB count cannot see a clipped chord.
- Device seen: 44.1 kHz stereo F32, driver default buffer (size not reported by CPAL; the meter shows the real callback size).

## Thread class, gap meter, clamp counter, garbage queue (D167, 2026-11-19)

Code: `audio/{priority,garbage,probe}.rs`, `audio/callback.rs`, `fx/master.rs`, `fx/modulation.rs` (`reserve_firmware_stages`), bench `bench_gui_reload.rs`.

| Piece | Behaviour |
|---|---|
| Thread priority | The first callback calls `priority::boost_current_thread`: `SetThreadPriority(GetCurrentThread(), TIME_CRITICAL)` and the MMCSS task `Pro Audio`. cpal 0.15.3 (`host/wasapi/stream.rs`, `boost_current_thread_priority`) passes the thread id as the `HANDLE`, so its own boost fails silently; a probe on this host read priority 0 and no MMCSS before the call. The boost is one system call outside the first block's timing. `--no-thread-boost` skips it (comparison runs). Other hosts: no-op |
| Meter: gap | `BlockSample::gap_ns` is the start-to-start time of two callbacks. The device paces them, so a gap over 1.5 periods (`slow_gaps`) means the thread was not scheduled in time, whatever the render cost. `worst_gap_ms` is the longest |
| Meter: clamp | `MasterBus::clamped_frames` counts frames whose summed bus exceeded plus or minus 1.0 before the hard clamp (the output is unchanged). `BlockSample::clamped` is the per-block delta; the summary prints `clamped N`. The over-0-dBFS count cannot see the clamp because it sits after it |
| Meter: thread | `ThreadBoost` (priority before and after, MMCSS) is packed into one atomic and printed in the summary |
| Garbage queue | `LoadProgram` (`Box<ProgramDecoded>`), `LoadPianoSound` and `LoadSynthSample` (the replaced `Arc`) no longer free on the callback: `apply_realtime` puts them into a bounded queue (`try_send`, no allocation, never blocks, a full queue leaks) and the `ns4-reaper` thread drops them |
| Stage boxes | `standalone_engine` calls `Stage4Engine::reserve_audio_stages`: every firmware Mod 1 / Mod 2 stage box exists from the start and a type change re-initialises a box in place (the constructors build on the stack). Output is bit-identical (`fx::tests_reserve_stages`); `tests/no_alloc_fx_stages.rs` counts 0 allocator calls for ten program loads with different Mod 1 / Mod 2 types, against more than 20 on an engine that does not reserve |

### Real callback probe

`nd-matrix-1 --audio-probe <secs> [--backup <.ns4b> --program "Program/Bank A/Horizon Whl.ns4p"] [--arp up] [--keys 6] [--layers 3|7] [--audio-buffer N] [--no-thread-boost] [firmware flags]` opens the default output device like the GUI (same `AudioCallback`, buffer and boost flags), plays the bench engine for `<secs>` after 2 s of warm-up and prints the meter. It makes sound and needs a device. `ns4 bench --gui` times the render alone; the probe adds the driver, the thread class and the scheduler.

### Callback path bench

`ns4 bench --gui [--layers 3|7] [--keys N] [--frames N] [--churn N] [--fx-workers N|auto] [--paced]` times one engine callback per block without a device (`bench_gui::callback_block`): `apply_fx_sharing`, `render_frames` with the standalone master volume, `publish_telemetry`, `forward_host_requests`, with flush-to-zero on.

| Item | Value |
|---|---|
| Workers | what the app starts (`NS4_FX_WORKERS`, [fx-worker-pool](fx-worker-pool.md)); `--fx-workers` overrides, `0` is one core |
| `--paced` | one block per block period, sleeping in between, so waking a parked worker is timed |
| Late blocks | block time over `frames / sample_rate`, as in the meter |
| Not covered | command drain, meter, device, thread boost of the callback and of the Windows workers (use `--audio-probe`) |

### Program reload bench

`ns4 bench --gui --backup <.ns4b> --program <entry> --reload N [--reload-pool K] [--program2 <entry>]` plays a chord, applies N programs in turn (the named ones, then K programs spread over the archive) with `apply_program` and times the call and the three blocks after it: the cost of a program change inside the callback and of the stages it builds lazily.

## Engine selection (D246, `ns4-lle7`)

HLE (this spec's engine) is the default. The opt-in low-level engine (LLE) does not exist yet; the selection seam does, so the final wiring is small.

| Item | Value |
|---|---|
| Type | `nord_core::engine_select::EngineKind { Hle, Lle }` (default `Hle`) |
| Request, first match wins | `--engine hle\|lle`, `NS4_ENGINE`, config key `engine` in `<config dir>/ns4/config.json`, `hle` |
| Probe | `LleBackend::probe()` returns `Available` or `Unavailable(reason)`; STUB, always `Unavailable` |
| Resolve | `resolve(requested, os_update, probe)`: LLE runs only with an update file set and `Available`; else HLE runs with a notice |
| Notice, no update file | names the Nord OS update file and `ns4 firmware set "<file>"` / Settings > OS & Wave Tables |
| Notice, backend missing | repeats the probe reason; never a panic, never silent |
| Surfaces | `ns4` and `nd-matrix-1` print the notice on stderr at start; the Engine radio in the OS & Wave Tables settings (standalone and plugin) shows it and saves the choice (applies at next start) |

### SHARC float precision (LLE only)

| Item | Value |
|---|---|
| Type | `nord_core::precision::PrecisionMode { Exact, Fast }` (default `Exact`) |
| `Exact` | emulated 40-bit extended-precision float, bit-exact; the oracle; default |
| `Fast` | native `f32` for real-time play; audibly equivalent within a tolerance still to be measured (`ns4-lle3`); never used for oracle comparison |
| Request, first match wins | `--precision exact\|fast`, `NS4_PRECISION`, config key `precision`, `exact` |
| Old config | a file without the `precision` key loads unchanged (serde default) |
| Bad value | `Exact` plus a notice naming the bad value and its source; never fatal |
| Backend seam | `EngineChoice::precision`, set by `precision::apply_startup`; HLE ignores it |
| Settings | Precision radio below the Engine radio; greyed with an explanation unless LLE is selected; the plugin shows it on the same page |

### Engine selector panel (D246, `ns4-lle7`)

The Engine block of Settings & Diagnostics > OS & Wave Tables (`nord-gui/src/engine_panel/`, shared with the plugin) reads its inputs through `nord_core::engine_status::status_with(args, env, saved, os_update, probe)`. Precedence is the `--engine` flag (parsed by `engine_select::from_args`), `NS4_ENGINE`, the saved `engine` key, then HLE; a missing or unknown value at any level reads as HLE and a note names the value and its source. The probe runs once per reading.

| Line | Meaning |
|---|---|
| Saved choice (radio) | Written to the `engine` key; other keys are kept |
| Running this session | Captured once when the panel is built (flag, env, saved value, start-up update file, one probe); never follows later clicks or file changes |
| After restart | The saved choice with the current update file and the same probe result |
| Override | Names `--engine` or `NS4_ENGINE` when one overrides the saved choice |
| Build / update file | Whether the LLE engine exists in this build (the probe reason when not) and whether an existing update file is set |

The panel says the built-in engine (HLE) is the default and is built to play in real time (ASSUMED), and that LLE is exact but may not run in real time on every machine (EMPIRICAL, D249). If LLE is chosen but cannot run, HLE keeps running and the notice says why; the app never switches silently. There is no hot switch (the engine is built once at start), so a change applies at the next start. `OsUpdatePanel::with_args` passes the command line (standalone only); `OsUpdatePanel::new`, used by the plugin, passes none. Checked: unit tests on Linux (precedence, bad flag values, running unchanged after a later probe, fallback reasons, config keys kept, dialog text). Not checked: visual layout on Windows and macOS.

`ns4 firmware set|clear` keeps the saved engine key. An unknown engine value is reported and HLE runs. Status: seam implemented and unit-tested; LLE itself and real-time stability in DAW hosts are not.

## Visual style

**Light or dark.** The default follows the system: dark only when it asks for dark, light when it asks for light or states nothing. Settings > System offers `System`, `Light`, `Dark`; the top bar's sun / moon button chooses the other of the two shown. A choice is the `light_mode` field of `modern_ui.json` (`true` light), shared by the app and the plugin editor. The field is absent while following the system; a file that has it (every file written by an earlier version) keeps its theme.

| Source, first that states a preference | Where |
|---|---|
| The window (`winit`) | standalone on Windows and macOS, follows changes while running |
| XDG desktop portal `org.freedesktop.appearance color-scheme` (`dbus-send`, else `gdbus`) | Linux, read at start |
| `AppsUseLightTheme` (`reg query`) | Windows, read at start |
| `AppleInterfaceStyle` (`defaults read`) | macOS, read at start |

The start-up read runs in the app and when the plugin editor is first opened, never on the audio thread; each program is stopped after 500 ms. While following the system, picking a dark style other than `current` shows it dark. Checked: unit tests of the parsing and of the rules. Not checked: a real portal, registry or macOS answer, or a DAW host. Code: `modern_ui/system_theme.rs`.

`modern_ui/theme/skin.rs` holds the design tokens of one style (palette, knob, LED and card finish, radius factor, button padding, label face). The active style is per UI thread; `current` is the default. `nd-matrix-1 --ui-style <current|graphite|aluminium|midnight|walnut>` selects one for that run and is not saved; an unknown name exits with code 2.

Settings > Appearance picks a built-in or saved style and edits one (eight colours, knob, light and panel finish, rounding, label face) with a live preview; closing Settings drops an unsaved edit. The chosen name is the `ui_style` field of `modern_ui.json`, shared by the app and the plugin editor. Saved styles are in `ui_styles.json` beside it:

| Field | Value |
|---|---|
| `version` | 1 |
| `styles[].name` | 1 to 32 characters, not a built-in name, unique |
| `styles[].base` | built-in id; unknown reads as `current` |
| `styles[].colors` | `chassis`, `surface`, `surface_2`, `text`, `organ`, `piano`, `synth`, `fx` as `#rrggbb` |
| `styles[].knob` / `led` / `card` | `arc|flat|glow|ticks`, `dot|square|jewel`, `accent-bar|hairline|shadow|bevel|double-frame` |
| `styles[].rounding` | 0 to 2.5 |
| `styles[].mono_labels` | boolean |

A wrong field falls back to the base, a wrong entry is skipped, and a missing name resolves to `current`. A file that is not a style file (or is over 256 KiB) gives no saved styles and is kept as `ui_styles.json.bad` at the next save. At most 32 styles. A plugin editor already open sees styles saved elsewhere after it is reopened. A `--screenshot` run ignores pointer events. Options: [ui-style-options](../research/ui-style-options.md). Tests: `theme/skin/tests.rs`, `every_style_keeps_the_geometry`.
