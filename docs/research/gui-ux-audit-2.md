# GUI UX pass 2: the running app, with and without files and devices

Checked date: 2026-12-26, `origin/main` be066b4c.

Sources: release `nd-matrix-1` under Xvfb and openbox, driven with `xdotool`; Nord OS update v1.66 and factory restore RevK v1.66 in git-ignored `.reference/`; [gui-audit](gui-audit.md) (pass 1). Screenshots show vendor program names and are not committed.

Question: what does a user run into when using the app, beyond what pass 1 found and fixed?

## Coverage

| Covered | How |
|---|---|
| First run, Guided Setup, OS file and bank loading by path | release app, real files |
| No audio device, null ALSA device, no MIDI | release app |
| All ten Settings tabs, preset browser, Save dialog, Synth sub-tabs, Auto / Inline / 2x2 / Tabs, XY pad, hidden keyboard, Panic | release app, screenshots |
| Window 720x520 to 1920x1080, text size 124 %, light theme | release app, screenshots |
| Program stepping, computer keyboard notes | release app, factory bank |

Not covered:

- Each knob and chip was not driven again. Pass 1 drove them headless.
- Plugin editor: `nd-matrix-1-standalone` cannot open its window here (baseview `InvalidFBConfig` under Xvfb).
- Sound was not heard. Real MIDI ports, DAW hosts, native file dialogs, drag and drop and OS HiDPI scaling were not tried. See [the manual checklist](../guides/ux-checklist.pt.md).

## Fixed

| PR | Problem |
|---|---|
| #1690 | Settings path rows 14 px wider than their cards; header short of the dialog edge |
| #1691 | Off values shown as 0 or -1; transpose, fine tune and dB without units |
| #1692 | Preset browser opened under Guided Setup when a bank was on the command line |
| #1693 | No audio output: status read `Ready`, nothing said why |

## Open, not fixed here

| # | Finding | Why not fixed | Suggested choice |
|---|---|---|---|
| 1 | A layer that was off when a program loaded never got that program's piano or sample bank: switched on, it played what was there before, or nothing. Fixed in `library/deferred.rs`. Correction: the A:14 Piano A example first given here was wrong (White Grand is its own stored piano; the other name was seen while it was still decoding). Reproduced on A:14 Piano B: `No Piano Sample Loaded` before the fix | fixed | none |
| 2 | `Split / Layer` pill covers the end of a long program name | `modern_ui/mod.rs` is in #1427 | Truncate the name before the pill |
| 3 | At 720x520 `CLEAR` overlaps `LIVE`; the setup banner text runs under its button | same | Wrap the ribbon; truncate the banner |
| 4 | Footer always reads `Zones: 4 (C3 / C4 / C5)` and `play MIDI`, also with no MIDI | `footer.rs` is in #1427 | Show the real split; name the MIDI port or say none |
| 5 | Inline layout at 1360 px cuts Synth and hides Effects, with no visible hint | design | Show a scrollbar, or disable Inline below its width |
| 6 | Light theme: switched-off sections are almost invisible | design | Less fade in light theme |
| 7 | OS file loaded in Setup needs an app restart | design | Reload tables live, or offer a Restart button |
| 8 | User presets store only organ A drawbars, synth cutoff and resonance (pass 1 D1, still so in `UserPresetEntry`) | format choice | Store the whole program |
| 9 | Browser lists programs by name, so slots read A:57, A:27, A:32 | design | Order by slot, with a name sort option |
| 10 | `Load & Close` stays active with an empty list | minor | Grey it out |

## Implications

The gaps that remain are mostly state the screen does not show (4) and layout in `mod.rs` and `footer.rs` (2 to 4), which should wait for #1427.

## Follow-ups

- Owner: run the manual checklist; pick on 5, 7 and 8.
- After #1427 merges: findings 2 to 4.
