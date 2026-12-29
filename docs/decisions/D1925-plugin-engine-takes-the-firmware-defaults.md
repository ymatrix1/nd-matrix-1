### D1925. The plugin engine takes the firmware defaults

- **Status:** proposed 2026-12-27 (merging the pull request accepts it)
- **Decided by:** task for the repository owner; the owner decides by merging.
- **Context:** the owner reported that the plugin sounds much quieter than the recordings. The plugin engine was a raw `Stage4Engine`; the standalone and the CLI apply `FirmwareOptions::default()` ([plugin-level-compare](../research/plugin-level-compare.md)).
- **Decision:** `new_plugin_engine` applies `FirmwareOptions::from_args` with no flags, the options the standalone and the CLI start with.
- **Why:** D73 and later decisions made these defaults for every user of the engine options. The plugin missed them, and lost a layer on some programs.
- **Alternatives:** apply `FirmwareOptions::default()` (rejected: with an OS update file `apply_exact` then turns the file-backed organ, sample and synth switches off); turn on firmware routing only (rejected: up to 1.8 dB of difference stayed on 7 of 32 programs from the three synth switches); change the raw engine default (rejected: D22 keeps it for tests and tools).
- **Impact:** a DAW project can sound different after the update: firmware layer routing, ladder envelope law, ladder rate, oscillator before the filter. With `NS4_WAVE_TABLES` set, the file-backed switches stay on as in the standalone; a file known only from the saved settings still does not turn them on in the plugin. The plugin golden hash is re-recorded on Linux. No engine, CLI or standalone change.
