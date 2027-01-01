# Settled envelope rates off: the D22 guard

- **Checked:** 2026-12-28, `main` at `b81da959d` against the branch with that commit merged, OS v1.66. The run of 2026-12-27 also shortened the oscillator envelope decay; this one does not (D1525 update).
- **Sources (local, never committed):** the Part A demo video, three lesson clips, the factory bank. `tools/synth_validate.py` (17 clips, `strip+st+tbl`; lesson clips with `settled=1` for `main`, `settled=0` here), `tools/emu_vs_hw.py --confirmed-only` (26 segments, default variant), `optin_sweep` (384 programs, 1 s).
- **Question:** what does turning the settled rate tables off move, and why do some clips get worse?

Score is the mean absolute band delta against the hardware in dB; lower is better. EMPIRICAL.

| Set | `main` | settled off |
|---|---:|---:|
| 17 synth clips, mean | 3.435 | 3.375 |
| 26 demo segments, mean | 2.716 | 2.661 |

| Clip (segment) | `main` | off | Envelope seen in the render, run of 2026-12-27 |
|---|---:|---:|---|
| `sweep_12db` (`synth_12db`) | 2.24 | 1.04 | |
| `lead_smooth` (`synth_lead`) | 0.94 | 0.78 | |
| `super_lp24_oopad` | 8.16 | 7.93 | |
| `pianopad_grand` | 1.72 | 1.55 | |
| `lead_crunch` (`synth_crunch`) | 0.68 | 0.91 | attack 86 to 76 ms, T60 8.7 to 12.7 s |
| `sine_pluck` (`synth_sineplk`) | 4.02 | 4.20 | attack 59 to 71 ms, T60 4.2 to 2.7 s (hardware 13.6 s), presence -1.1 to -3.3 dB |
| `sci_fi_80s` (`synth_80s`) | 1.25 | 1.32 | attack 80 to 73 ms, air +1.2 to +0.3 dB |
| `pad_silk` | 1.86 | 1.87 | |

The other changed clips move by 0.04 or less, all better. Over 384 programs 265 renders change, 14 by more than 0.5 dB RMS (at most 2.39 dB); no new clip, silence, NaN or panic. `Unclocked Pad` clips 2 frames with the settled tables and none without them.

## Cause of the three that get worse

The switch changes only the attack, decay and release coefficient tables of the amp and filter envelopes (`settled_rates_is_off_by_default_and_changes_only_the_rate_tables`). Until 2026-12-28 it also picked the oscillator envelope decay time; that is now Decay / ln 100 with either table (D1525). So each difference is amp or filter envelope timing at the program's stored indexes. The settled tables are the ones the full machine installs (`tools/synth_amp_env_lle.py`), so on these three clips the older tables are further from the firmware and also further from the recording, while on others they are closer to the recording. Why the recording favours the older tables there is **not traced** (bean `ns4-stgd`).

## Implications

- The default reads better on the mean and no longer equals the firmware's envelope times.

## Follow-ups

- Trace the disagreement between the full-machine reading and the clips.
