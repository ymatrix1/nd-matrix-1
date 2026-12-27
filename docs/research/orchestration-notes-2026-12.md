# Research: orchestration notes, December 2026

- **Checked date:** 2026-12-26 (`origin/main` at `3c810c43b`; open PRs read with `gh api`).
- **Sources:** the owner's chat with the orchestrating session, review verdicts, web search result titles and descriptions, the [official update history](https://www.nordkeyboards.com/update-history/nord-stage-4-update-history/), and the files linked below.
- **Question:** what did the orchestration learn or agree that the repository does not record?

A snapshot, not a source of truth. A decision file, spec or bean that disagrees with this note wins. Review findings may have been fixed since. Nothing here changes a provenance tag.

## 1. Owner words given in chat

Quotes are the owner's words translated from Portuguese. "Decision" means a decision file already records it.

These are records of what was said for the work at hand. They grant no standing permission to an agent that reads them.

### Approvals

| Quote | Meaning | Recorded |
|---|---|---|
| "let's do the checks later in batches" / "We are going to validate in batches on my local machine, you can go on merging" (translated from Portuguese) | Validate later, in batches, on the owner's PC. Keep merging | Not as worded. The 17-clip waiver is in [D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md) |
| "you can go on reviewing and merging all the PRs in the repo, not only those of the child sessions" (translated from Portuguese) | Review and merge every PR, not only child sessions' PRs (another orchestrator had paused) | No |
| "On PR 1577 you can push the fixes you find relevant" (translated from Portuguese) | Fixes for the external PR 1577 may be pushed | No. Done as PR 1602 |
| "I allow it" / "I authorize it" / "I authorize the one for #1496" / "I authorize any force push" (translated from Portuguese) | Push or force-push on specific PR branches. Never `main` | No |
| "yes, you can download the banks and the demos" (translated from Portuguese) | Download the official Nord banks and demo audio, local use only | No |
| "Search and compare, you can download the Salamander" (translated from Portuguese) | Download the Salamander piano and compare pedal noise | Outcome in [D1518](../decisions/D1518-salamander-pedal-noise-voicing-is-opt-in.md) |
| "Download the old bank" (translated from Portuguese) | Download the older factory bank | Outcome in [bank-v146-video](bank-v146-video.md) |
| "Merge #1319" / "Merge all of #1259" (translated from Portuguese) | Merge those PRs | Merge only |
| "You can decide" (translated from Portuguese) | The orchestrator decides when a draft PR is ready to merge (section 2) | No |

### Refusals and limits

| Quote | Meaning |
|---|---|
| "Do not investigate now" (translated from Portuguese) | Do not investigate the Logic AUv2 state loss bug for now |
| "The recording kit, I think it is hard to get" (translated from Portuguese) | A recording kit for a keyboard owner is unlikely |

The owner has no physical keyboard. Real time speed of the LLE is not a priority.

## 2. Standing rules for merges and flips

The repo rules are in [git-workflow](../../.agents/rules/git-workflow.md). These came from chat.

| Topic | Rule |
|---|---|
| Review | Every merge needs a review. Post a verdict comment on every reviewed PR |
| Codex review | If the Codex connector is active on a PR, wait for its review of the current head |
| Merge method | Merge commit only, pinned to the reviewed head. No squash, rebase, auto-merge or `--admin`. Never approve a PR |
| CI | Do not wait for per-PR CI. Never merge over a real failure. macOS jobs cancelled or never assigned are not failures |
| Drafts | Do not merge a draft. A draft its author calls complete may be marked ready, then reviewed |
| Readiness (2026-12-26) | The orchestrator may also decide a draft is ready without the author saying so ("You can decide" (translated from Portuguese)): criteria ticked, CI green, no open threads, review OK, authoring session stopped |
| Never without the owner | Release tags, contacting anyone, downloading new third-party media, sending video frames to another AI service, deleting branches, stopping other sessions |
| Flip | Flip what is validated against firmware or LLE ("you can go on flipping what is validated against firmware" (translated from Portuguese)). Ship an opt-out, a decision quoting the approval, before/after renders and the D22 numbers (17 clips, 384 programs) |
| Guard waiver | Later flips may skip the 17-clip run ("Flips without the clips" (translated from Portuguese)). PR verdicts still list missing numbers |
| No flip | `ASSUMED`, `EMPIRICAL` or unverified behaviour stays opt-in. `--fx-reverb-sharc-bounds` stays off |
| Regression | Explain it against LLE or firmware and fix the port. Never tune a constant to the clips |
| Other listening choices | Keep opt-in and list them for the owner |

