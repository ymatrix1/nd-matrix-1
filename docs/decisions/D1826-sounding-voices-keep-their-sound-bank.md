### D1826. Sounding voices keep their sound bank through a sound change

- **Status:** proposed 2026-12-27 (accepted when pull request 1826 is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)); the application is the implementing agent's.
- **Context:** `replace_sound` / `replace_sample` stopped every voice on a program change. The ARM writes no word of a sounding voice and releases it normally at key up ([program-change-voices](../research/program-change-voices.md)); the manual says sustaining notes are maintained.
- **Decision:** on by default: a voice reads the bank that was loaded when it started, one older bank per layer. `--legacy-sound-change-cut` and `--legacy-all` stop the voices as before.
- **Why:** VERIFIED on the ARM for the voice words of a synth and a piano plus synth program; which word is which kind of voice is not identified, so the same rule for piano and sample voices also rests on the manual.
- **Alternatives:** a short fade before the swap (rejected: the hardware does not cut); keeping old parameters too (not done here: needs a second set of layers and effects).
- **Impact:** `stress_sweep` click check (48 kHz, 64 frames) on the eight worst programs of [stress-sweep](../research/stress-sweep.md): the step at the change does not improve (`70s CP Strings` 0.464 to 0.475, the other seven unchanged to three decimals), because new parameters and layers that turn off dominate it. Only a sound change under sounding voices differs; a render that loads its sounds before the first note is unchanged. One extra bank per layer can stay in memory until the next change. New parameters still apply to old voices.
