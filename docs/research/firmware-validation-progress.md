# Firmware validation progress

- **Checked:** 2026-12-27.
- **Sources:** [feature-gap-census](feature-gap-census.md) ranking, the open pull requests on that date, [D1288](../decisions/D1288-compressor-position-is-after-the-amp-fast-words-verified.md), [D1314b](../decisions/D1314b-the-remaining-verified-ports-are-the-default.md) and the notes linked in the table.
- **Question:** for each assumed or unmodelled feature, in order of factory programs affected, has it been checked against the firmware or the LLE?

Status:

| Status | Meaning |
|---|---|
| `checked here` | run against the LLE in this work |
| `done earlier` | the default already follows the firmware for what the row names; the census row is stale |
| `open PR` | another session's pull request covers it; its files were not edited |
| `held` | ported, but an earlier review left it opt-in; the reason is quoted from D1314b or the named decision, and was not re-tested here |
| `not decidable` | the firmware tools cannot settle it |
| `not checked` | nothing done in this work |

| # | Census id | Programs | Status | Note |
|---|---|---|---|---|
| 1 | `fx.reverb.multi_bounds` | 325 | not decidable | what the chip reads past the flagged addresses is not decidable on the simulator ([D1243](../decisions/D1243-reverb-signed-bounds-opt-in.md)); also on hold at the owner's request (D1314b) |
| 2 | `synth.envelope.attack` | 289 | checked here | the default matches; no flip ([synth-amp-env-lle](synth-amp-env-lle.md)) |
| 3 | `piano.level_slew` | 272 | held | the owner listened on 2026-11-15 and preferred the default |
| 4 | `piano.release` | 272 | open PR | #1760, piano release session |
| 5 | `piano.pedal_noise` | 240 | open PR | #1763, fitted to a recording |
| 6 | `synth.filter.cutoff` | 233 | open PR | #1743 |
| 7 | `piano.string_res` | 223 | held | checked on the LLE: the firmware adds voices only when the pool is quiet, which the opt-in port does not do; the walked list's order is not traced ([piano-resonance-voices](piano-resonance-voices.md) s7) |
| 8 | `synth.filter.env_amount` | 164 | open PR | #1743 |
| 9 | `fx.delay.line` | 155 | held | bus scale, dry-note processing or ring ASSUMED |
| 10 | `synth.sample.pitch` | 119 | open PR | #1769 |
| 11 | `fx.comp.order` | 117 | done earlier | the engine order is the ARM's (D1288); `compressor_first` is refuted |
| 12 | `synth.lfo.shape` | 105 | open PR | #1678 |
| 13 | `synth.unison.stage` | 95 | held | other stage types ASSUMED, lane routing untraced, one program 17 dB too wide |
| 14 | `synth.filter.drive` | 80 | open PR | #1595 |
| 15 | `piano.timbre` | 80 | held | class family map EMPIRICAL |
| 16 | `synth.mono` | 59 | not checked |  |
| 17 | `fx.delay.analog` | 49 | held | bus scale ASSUMED; time glide ASSUMED outside the organ unit |
| 18 | `synth.filter.lp_hp` | 40 | open PR | #1595 |
| 19 | `synth.unison.level` | 36 | not checked | the loudness of one voice is already the firmware's (D1314a) |
| 20 | `synth.lfo.unipolar` | 33 | open PR | #1595 |
| 21 | `synth.osc.fm` | 25 | open PR | #1595 |
| 22 | `organ.rotary` | 24 | held | level, ring and CPU open; EMPIRICAL fit |
| 23 | `synth.arp.walk` | 21 | open PR | #1799, #1758, #1568 |
| 24 | `synth.osc.shape_saw` | 20 | held | as row 13 |
| 25 | `organ.vibrato` | 19 | held | `b3_scanner` ASSUMED mute, clock and ring-down; over the CPU budget |
| 26 | `synth.unison.sample` | 17 | open PR | #1769 |
| 27 | `synth.unison.fm` | 16 | held | built on the placeholder FM voice |
| 28 | `synth.vibrato.sample` | 14 | open PR | #1769 |
| 29 | `piano.unison` | 14 | held | pan law and channel order not measured |
| 30 | `synth.osc.wavetable` | 12 | not checked |  |
| 31 | `fx.delay.fb_flam` | 11 | held | dry-note processing or behaviour ASSUMED |
| 32 | `synth.sample.dynamics` | 10 | not checked |  |
| 33 | `piano.timbre.dyno` | 9 | held | as row 15 |
| 34 | `synth.lfo.clock` | 8 | open PR | #1558 |
| 35 | `fx.amp.cabinet` | 7 | held | the `2F` to `F` step and the accelerator kick ASSUMED |
| 36 | `organ.vox.key_order` | 7 | done earlier | on by default (D1314), opt-out `--legacy-vox-key-queue` |
| 37 | `piano.soft_release` | 5 | held | law ASSUMED |
| 38 | `piano.timbre.clav` | 5 | not checked |  |
| 39 | `organ.pipe2` | 4 | not checked | the wave itself is on by default with an OS update file (D1314b) |
| 40 | `organ.b3_bass` | 4 | held | over the CPU budget |
| 41 | `organ.farfisa` | 2 | held | over the CPU budget |
| 42 | `fx.amp.to_rotary` | 2 | not checked |  |
| 43 | `organ.percussion.other_model` | 1 | not checked |  |
| 44 | `synth.glide.sample` | 1 | open PR | #1769 |
| 45 | `synth.legato.sample` | 1 | open PR | #1769 |

The manual cross-check gaps and the `ASSUMED` / `EMPIRICAL` tags outside these rows were not started. #1780 to #1787, #1795, #1796 and #1801 are re-checking `VERIFIED` tags.

## Implications

- Rows 2, 11 and 36 should be removed from, or narrowed in, the census rules (`tools/program_gap_*.py`) once #1595 and #1769 merge.
- The `held` rows need the named unknown traced before a flip.

## Follow-ups

- Next by program count without another owner: row 7 (trace the order of the walked voice list), then row 16 (mono and legato voice logic against the ARM).
