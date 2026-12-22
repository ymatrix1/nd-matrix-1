### D1094. The engine FDN reverb is deleted; every model runs its firmware routine

- **Status:** accepted 2026-12-22.
- **Decided by:** owner, 2026-12-22 ("Delete the old reverb").
- **Context:** Since [D410](D410-the-firmware-reverb-is-the-core-default-it-runs-at-the-dsp.md) the firmware reverb is the default. The engine FDN was a second implementation reachable only through `--legacy-reverb`, `--legacy-fx-ports`, `--legacy-mod2` and `--legacy-all`.
- **Decision:** Delete the FDN, its state, `fx/reverb_variation.rs` (including the D355 pre-delay opt-in) and the `FirmwareFx::reverb` / `reverb_mix` switches. `--legacy-reverb` and `--engine-reverb` return an error. Delete `reverb_default_check` and `reverb_default_ab`.
- **Why:** The default paths never ran it, and it misses the firmware tail by 160 % to 500 % ([reverb-default-fw](../research/reverb-default-fw.md)).
- **Alternatives:** Keep it behind the flag (rejected by the owner: duplicate code). Accept and ignore the flag (rejected: a render would differ silently from what was asked).
- **Impact:** The default render is bit identical (`render_hash`). `--legacy-fx-ports`, `--legacy-mod2` and `--legacy-all` now use the firmware reverb, so their reverb output changes. The FDN against firmware comparison needs git history. The `fx_reverb` ranking group and two parity variants are gone. `ReverbColor::Chorale` stays and plays as colour 0, as it did by default.
