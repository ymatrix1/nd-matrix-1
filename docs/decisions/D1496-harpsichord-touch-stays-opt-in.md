### D1496. The harpsichord touch stays opt-in (flip batch 3 flips nothing)

- **Status:** proposed 2026-12-24 (decided when pull request 1496 is merged) Superseded by [D1757](D1757-harpsichord-touch-is-default.md).
- **Decided by:** not decided; the merge decides. The task was the repo owner's "Start both new PRs" (a third flip batch of validated switches). The coordinating session's review asked to apply D1314a here.
- **Context:** an audit of the switches still off found one candidate, `--firmware-piano-harpsichord-touch` ([D1403](D1403-muted-extra-voice-and-harpsichord-x-are-opt-in.md)). The `X >> 2` shift is VERIFIED, but turning it on by default also turns on two unverified things that shape the sound.
- **Decision:** keep it opt-in. No default changes in batch 3.
- **Why:** [D1314a](D1314a-every-verified-switch-is-the-default.md) flips a switch only when it adds no new `ASSUMED` or unmeasured part that shapes the sound. Two do: (1) that the firmware sets the flag from class 7 (ASSUMED, [piano-sound-level](../research/piano-sound-level.md) follow-up 1); (2) the default key-up sample follows the shifted voice, while whether the ARM shifts the key-up level is not probed (follow-up 3).
- **Alternatives:** flip it (rejected: breaks D1314a); flip only the struck voice and leave the key-up unshifted (rejected for now: the class 7 link stays ASSUMED).
- **Impact:** default render unchanged. The PR keeps two test fixes in `render_opts_ported.rs`. For the owner: with the switch on, `French Harpsi` is 3.4 dB louder, `Continuo` 0.02 dB, `Forlorn Whl` unchanged (`program_sweep`, v1.66). Turning it on anyway is the owner's call.
