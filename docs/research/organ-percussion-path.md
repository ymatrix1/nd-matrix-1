# Organ percussion path on the real firmware

Checked: 2026-12-05.

Sources: OS v1.66 ARM image run in the emulator (local-only `target/fw_unpacked/`, derived values only, D20/D128); `tools/arm_organ_perc.py` (new), `tools/arm_edit_capture.py`, `tools/arm_zone_capture.py`; [keydown-zones](keydown-zones.md), [organ-weights](organ-weights.md) s7, [arm-organ-messages](arm-organ-messages.md) s10, [organ-farfisa-bass](organ-farfisa-bass.md) s11; data [organ-percussion-keys-compact.csv](data/organ-percussion-keys-compact.csv).

Question: what does the ARM second engine family (`0xC00BF890` key-down, `0xC00BE348` record update, `0xC00BF610` key-up) send to the organ DSP for the B3 percussion, and where do the key-up and the velocity come from? (OQ19 tail, ROADMAP "Percussion path".)

Method: the zone-enabled rig of `arm_zone_capture` (organ layer A only, model 0 B3), the four percussion edit ids dispatched through the real layer client (`0x16B` enable, `0x177` harmonic, `0x178` speed, `0x179` level; value cells as `arm_edit_capture.apply_value`), then note-on velocity 100 and note-off, 8 ticks each (messages land at tick 3). Settings swept: off, on, +3rd, +fast, +soft, all. Keys 21..108 for off and on.

## 1. Findings

| Item | Result | Tag |
|---|---|---|
| Percussion item of a key-down | With enable on, the key-down sends a 5th voice record (`DM 0x954FA..0x95503`, `0x955A0/1`, `0xB4252..0xB4257`) and one **key weight** into window 2, `DM 0x95241 + (n - 24)` (keys 24..102, 79 words; `0x3CBE8000` at key 24 up to about `0x3D3F....`; table in `organ/b3_perc_fw.rs`). Keys 21..23 and 103..108 write their word too, at `n - 24` folded by octaves into the 79 words (rerun 2026-12-26, [D1883](../decisions/D1883-b3-top-partials-fold-as-the-arm.md); an earlier reading looked only at word `n - 24` and reported none) | VERIFIED (run, 88 keys, test `every_key_writes_the_word_the_arm_writes`) |
| Second harmonic partial | Ring word `DM 0xB3300 + fold(n - 24)` (fold by 12 into 0..78: key 21 to 9, 103 to 67) holds the percussion partial index `0xB3300 + i`, as the drawbar items hold theirs | VERIFIED (run, 88 keys) |
| Key carrier | `DM 0xB44CB = 2 x key weight` (clamped to the end keys 24 and 102), 0 on key-up | VERIFIED (run, 88 of 88) |
| Drawbar weights while percussion is on | The words of the wheels shared with the percussion item step down by the generator rule `T[note][n]` of [organ-farfisa-bass](organ-farfisa-bass.md) s11 (note 60: `0x3EBDA560` to `0x3E96C750`, 0.794; `0x3EE674E0` to `0x3EB4D890`, 0.785); it is the "n-th write" rule, not a fixed dip, so the native `0.708` Normal dip stays unsupported by this capture | VERIFIED (run) / reading EMPIRICAL |
| Key-up | `0xC00BF610` sends the same words back to rest: weight word 0, `0xB44CB = 0`, voice-record gains to `0x7F00`/`0x10`..., `DM 0xB44C2 = 0x34000000`; no decay value is sent, the percussion tail is DSP side | VERIFIED (run) |
| Velocity | None: the key messages of velocity 1..127 are identical (already [keydown-zones](keydown-zones.md) s4); percussion adds no velocity word | VERIFIED (run, 3 notes with percussion on) |
| Speed edit (Fast) | `DM 0xB44B8` `0x3F7FFF58` to `0x3F7FFC10`, `0xB44BC` `0xB7C00000` to `0xB8668000`, and `0xB44BE` x 1.4500 exactly. `1 - 0xB44B8` is 1.0e-5 (slow) and 6.0e-5 (fast): **6.00 x** | VERIFIED (run); reading as decay pole ASSUMED |
| Level edit (Soft) | `DM 0xB44BE` x **0.230537** (-12.75 dB), `DM 0xB44EB` 0 to 1.0 | VERIFIED (run); roles ASSUMED |
| Enable | `DM 0xB44C0` 1.0 (off) to 0.7 (`0x3F333332`, on), `0xB44BE` = `0x3EB23278` (0.348) for slow normal, plus the key-down percussion item above | VERIFIED (run) |
| Harmonic (2nd / 3rd) | The edit stores one flag (`0x901EE3F4`, the only RAM word that differs from harmonic 0, 4 MB diff) in the percussion state object; it is read by the record update `0xC00BE348` at `0xC00BE520`, which runs periodically: with a key held, the 2nd harmonic item written at tick 3 is replaced at **tick 233** by the 3rd (`DM 0x95265 = 0`, new item `0x9526C`, `0xB44CB` re-sent). That is why an 8 tick capture saw no difference. After the update has landed (300 ticks) the key-down writes the 3rd harmonic directly: weight `DM 0x95241 + (n - 24) + 7` (a semitone offset +7 = 19 - 12, the 2 2/3' partial over the 4'), keys 21..95 at that word and keys 96..108 at the same index folded down an octave (all 88 keys write, rerun 2026-12-26, D1883), ring partial `0xB3300 + fold(n - 24 + 7)`, `0xB44CB = 2 x weight`. Table `organ/b3_perc_fw.rs`, [organ-percussion-keys-3rd.csv](data/organ-percussion-keys-3rd.csv) | VERIFIED (run, 88 keys, test `third_table_matches_the_derived_csv`) |

