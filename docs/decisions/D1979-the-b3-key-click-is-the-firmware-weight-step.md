### D1979. The B3 weight step is an opt-in; the noise burst stays the default key click

- **Status:** accepted
- **Decided by:** Claude, per D22 and D2026, on the owner's request to fix pull request 1979 (2026-12-30). No default change. An earlier version flipped the default; the owner liked the step by ear (2026-12-28) before the D22 numbers below were in view, so that approval does not cover a flip.
- **Context:** The B3 weight path plays a 2.5 ms noise burst at a key event and ramps its weights over 2 ms. The firmware has no noise source: a key event is a burst of weight words ([organ-bleed-click](../research/organ-bleed-click.md) s4). D1619 found the burst 25 to 27 dB above a recording and the path without it about 25 dB too soft.
- **Decision:** `--b3-weight-step on` makes a key-down or key-up on the B3 weight path write its weights at once, all partials in the same sample, with no noise. Default off, and not part of `--firmware-all`. Drawbar, octave and law changes keep the 2 ms ramp. `--organ-key-click off` gives neither step nor burst. With the step on, Click Level High acts through the firmware weight curve, so it does nothing without the OS update file (on the burst it gives +6 dB). No level is fitted.
- **Why:** D2026 does not cover a default flip:

  | D2026 condition | Result |
  |---|---|
  | 1. `VERIFIED` | No. The ARM staggers the partials with contact delays ([organ-b3-voice-alloc](../research/organ-b3-voice-alloc.md)); this path writes them in one sample. |
  | 2. Proven on the LLE | In part. `tools/lle_b3_click.py` passes: the step is closer to the LLE than the burst in every band. It is still far from the LLE (table below). |
  | 3. Opt-out | Not needed for an opt-in. |
  | 4. `render_hash`, sweep, clips | `render_hash` unchanged. `program_sweep` on the 384 factory programs equals `main`; with the step on, 20 programs change (largest peak change -0.39, linear). The 17 clip guard was not run. |
  | 5. Nothing worse | No. `organ_b3` goes from 6.13 to 6.99 dB, and a change that makes a hardware clip worse stays opt-in. |

  Peak 5 ms level at a key event, dB under the held level of the same render, 1.5 to 3 / 3 to 6 / 6 to 12 kHz. Note 60, velocity 100, organ part with effects off, OS v1.66, factory bank RevK v1.66 (`lle_layer_solo`, `lle_layer_parity.py`, then `tools/lle_b3_click.py`), measured 2026-12-30:

  | Render | `B3 Old Forest` down | up | `B3 Jazz Split` down | up |
  |---|---|---|---|---|
  | LLE | -28.8 / -32.9 / -33.5 | -36.1 / -42.8 / -47.3 | -28.7 / -33.7 / -46.9 | -37.7 / -44.6 / -64.3 |
  | noise burst (default) | +3.6 / -3.1 / -9.8 | -11.3 / -13.7 / -18.7 | +0.9 / -4.7 / -12.4 | -14.7 / -17.3 / -23.1 |
  | weight step | -24.3 / -22.4 / -24.3 | -21.5 / -24.0 / -23.5 | -26.2 / -27.0 / -31.7 | -33.1 / -36.3 / -39.4 |
  | `--organ-key-click off` | -27.3 / -31.2 / -34.4 | -41.0 / -47.5 / -50.6 | -35.9 / -44.4 / -54.8 | -28.8 / -31.8 / -34.5 |
  | `--b3-processor on` | -30.4 / -35.5 / -36.2 | -38.0 / -56.9 / -70.1 | -33.3 / -36.2 / -37.5 | -68.3 / -75.8 / -85.3 |
  | `--b3-processor on --b3-voice-alloc on` | -32.2 / -35.2 / -34.9 | -37.0 / -47.2 / -57.2 | -35.0 / -36.8 / -36.0 | -52.6 / -53.7 / -63.6 |

  On `B3 Old Forest` a render with no click at all is closer to the LLE than the step. The step's key-up is 5 to 25 dB above the LLE.

- **The `organ_b3` hardware clip:** `tools/emu_vs_hw.py`, `B3 Chords n Solo`, merged Transkun stream, mean band gap in dB, lower is closer. Measured before the pull request was rebased; not re-run, because the clip's source video could not be fetched.

  | Render | score | 1.5 to 3 kHz | 3 to 8 kHz |
  |---|---|---|---|
  | noise burst | 6.13 | -9.1 | -5.8 |
  | weight step | 6.99 | -9.9 | -9.2 |
  | no click | 6.53 | -12.3 | -4.8 |

  Why the step scores worse is not established. The LLE table says the burst is 24 to 35 dB above the LLE at a key-down, so the burst does not win by being the firmware's click. ASSUMED: the clip, a full performance with effects and a rotary speaker, is short of energy above 1.5 kHz in every render, and the burst fills part of that gap.
- **Alternatives:** Flip the default (rejected: D2026 conditions 1 and 5). Tune the step's level to the clip or the LLE (rejected: no firmware word). Start the B3 without any click (rejected by the owner). Run the firmware processor stage by default (closer to the LLE at a key-down than the step, needs the OS update file, a separate decision).
- **Impact:** Default render unchanged: `render_hash`, the exact goldens, the plugin scene pin and the click-stress baseline equal `main`'s. The step skips the B3 tail filter, which is built into the wheel tables. A later default flip needs the contact delays on this path or the processor stage, and the `organ_b3` score.
