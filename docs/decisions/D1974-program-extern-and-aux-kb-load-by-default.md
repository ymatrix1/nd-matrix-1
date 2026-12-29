### D1974. A program's Extern and Aux KB settings load by default

- **Status:** proposed
- **Decided by:** not yet; the owner confirms by merging.
- **Context:** The instrument stores Extern and the Aux KB switch and curve with each program (manual p.57-58). The engine ignored them (bean `ns4-fg14`), so a user program with an Extern layer sounded internally.
- **Decision:** A program load sets them. `--legacy-program-extern` turns this off, also when the option is applied after a load.
- **Why:** The bit positions and values are what the v1.66 ARM holds after recalling a patched program, 73 of 73 fields ([program-recall-fields](../research/program-recall-fields.md), `tools/arm_program_fields.py`). An Extern layer makes no sound on the instrument.
- **Alternatives:** Opt-in (rejected: a stored Extern layer would keep sounding, unlike the instrument).
- **Impact:** Guard numbers (D22): none of the 384 factory programs or 8 Live slots of the v1.66 backup has Extern or Aux KB on, so the factory renders do not change; the `golden_render` hashes are unchanged. A user program with Extern on now sends MIDI and is silent on that layer, and loading a program without Extern switches a panel Extern layer off.
