# Re-check of the VERIFIED tags (second pass)

- **Checked:** 2026-12-26
- **Sources:** comment lines that say `VERIFIED` in `crates/` outside `nord-core/src/{synth,organ,piano}/`, searched at `4c90019c`; OS v1.66 and v1.68 update files and the RevK v1.66 factory bank (local only, D128).
- **Question:** does each tag name a check that runs, fails when the value changes, and compares with firmware, LLE or a capture? The [first audit](verified-tag-audit.md) was not relied on.

## Results

One row per tag line, with check, mutation result and verdict:

| Scope | CSV (`docs/research/data/`) | Rows | Held | Check fixed | Retagged | Wrong claim | Report only | Not a tag | PR |
|---|---|---|---|---|---|---|---|---|---|
| `nord-sharc` | `verified-recheck-sharc.csv` | 509 | 150 | 49 | 305 | 0 | 0 | 5 | #1714, #1737 |
| `nord-lle`, `nord-arm` | `verified-recheck-lle.csv` | 270 | 123 | 88 | 54 | 2 | 0 | 3 | #1734 |
| `nord-core/src/fx` | `verified-recheck-fx.csv` | 377 | 245 | 78 | 42 | 0 | 7 | 5 | #1749 |
| Other `nord-core`, `nord-gui`, `nord-panel`, `nord-plugin`, `nord-tools`, `nord-manager` | `verified-recheck-core.csv` | 359 | 86 | 89 | 93 | 0 | 56 | 19 | #1753 |
| **Total** | | **1515** | **604** | **304** | **494** | **2** | **63** | **32** | |

16 further core rows are `removed`: `main` deleted their files (f8bc5d57) after the check, so they are in no other column. No constant value was found wrong. "Wrong claim" is a false statement in a comment, corrected there.

## Report-only rows, followed up

On `main` at a2d52f47 (2026-12-27) most of the 63 rows had already lost the tag or gained a named check (#1783 and later). The rest:

| Claim | Outcome |
|---|---|
| `level_chain.rs` post-delay word and the two bus row pairs | EMPIRICAL: the cited runs print, nothing compares |
| Program change writes no voice word, pedal-down voice list, pedal re-strike, SMP hold decay | EMPIRICAL: same reason |
| `measured_tick`, `sample_kernel_key` | still VERIFIED, now naming Rust tests that fail when the value changes |
| `nord-plugin` name pin | tag dropped: a regression pin on our own history |

The CSVs keep the verdicts of the second pass.

## Not checked

- `nord-core/src/{synth,organ,piano}/` (another session).
- 30 lines that say `VERIFIED` outside comments: GUI help strings (`nord-gui/src/firmware_panel/info.rs`), parity variant labels (`nord-tools/src/parity_variants.rs`), an identifier and an assert message. The GUI strings and labels may now disagree with retagged source comments.
- Tags in `docs/` and `tools/`.
- Tags added to `main` after `4c90019c`.

## Limits

- Most firmware-backed checks need local images and skip in CI.
- Many rows rest on one representative mutation per claim; the CSV notes mark shared ones.

## Implications

A `VERIFIED` tag that was not re-checked here should not be trusted more than the tags that were: about a third of the checked rows did not hold as written.

## Follow-ups

- Re-check the GUI strings and parity labels against the retags.
- Run the image-gated tests on a machine that has the images, and fail on any skip.
