# Output safety limiter

Status: v1.0

A deliberate deviation from the hardware, asked for by the owner: the firmware hard clips at the master stage ([master-stage-clamp](../research/master-stage-clamp.md)), the engine limits instead. On by default.

## What the user needs to know

| Topic | Behaviour |
|---|---|
| Below full scale | Output is bit for bit the same as with the limiter off |
| Over full scale | The level is pulled down instead of the wave being cut; the output never passes plus or minus 1.0 |
| After an over | The level comes back in about 0.6 s and is then exact again |
| Latency | None (no lookahead), so the plugin reports none |
| Onset of an over | For about a millisecond the loud channel is held flat at full scale, like a very short clip, while the gain comes down |
| Loudness | A hot program is quieter than on the hardware while the limiter acts |
| Turn it off | `--legacy-output-limiter` or `--legacy-all` (CLI and standalone app); plugin parameter `Output Limiter` (saved with the DAW project) |
| Hardware behaviour | `--firmware-master-stage` hard clips like the firmware; the limiter does not run there |

## Signal flow

```
bus sum -> master compressor -> [limiter] -> hard clamp 1.0 -> DAC one-pole -> (mono) -> output trim      Main 1-2
bus sum -----------------------> [limiter] -> hard clamp 1.0 -> output trim                                Sub 3-4
```

Each pair has its own limiter, linked between its two channels (the stereo image does not move). With outputs 3 and 4 used as two mono sends, an over on one also lowers the other.

## Equations

Per frame and channel `i`, with `T_i = max(1, trim_i)` (a trim boost after the stage; under Mono Output both take the larger), `need_i = 1 / (|x_i| T_i)` if `|x_i| T_i > 1`, else 1, and `need = min(need_l, need_r)`: the gain is shared, the ceiling is per channel. The envelope target `t`:

| Case | Target `t` | Hold |
|---|---|---|
| `need < 1` and `need <= t` | `need` | reload 20 ms |
| else, `t < 1`, hold running | `min(t, need)` | count down |
| else, `t < 1` | `min(t + (1 - t) k, need)`, `k = 1 - exp(-1 / (0.1 fs))`; `t = 1` once `1 - t < 0.001` | 0 |

The applied gain `g` follows `t`: `g += (t - g) a` while `t < g`, with `a = 1 - exp(-1 / (0.0005 fs))`, else `g = t`. With `g = 1` the frame is untouched. `out_i = clamp(g x_i, -1/T_i, 1/T_i)`; the clamp holds the ceiling while `g` is falling. The Main output is clamped to `1/T_i` again after the DAC one-pole, which still carries samples from before a trim was raised. A bypassed limiter is reset (`g = 1`).

| Constant | Value | Status |
|---|---|---|
| Ceiling | 1.0 | ASSUMED (the level of the clamp it protects, D338) |
| Attack time constant | 0.5 ms | EMPIRICAL: an instant attack clicked in the other channel (`click_sweep`) |
| Hold | 20 ms | ASSUMED, confirm by ear |
| Release time constant | 100 ms | ASSUMED, confirm by ear |
| Snap to unity | 0.001 (0.009 dB) | ASSUMED |

## Limits

- Zero latency means the first millisecond over full scale is clamped before the gain has settled. A lookahead would avoid it at the price of latency.
- The standalone app's 0.85 output volume and a host's gain come after the engine.

## Causes stay visible

`MasterBus::clamped_frames` counts the frames that would clip without the limiter, on or off: Main, Sub and trim boosts. It feeds the GUI meter (`clamped N`), `ns4 bench --gui` (`master clamp hit`) and `program_sweep` (`clamped_frames`). Programs on which the limiter acts: [output-limiter-programs](../research/output-limiter-programs.md).

## Real time

No allocation, lock or I/O; two small `Copy` states in `MasterBus`.

## Code and tests

| Item | Where |
|---|---|
| Limiter | `crates/nord-core/src/fx/output_limiter.rs` |
| Wiring, counter | `crates/nord-core/src/fx/master.rs` (`process_frame_trimmed`, `sub_frame`) |
| Option | `FirmwareOptions::output_limiter` |
| Plugin parameter | `fwx_output_limiter` |