## 2. Comparison with the native model

| Parameter | Native (`organ/mod.rs`, `drawbar_sum.rs`) | Firmware ratio | Verdict |
|---|---|---|---|
| Fast / slow decay | `tau` 0.18 s / 0.55 s (ratio 3.06) | pole step ratio 6.00 | differ if `0xB44B8` is a per-sample pole; open |
| Soft vs normal level | gain 0.06 / 0.12 (-6.0 dB) | -12.75 dB | differ if `0xB44BE` is the level; open |
| Fast vs slow level | same 0.12 | +3.2 dB (x 1.45) | differ; native has no fast boost |
| Per-key level | flat | table of 79 weights (about +4.6 dB from key 24 to key 60, then falling) | not modelled |

None of the native constants is changed here: the signal path from the words to the audible partial is the B3 processor `0x121E2B` (D-open, [b3-tone-source](b3-tone-source.md)), so the meaning of `0xB44B8..0xB44BE` is not yet confirmed by an oracle render.

## 3. The other organ models (2026-12-24)

The edit is not gated by model, the key is. With each `Edt_Org_kModel` value installed on layer A, percussion off against on (3rd harmonic), notes 48, 60, 72:

| Model | PNO words per note, off and on | Words that differ per note | Status |
|---|---|---|---|
| B3 (control) | 99, 139 | 23 | VERIFIED (run) |
| Vox | 8, 8 | 0 | VERIFIED (run) |
| Farfisa | 10, 10 | 0 | VERIFIED (run) |
| Pipe1 | 24, 24 | 0 | VERIFIED (run) |
| Pipe2 | 24, 24 | 0 | VERIFIED (run) |
| B3 Bass | 169, 169 | 0 | VERIFIED (run) |

In every row the edit itself writes the same three words of the B3 processor block (`0xB44BE`, `0xB44C0` = 0.7, `0xB44EB`), so those words alone are not percussion on another model. Command:

```bash
uv run --with unicorn --with capstone python tools/arm_perc_models.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap
```

End to end (VERIFIED (run), full ARM and SHARC, `lle_engine_run`): one factory program has percussion on a layer of another model, `Tiny Transistor` (Farfisa). Its organ-only copy re-packed with the percussion switches off renders sample for sample the same as with them on. The same edit changes the two B3 controls (`Solo n Walk B3` -35.26 to -36.54 dBFS, `B3 Chords n Solo` -33.24 to -38.30 dBFS).

At the time of this run the native engine added the partial on every model that summed drawbars (Farfisa and Pipe by default). Keeping it to B3, B3 Bass excluded, was added as an opt-in (D1503) and is now the default; `--percussion-b3-only off` restores the older behaviour. No factory program has percussion on a B3 Bass layer, so that row rests on the ARM run alone.

## Implications

- The percussion is a regular key item of the same generator as the nine drawbars, with a per-key weight table (read from the user's OS update file, `organ/b3_perc_weights.rs`; no values are stored, D128) and global coefficients that depend only on speed and level.
- Key-up and velocity: no velocity source exists for the organ; key-up is a plain reset of the same words.

## Follow-ups

1. Not done in this pass (an oracle render of the B3 processor `0x121E2B` with the percussion block needs the Python SHARC replay of `tools/organ_b3_pass.py` with new key sets and a hardware percussion clip; none exists): render the B3 processor with the percussion block of `perc_block()` against the oracle to confirm the roles of `0xB44B8..0xB44BE` and to fit the decay time; then add an opt-in `--b3-percussion-fw` flag (default flip needs the owner).
2. Done (2026-12-05): the 3rd-harmonic path, see the Harmonic row. Open: the record update period (230 ticks at 1 tick = 1 ms ASSUMED) and what the update does to a speed / level edit (not re-captured after settling).
3. A second drawbar setting (the table is for the default program). The fold of the keys outside the window is answered: they write an octave-folded word (D1883).
