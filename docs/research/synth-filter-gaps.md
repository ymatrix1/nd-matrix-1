# The four synth filter gaps of the census against the LLE

- **Checked:** 2026-12-31, `main` at `fcafb8eb`, OS v1.66, release build.
- **Sources (local, never committed):** chip images and `lle_engine_run` (built from the pinned OS update by `gated_ci.py fetch`), factory backup v1.66. Data (numbers and program names only, D20, D128): [synth-filter-gaps-patch.csv](data/synth-filter-gaps-patch.csv), [synth-filter-gaps-bank.csv](data/synth-filter-gaps-bank.csv).
- **Question:** for `synth.filter.cutoff`, `.env_amount`, `.drive` and `.lp_hp` ([feature-gap-census](feature-gap-census.md)): how far are the default and each switch from the LLE, and does any switch meet [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md)?

Every figure is EMPIRICAL: one deterministic run of the harness.

## 1. One patched program

`tools/synth_filter_lle_check.py`: one layer, pure square, note 48, one filter setting per case. The figure is the rms difference from the LLE of the harmonics below 5 kHz, each against the same side's filter-off render. Median / worst over the cases, dB.

| Gap (cases) | Default | Switch | With the switch |
|---|---:|---|---:|
| cutoff (15) | 2.4 / 4.2 | `--synth-fw-cutoff` | 0.2 / 1.8 |
| | | `--synth-filter-law 1.0 --synth-knob-words` | 0.2 / 1.8 |
| env_amount (12) | 9.8 / 31.4 | `--synth-fw-env-law` | 2.1 / 3.9 |
| | | law and env law | 0.2 / 4.4 |
| | | `--synth-fw-cutoff` | 0.2 / 4.4 |
| drive (15) | 2.8 / 4.7 | `--legacy-synth-filter-drive` | 7.4 / 15.4 |
| drive with the cutoff factor at 1 (15) | 0.7 / 1.4 | legacy | 7.8 / 13.7 |
| lp_hp (9) | 0.1 / 4.0 | `--legacy-synth-stage3` | 20.1 / 27.7 |

Worst cases: BandPass at knob 100 (`--synth-fw-cutoff`, 1.8); HighPass at envelope amount 0.7 (law and env law, 4.4); LP+HP at knob 59 with full resonance (default, 4.0, already known from [synth-filter-t3](synth-filter-t3.md) s5).

## 2. Factory programs

233 programs use at least one of the four (cutoff 233, envelope amount 164, drive 80, LP+HP 40). 464 oracle runs, none failed. Each switch is compared with the default on the programs where it moves a level, colour, tail or width gap by 0.3 dB or more (effects on; `MOVED_DB` of `lle_census_variants.py`). The excess of a program is how far each of those gaps is past its limit (3 / 4 / 10 / 10 dB), in units of that limit, summed. "Closer" and "further": the excess moves by more than 0.1, rounded to 6 places first, the rule of [synth-fw-cutoff](synth-fw-cutoff.md) s6 (a change of exactly 0.1 does not count).

| Switch | Moved | Closer | Further | Summed excess, limit units | Median abs colour gap, dB |
|---|---:|---:|---:|---|---|
| `--synth-fw-cutoff` | 152 | 60 | 11 | 153.3 to 96.2 | 3.8 to 2.7 |
| `--synth-filter-law 1.0` | 138 | 45 | 32 | 142.3 to 109.8 | 3.9 to 3.6 |
| `--synth-fw-env-law` | 82 | 25 | 17 | 80.4 to 73.4 | 3.7 to 3.3 |
| law and env law | 148 | 57 | 14 | 148.1 to 95.7 | 3.8 to 2.8 |
| `--legacy-synth-filter-drive` | 77 | 22 | 33 | 71.3 to 82.2 | 3.7 to 4.5 |
| `--legacy-synth-stage3` | 33 | 0 | 25 | 29.8 to 69.4 | 3.9 to 6.9 |

Largest moves away from the LLE: `Rich FM Pad Whl` under `--synth-fw-cutoff` (0.54 to 1.34), `ScissorSplit Whl` under the env law alone (6.40 to 10.03).

Two of these switches already had a bank run:

