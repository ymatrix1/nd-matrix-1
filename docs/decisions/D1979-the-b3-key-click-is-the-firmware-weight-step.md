### D1979. The B3 key click is the firmware's weight step, not a noise burst

- **Status:** proposed. The owner listened to the step, the firmware stage, the noise burst and the LLE (`B3 Old Forest`, note 60, organ only, dry), found the step much closer to the LLE, a little louder, and approved the default flip before the D22 numbers below were in view. No approval given with those numbers in view is recorded.
- **Decided by:** pending the repo owner. [D1945](D1945-the-app-starts-without-the-synthetic-b3-key-click.md) asked for the firmware click in place of the burst. After listening, the owner approved the flip in a Claude Code session ("ok, we can flip it", 2026-12-28) and was told the D22 numbers afterwards (step 6.99, burst 6.13, no click 6.53). The pull request stays a draft until the owner approves or rejects with those numbers in view.
- **Context:** The B3 weight path added a 2.5 ms noise burst and ramped its weights over 2 ms. The firmware has no noise source: a key-down is a burst of weight words ([organ-bleed-click](../research/organ-bleed-click.md) s4). D1619 found the burst 25 to 27 dB above a recording and the path without it about 25 dB too soft.
- **Decision:** A key-down or key-up on the B3 weight path writes its weights at once, all partials in the same sample (the firmware also writes weight words, but the ARM staggers the partials with contact delays, which this path does not have). The noise is silent there. Drawbar, octave and law changes keep the 2 ms ramp. `--legacy-b3-key-click` (and `--legacy-all`) brings the burst and the ramp back; `--organ-key-click off` gives neither step nor burst. With the OS update file, Click Level High acts through the firmware weight curve; without it, it does nothing on this path (the burst gave +6 dB). No level is fitted to a clip.
- **Why:** The transient then comes from the same operation as the firmware's. Peak 5 ms level at a key-down, dB under the held level, 1.5 to 3 / 3 to 6 / 6 to 12 kHz, note 60, rotary, percussion and FX off (`organ_hf_probe`, OS v1.66):

  | Render | `B3 Old Forest` | `B3 Jazz Split` |
  |---|---|---|
  | before (noise burst) | +3.1 / -4.3 / -9.9 | +4.4 / -3.0 / -8.7 |
  | no click at all | -41.5 / -59.3 / -64.5 | -56.3 / -66.2 / -74.8 |
  | after (weight step) | -29.9 / -33.9 / -36.9 | -44.9 / -46.9 / -49.5 |
  | `--b3-processor on` (firmware stage) | -35.9 / -37.4 / -43.8 | -35.8 / -36.2 / -41.5 |

  The LLE reads -31.0 / -35.2 / -38.6 and a recording -28.7 / -38.5 / -56.9 on other chords ([organ-nord-organ3-clip](../research/organ-nord-organ3-clip.md) s5).
- **D22 guard: does not support the change.** `tools/emu_vs_hw.py`, clip `organ_b3` (`B3 Chords n Solo`, the merged Transkun stream), mean band gap to the hardware in dB, lower is closer:

  | Render | score | 1.5 to 3 kHz | 3 to 8 kHz |
  |---|---|---|---|
  | noise burst (before) | 6.13 | -9.1 | -5.8 |
  | weight step (after) | 6.99 | -9.9 | -9.2 |
  | no click | 6.53 | -12.3 | -4.8 |

  The clip wants more energy above 1.5 kHz than the step gives, as D345 found. It is a full performance with effects and a rotary speaker, so it does not isolate the click.
- **Alternatives:** Start the B3 without any click (about 25 dB under the LLE, rejected by the owner); run the firmware processor stage by default (needs the OS update file); add the ARM's contact delays (`--b3-voice-alloc`), not ported to this path.
- **Known limits:** the level was not tuned (the whole organ renders about 6 dB above the LLE on the held note, and about 3 dB above it at the attack after matching that; the cause is not known). The key-up is a hard step, and its size depends on the setup and on the wheel phases. Largest one sample jump at the key-up, new against old path, in `lle_layer_solo` organ dry renders (OS v1.66, note 60, velocity 100, key down at tick 1500, up at 48000): `B3 Old Forest` 0.045 against 0.056 (held peak 0.095, largest jump while held 0.006), `B3 Jazz Split` 0.013 against 0.039 (held 0.085, 0.003). Probes in the PR review, in other setups, read 0.169 against 0.024 and 0.0063 against 0.0238. The exact golden hashes of `engine`, `organ` and the whole file are recorded on Linux x86_64 release with the v1.66 update file.
- **Impact:** Every B3 render on the weight path changes, app, plugin and renderers. Organ golden segment: peak 0.543961 to 0.460304. Engine golden segment: peak 0.783320 to 0.783106. `render_hash` (D22 criterion 3): `4fc15593baf1524a37765b8feeb6af50f80e7ecffcb9cef7ba27249f4fcc24d7` to `ab9aac382aceee79f209e34ff05ee026cb4bc147c98e0e238fa6362456192afa`; only the `engine` and `organ` segments change. Click-stress baseline: chords 0 to 1, program 2 to 4 (the steps at note-off). The step's size depends on the wheel phases at the key event, so single notes differ (`B3 Jazz Split` sits 14 dB under the stage). The step skips the B3 tail filter, which is built into the wheel tables.
