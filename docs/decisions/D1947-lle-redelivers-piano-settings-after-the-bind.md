### D1947. The LLE hands the firmware the piano Timbre and Dyn Comp again after the library bind

- **Status:** proposed 2026-12-27 (accepted when pull request 1947 is merged)
- **Decided by:** the owner asked for the fix, 2026-12-27: "ok, fix it in the LLE" (translated from Portuguese). The method is the implementing agent's.
- **Context:** the program is recalled before the stand-in bind, so the `kEq` listener finds no piano in the empty sound directory and takes the generic modes, and Dyn Comp reads Off ([lle-piano-redeliver](../research/lle-piano-redeliver.md), bean `ns4-lpr1`).
- **Decision:** `Arm0::bind_piano` lends the directory one entry for the bound sound, dispatches the stored `kEq` and Dyn Comp, and restores the directory (`nord_lle::piano_redeliver`). On by default, OS v1.66 only.
- **Why:** the firmware keeps the mapping from setting to words; the harness only supplies what it cannot find.
- **Alternatives:** write the mode into the layer from Rust (rejected: copies the firmware's family table); bind before the recall (rejected: the Rust boot recalls before a sound can be served); leave the entry in the directory (rejected: other firmware code walks it).
- **Impact:** LLE renders of programs with a bound piano and a Timbre or Dyn Comp setting change, and so would golden pins made from such a program. Native renders do not change. Earlier LLE piano censuses were not re-run.