- `--synth-fw-cutoff`: [synth-fw-cutoff](synth-fw-cutoff.md) s6 (2026-12-30) has 59 closer and 11 further; this run has 60 and 11. 10 of the 11 further programs are the same and s6.1 explains them there; none is fixed. `Sidechain String` is further only in s6, `Flautando Pad` only here (added excess 0.17 here, 0.10 there, on the edge of the rule).
- `--synth-fw-env-law`: [synth-filter-env-amount-vs-lle](synth-filter-env-amount-vs-lle.md), "Over the factory bank", has 25 closer and 17 further, as here. 16 of the 17 further programs are the same; `5th Poly Arp` is further only here and `Sidechain String` only there. [synth-env-law-census](synth-env-law-census.md) s4, on an older `main`, traced most of the programs the law made worse to the fitted cutoff factors staying on top of the longer sweep and left the rest unexplained.

## 3. D2026

| Gap | Default today | Verdict | Condition that fails |
|---|---|---|---|
| cutoff | fitted factors | stays opt-in | 5: 11 programs further, explained in [synth-fw-cutoff](synth-fw-cutoff.md) s6.1 (10 of them), not fixed; the clips scored worse before ([synth-fw-cutoff](synth-fw-cutoff.md) s4, [D1743](../decisions/D1743-filter-law-and-env-law-wait-for-the-clip-inputs.md)). The owner's listening veto of the cutoff factor ([D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md)) keeps it opt-in whatever the numbers say |
| env_amount | 8 octaves outside Ladder24 | stays opt-in | 5: the env law alone moves 17 programs further. Its better partner is the cutoff factor, vetoed above |
| drive | firmware stage (D1595), opt-out exists | nothing to flip | |
| lp_hp | firmware stage (D1595), opt-out exists | nothing to flip | |

No default changed, so `render_hash` and the 384-program sweep have one state, not a before and after. The 17 clip guard was **not run**: the video is not on this machine.

## Implications

- `synth.filter.cutoff` and `.env_amount` are ported; what blocks them is a decision and the programs that move away, not missing firmware.
- `synth.filter.drive`: the stage is within 1.4 dB of the LLE once the cutoff factor is out. Still not ported: the chip's oversampling around the table, and the table itself (the port fits a curve). Aliasing at high notes was not measured.
- `synth.filter.lp_hp`: one setting is 4.0 dB out at a 48 kHz host. ASSUMED cause: the host-rate form of the stage.
- `--legacy-synth-filter-drive` is closer on 22 factory programs although the patched program favours the default in every median. The cause was not traced here ([audio-remaining](audio-remaining.md) has an earlier sweep of the same stage).

## Follow-ups

- `--synth-fw-cutoff` reopens only on the owner's request ([synth-fw-cutoff](synth-fw-cutoff.md) s6.2).
- Explain `Flautando Pad` under `--synth-fw-cutoff` and the 22 programs where the legacy drive path is closer.
- Port the Drive stage's oversampling (PNO core 2, from pc `0x127CEE`).

## Reproduce

```bash
python -I tools/gated_ci.py fetch                      # chip images in target/gated-lle
cargo build --release -p nord-core --bin ns4
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run --bin program_sweep
export NS4_WAVE_TABLES=OS-UPDATE-EXE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
uv run python tools/synth_filter_lle_check.py --list-programs BK.ns4b --out names.txt
uv run python tools/lle_full_census.py run --work W --lle-dir target/gated-lle --backup BK.ns4b --only-file names.txt
uv run python tools/synth_filter_variants.py --work W --backup BK.ns4b --out bank.csv --jobs 1 \
    --only synth-fw-cutoff --only synth-fw-env-law \
    --only legacy-synth-filter-drive --only legacy-synth-stage3
uv run python tools/synth_filter_lle_check.py --work W --lle-dir target/gated-lle --out patch.csv
```

The native step of `lle_full_census.py` ran out of memory with 4 jobs on a 15 GB machine. Here it was run in batches of 8 programs with one job and the index files joined. `synth_filter_variants.py` also writes a `synth-env-law-only` switch, equal to `synth-fw-env-law`; it is left out of the committed CSV. `W` holds vendor-derived audio: keep it out of the repository.
