### D1259c. The filters of the generic and Electric piano timbres play with their gain, opt-in

- **Status:** accepted 2026-12-23.
- **Decided by:** task from the repository owner (port the Soft, Mid and Bright firmware filters).
- **Context:** D209 ported the per-note gain of modes `0x10..=0x1A` and read the timbre as "no filter". The sample DSP also gets a filter row for each of these modes (D1259b found the same request for the Clav).
- **Decision:** `--firmware-piano-timbre` with an OS update file (`NS4_WAVE_TABLES`) plays the eleven biquads of the mode's row on the layer mix, after the per-note gain. The mode comes from `mode_for_class`, as for the gain. Without the file the gain plays alone, as before.
- **Why:** The ARM sends exactly these rows (19 modes x 4 layers, 0 of 110 words differ, `tools/arm_piano_timbre.py filter`). Playing the gain without the filter gives a level change with no tone change.
- **Alternatives:** Keep the engine contour together with the gain (rejected: the contour is an ASSUMED model of the same control). A separate flag (rejected: one hardware control). Commit the coefficients (rejected: D128).
- **Impact:** Changes only opt-in renders with the OS file and a piano timbre on. No default change (D22). The Electric modes boost the treble by up to +21 dB. The Electric mode family is EMPIRICAL and no audio oracle exists yet ([piano-timbre-gain](../research/piano-timbre-gain.md) s7).