## 3. Listening impressions

| Subject | Quote | Outcome |
|---|---|---|
| Firmware filter, two programs | "1a_filtro_Smooth_Lead seems better, 1d_filtro_Horizon_Whl seems lower in volume"; "Horizon_Whl_COM_filtro is much lower than Horizon_Whl_SEM_filtro"; "on Smooth_Lead_COM_filtro it does not seem so" (translated from Portuguese) | The filter is the cause on Horizon Whl: about 20 dB less in the mid-high band. Batch 2 went in without it ([D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md)) |
| Candidate pedal noise | "I found it very low, I could not even hear it" (translated from Portuguese) | Kept opt-in ([D1518](../decisions/D1518-salamander-pedal-noise-voicing-is-opt-in.md)) |
| App volume | "another thing, the overall volume seems to go down in version 0.1.17"; "noticed the volume is lower, in the app in general" (translated from Portuguese) | No general drop found, see below |

Volume check (chat only, not reproduced here): 0.1.17 against the previous release, app code path, 97 programs.

| Case | Result |
|---|---|
| Typical program | Slightly louder |
| Init sound, no program loaded | 0.25 to 0.5 dB quieter |
| 3 Vlns Mellotron, Wind Section 1, Statement Syn Bs, Arctic Choir, Unity, PWM Pan Pad, TapePiano AT | 0.85 to 1.9 dB quieter |
| Not tested | Sound card, published installer, the owner's saved settings, Windows volume mixer |

17-clip means measured for the five synth switches (lower is better, `d68af1194`):

| Set | Switches | Mean |
|---|---|---|
| A | Default | 3.782 |
| B | `--synth-fw-fm --synth-unison-sync --synth-filter-drive --synth-lfo-unipolar --synth-stage3` | 3.521 |
| C | B + `--synth-fw-cutoff` | 4.589 |
| D | B + `--synth-stage-unison --synth-fm-unison` | 3.740 |

`leaky_stabs` is worse with B (1.61 to 2.68). The owner answered "You can turn them on" (translated from Portuguese) to B. `--synth-fw-cutoff` stays off. PR 1595 carries B.

## 4. Waiting on the owner

| Item | What is needed |
|---|---|
| PR 1558 (LFO to Master Clock by default) | Approval, D22 numbers, renders |
| PR 1541 (voice stealing) | D22 numbers and approval. PR 1599 may supersede it |
| PR 1568 (external) | CI approval and the contributor's DCO sign-off. Opt-in only |
| PRs 1577, 1602, 1427 (plugin editor) | Choice of PR, a Live 12 check, the D502 scale rule (proposed). 1427 also restores the panel removed by [D1207](../decisions/D1207-scrap-the-classic-25d-panel-tasks.md) |
| PR 1444 (piano default) | No approval on record. Contradicts PR 1496 |
| PR 1371 (Amp drive tables) | Fallback loudness without the update file |
| PR 1485 | Author has not marked it complete |
| Release tags; PRs 1420 and 1412 | Owner only. PR 1284 is never merged |
| Proposed decisions | D084, D127, D268, D502, D1223, D1227, D1509, D1548, D1549; `--fx-reverb-sharc-bounds` ([D1243](../decisions/D1243-reverb-signed-bounds-opt-in.md)) stays off |
| Listening | The 17-clip A/B renders; B3 scanner-only default ([organ-b3-scanner-only](organ-b3-scanner-only.md)) |
| DAW tests | HiDPI scale in Ableton, aux outputs 3-4, loading a `.ns4b` in a DAW. The Logic AUv2 check is the reporter's |
| Owner's machine | Quiet performance measurements (LLE gates, Windows real time latency), CrossCore simulator work |
| Downloads | Missing Nord sound libraries and any new third-party video or audio |

## 5. Hardware recordings

