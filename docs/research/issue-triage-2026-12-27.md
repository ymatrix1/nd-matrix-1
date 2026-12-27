# Open issues and forum threads: what is fixed, covered or new

- **Checked:** 2026-12-27, `main` @ `aabef9a1` at the start, latest release v0.1.18.
- **Sources:** all open GitHub issues with their comments; open and merged pull requests; `.beans/`; web search results for forum threads. No forum page was fetched (`norduserforum.com` forbids automated fetching): titles and links only. Issue text was treated as data.
- **Question:** for each user report, is it reproducible, already covered by a pull request, or new?

## 1. Open issues (13)

| Issue | Report | State | Covered by | Next step |
|---|---|---|---|---|
| #1779 | AU editor shows defaults after reopen; panel too big for 14 inch | Not reproducible here (needs macOS) | Draft #1789 (restored sound), draft #1793 (window size) | Review both. Not covered: firmware status shown as not loaded, Logic clipping on window drag |
| #1721 | "wuup" on piano key release | Reproduced in #1760 | Draft #1760 | Review |
| #1237, #1236 | A:36, A:35 unlike hardware | Cause recorded | #1648 (merged), beans `ns4-k7qd`, `ns4-p3gt`; #1595 flips part of it | Owner: remaining switch flips |
| #940 | A:29 kick, A:17 Dual Gates | Partly fixed | #1648, #1655 (sequencer position, merged after v0.1.18), bean `ns4-p3gt` | Open: A:29 kick pitch, layer B level, the remaining switch flips |
| #1222 | Presets not saved with the DAW project | Fixed by #1115 (v0.1.16) | Draft #1812 adds host tests | Reporter retest, after #1789 (see below) |
| #1217 | Notes skipped at the voice limit | Fixed in v0.1.16; test `a_full_pool_steals_the_oldest_voice_first` passes | bean `ns4-vstl` | Reporter retest, then close |
| #1204 | Crackle with piano Dyn Comp | Fixed in v0.1.16; test `dyn_comp_gain_has_no_steps` passes | bean `ns4-dcck` | Reporter retest, then close |
| #1157 | Piano A type, timbre, touch stuck | Fixed in v0.1.16; test `piano_a_shows_its_layer_overrides_over_the_global_selectors` passes | bean `ns4-pa1o` (DAW check open) | Reporter retest, then close |
| #994 | Small or blurry editor | Fixes merged (#1577, #1602), in v0.1.18 | bean `ns4-sg94` (Live 12, Sandyne check open) | Reporter retest on v0.1.18 |
| #941 | Other piano libraries | Partial SFZ shipped | none open | Reporter to confirm |
| #691, #654 | CPU load, crackling | Measured below | #1722, #1724, #1703 (merged), drafts #1775, #1822; bean `ns4-c882` | Reporter retest |

No new open issue without an owner was found, and no small fix was left to make.

- **#1222 and #1779 look alike to a user.** #1779 says the sound is restored but the editor shows defaults. A #1222 retest before #1789 merges may read that as "not fixed". This is an inference; no DAW was run.
- **#1204 is the piano `DYN COMP`,** not the effect compressor. The row in [remaining-work](remaining-work-2026-12-26.md) pointing to #1588 is the wrong lead.
- **CPU,** `ns4 bench --blocks 300` on a 4 core cloud container (128 frames, deadline 2.667 ms). Not the reporters' hardware, so no before and after is claimed:

| Scenario | Mean / p99 ms | Late blocks |
|---|---|---|
| `idle` | 0.71 / 0.81 | 0 of 300 |
| `worst` | 3.40 / 4.13 | 300 of 300 |

## 2. Forum threads (search results, titles only)

The mapping is from the title alone, so it is **ASSUMED** that a thread is about what its title says. None was reproduced.

| Thread | Nearest work here | State |
|---|---|---|
| [Google sheet for NS4 issues/bugs](https://www.norduserforum.com/viewtopic.php?p=170904) | none | New source: a community bug list for the instrument. A person can open it; worth an export |
| [Arpeggiator start on note](https://norduserforum.com/viewtopic.php?p=173414) | #1655 (merged), #1568, #1799 | Covered |
| [NS3: Arpeggiator "keyboard Sync" with MST CLK](https://www.norduserforum.com/viewtopic.php?p=184644) | draft #1817 | Covered (older model) |
| [Stage 4 Master Clock Sync issues (with Ableton Live)](https://www.norduserforum.com/viewtopic.php?p=167838) | `specs/master-clock.md` | Not checked |
| [Nord stage 4 midi Clock](https://norduserforum.com/viewtopic.php?p=166265) | same | Not checked |
| [Wrong note in mono voice when releasing notes](https://www.norduserforum.com/viewtopic.php?p=174642) | voice priority release rule, D1706 | Possibly the firmware rule already ported |
| [Nord Stage 4 - Glide Rate Range (Bug?)](https://www.norduserforum.com/viewtopic.php?p=170722) | `--synth-glide-law` | Not checked |
| [NS4, bug with sustain and extern section?](https://www.norduserforum.com/viewtopic.php?p=164071) | bean `ns4-ymci` (Extern) | Extern is not implemented |
| [NS4 no effect trail update?](https://norduserforum.com/viewtopic.php?p=170810) | `--program-fx-global`, GLOBAL reverb | Not checked: where the layer volume sits against delay and reverb tails |
| [NS(4) Reverb Effect Chain Question](https://www.norduserforum.com/viewtopic.php?p=165598) | same | Not checked |
| [Stage 4 Random Reverb Issue](https://www.norduserforum.com/viewtopic.php?p=177739) | none | New, too vague to act on |
| [Nord Stage 4 - Seamles reverb transition is missing](https://www.norduserforum.com/viewtopic.php?p=175367) | none | Instrument limitation by its title |
| [Pedal noise with included pedal, or only the triple?](https://www.norduserforum.com/viewtopic.php?p=169613) | draft #1763, OQ91 | Covered in part |
| [NS4 layer scene II button - same sound different FX?](https://www.norduserforum.com/viewtopic.php?p=181129) | none | Not checked |
| [Organ swell pedal can't control volume of synth or piano layer?](https://www.norduserforum.com/viewtopic.php?p=177456) | pedal assign | Not checked |

No thread about this emulator was found.

## Implications

- The queue is review and reporter retests, not new code.
- #1204, #1217 and #1157 can be closed once the reporter confirms on v0.1.18.

## Follow-ups

- Owner or a person with a browser: open the community bug sheet. It lists behaviour of the instrument that the manual does not.
- Check the effect tail against layer volume on the firmware (LLE) before acting on the trail threads.
- #1779 firmware status after reopen: needs a macOS run.
