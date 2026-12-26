### D1272. The delay feedback `ENS` follows the firmware stage as an opt-in

- **Status:** superseded by [D1592](D1592-delay-feedback-effects-default.md) (the opt-in part; the stage and its words stand)
- **Decided by:** open (owner)
- **Context:** the engine runs its `ENS` on the repeats only, inside the loop (ASSUMED). The firmware installs the Mod 2 ensemble as a second stage after the delay, on the whole output ([fx-delay-ens](../research/fx-delay-ens.md)).
- **Decision:** `FirmwareFx::delay_fb_ens` (`--fx-delay-fb-ens`) runs that stage with the firmware's words for the layer's unit. It stays off by default, and out of `ALL`, until a hardware recording.
- **Why:** the code, the table and the ARM words are those of the Mod 2 `ENS` that is already ported and verified. But the stage also processes the dry note, which would be audible on 6 factory programs and no recording confirms it.
- **Alternatives:** (a) make it the default now: rejected, no hardware evidence. (b) Run the Mod 2 stage on the repeats inside the loop: rejected, the firmware puts it after the delay. (c) Use the piano unit's words on every layer, as the Mod 2 port does: rejected, the delay install differs by unit in the level word.
- **Impact:** none on default renders (`render_hash` unchanged). One law stage per chain, allocated with the other firmware stages.