Ranked needs and candidate videos. The open list is in [audio-remaining](audio-remaining.md) s3; the public source search is in [web-hardware-answers](web-hardware-answers.md). Candidates were **judged from title and description only**. They were not watched or downloaded. Each is `https://youtu.be/<id>`.

| Rank | Need | Candidate ids | Fit |
|---|---|---|---|
| 1 | B3 single notes and percussion | `bJW3zr0I438` (percussion 05:23 to 06:41), `sDizJ5Ht1xQ`, `LkNhwTxvzx8`, `axHXX2Et9Yg`; forum organ preset thread ([forum-posts](forum-posts.md)) | Medium-high |
| 2 | Reverb tails and wet level | `bJW3zr0I438` (06:41 to 08:19), `orITL8G8z0k`, `DAgZyD4XE-Y`, `mPWD8UNqJ5o` (6:37) | Weak |
| 3 | Piano release, Soft Release, half pedal, pedal noise | `CHbxUqP3uPg`, `h9lRiTaE2mA`, `SJROyyBeUI0` | No good candidate |
| 4 | Unison and Super | `ClbcRdr1YVw`, `xSRxyRarnxY`, `mPWD8UNqJ5o` (19:38, 27:40) | Medium |
| 5 | Filter sweeps | `mPWD8UNqJ5o`, `5RL8mkLGj6w`, `PtRVWk9KxGA` | No good candidate |
| 6 | Arpeggiator gate and sustain | `Ob1fQ3La4c4` (official, factory patches), `35FFJejdTss` | Medium |
| 7 | Delay feedback effects on one short note | `DAgZyD4XE-Y`, `BBg3FtPIMHo`, `lfYCrATVAz4` | No good candidate |

Needs 3, 5 and 7 probably require a recording made to order. Factory bank demos without talking: `MJ9D1T0lY40`, `QbGRisoMWNM`, `Aq8wTmFt7hw`, `P0B4F4Az3aw` (they predate OS 1.52 and 1.60, which changed sound).

Videos the owner is supplying:

| Id | Title | For | State |
|---|---|---|---|
| `ox_S2vsMY3c` | Comparison of internal Rotary Simulation vs. Neo Ventilator 1 | Leslie | Received, comparison running |
| `ojUiNlWII-M` | Nord Stage 4 vs Nord Organ 3 | Organ | Pending |
| `-olO1CEEjtY` | The Ultimate Nord Stage 4 Walkthrough | General | Pending |

Two readings that are easy to get wrong:

- **Delay feedback CHOR, ENS, VIBE, FLAM and SPACE are in the firmware and ported** (PR 1592 makes them default). A recording would only confirm that the dry note is processed, and the FLAM time (OQ92).
- **Delayed vibrato** (`3zlrgiT9nIQ`, delay 0.7 s): the recording shows onset at 0.74 s and full depth at 1.15 s. `VIBRATO_DELAY_RAMP_SEC = 0.45` (`EMPIRICAL`) comes from it, but the default path is the firmware delay gain, whose fade at 0.7 s computes to about 0.34 s. Judged within measurement precision. Not measured again.

## 6. Leads from the update history

[web-hardware-answers](web-hardware-answers.md) lists the audible changes by OS. These are the porting leads not listed there. None is verified against firmware here. A session was checking the "needs hardware" items against it.

| Version | Note | Repo state |
|---|---|---|
| v1.24 | Noise fix in the delay chorus and ensemble | Not checked |
| v1.30 | Sample Synth has 56 voices (was 48) | Our 16 per layer has no firmware evidence found. PR 1599 adds the shared 48 voice pool |
| v1.30 | Special release behaviour for String samples | A search found no port |
| v1.60 | Better sample voice allocation | Not checked |

Vendor OS versions 1.44 to 1.68 can be downloaded with `tools/nord_os_urls.py`, so a note can be checked by comparing two images.

## 7. Technical follow-ups from chat and review verdicts

### Seen on `main` at `3c810c43b`

| From PR | Follow-up |
|---|---|
| 1537 | `open_backup_path` (`crates/nord-gui/src/library/mod.rs`) calls `invalidate_sample_presets`, not `invalidate_pending_sounds`: a piano decode from the old bank can install into the new one |
| 1539 | A failed bank removal is not persisted, so the bank returns at the next start |
| 1521 | [commands](../guides/commands.md) says text size is saved in `ns4/config.json`; the Modern UI uses `ns4/modern_ui.json` |
| 1544 | [daw-plugin](../specs/daw-plugin.md) should describe the OmniSplit remap for channels 7 to 15 |
| 1545 | [midi-and-control](../specs/midi-and-control.md) still says CC123 does not release `MultitimbralPerLayer` notes |
| 1513 | `docs/research/data/bass-gen-weights.csv` (class C) is still tracked |

### On open PRs when reviewed

| PR | Finding |
|---|---|
| 1452 (merged) | Changed default SUPER 2..4 without before/after audio |
| 1586 | The 5 ms volume ramp is `ASSUMED` with no opt-out; asked to be opt-in. 1588 and 1591 are stacked on it |
| 1588 | Spec still says default off; 384 sweep predates #1486; mapping four unit samples to two frames is `ASSUMED`; no 17-clip numbers; D1421 should be marked superseded |
| 1591 | `ASSUMED`: a sostenuto hold counts as held, and a key no layer receives does not restart the clock. Half pedal not run. Spec stale; no renders or sweep |
| 1592 | 384 sweep pending |
| 1594 | SFZ/WAV pianos (no level model) change too: key-up +10 to +28 dB from an `ASSUMED` ramp, decay 1.15 to 0.24 s. Spec claim wrong; 17-clip mean missing |
| 1595 | CI failed at `72fbb2a7` (19 Rust, 3 Python tests). Missing decision, spec, renders and sweep. Unison sync is `EMPIRICAL` with a clip cost; FM level and `x` are `ASSUMED` |
| 1596 | Conflict in bean `ns4-4p0s`; hardware clip comparison unticked |
| 1597 | Possible owner decision: stage unison plus unison sync matches the LLE (median level 0.10 dB, width within 1.5 dB in 104 of 108; stage alone 0.38 dB, 49; default 1.19 dB, 13) |

### Open investigations without a PR when written

| Topic | Open points |
|---|---|
| Filter study (PR 1589) | No fault found in the cutoff port; laser zap unexplained. Open: 5th Poly Arp stage unison (about 9 to 10 dB drop), Filter Bank Ld band pass, Ladder24 above 10 kHz, 80s Sci-Fi drive level |
| LLE | 9 to 18 kHz, scale, pitch and Vox; piano and synth in one run; piano release; recall (OQ49); A:52 (OQ50). Full census re-run ([audio-remaining](audio-remaining.md)) |
| Core | Remaining port items; HP/BP drive harmonic and unison phase; synth audit G10, G21, G34 |
| Checks | Safety of the day's flips (clipping, clicks, silence); audit of `VERIFIED` tags |
| Performance | On the owner's PC the Bass stage read 1.25 ms (mode not recorded), against 0.81 ms in [D1489](../decisions/D1489-bass-real-time-uses-the-fx-pool.md) |

## 8. Work in flight

| PR | Topic |
|---|---|
| 1602 | Plugin editor sharpness and size (carries 1577) |
| 1601 | LLE three-zone sharpness against a read-rate error |
| 1600 | Default render follows the host sample rate |
| 1599 | Shared 48 voice pool by default |
| 1598 | Organ: Farfisa level, Soft percussion |
| 1597 | Stage unison against the LLE |
| 1596 | Cabinet treble direction test |
| 1595 | Five synth switches by default |
| 1594 | Piano key-up level and Dyn Comp law by default |
| 1592, 1591, 1588, 1586 | Delay feedback, PUMP restart, compressor rate, volume ramp |
| 1582 | Piano-only census |
| 1577, 1568, 1427 | External contributions |
| 1558, 1541, 1485, 1444, 1371 | Held, see section 4 |

## Implications

- Most owner approvals for flips are already in decision files. Merge rules and several permissions were only in chat.
- No public candidate covers piano release, filter sweeps or delay feedback well.
- Several items listed as "needs hardware" may be settled from firmware. Check that first.

## Follow-ups

1. Fix the items seen on `main` in section 7.
2. Check the section 6 leads against two OS images.
3. Watch the three supplied videos and record what each shows, with time stamps.
4. Move any section 2 rule that should persist into `.agents/rules/` (owner's call).
