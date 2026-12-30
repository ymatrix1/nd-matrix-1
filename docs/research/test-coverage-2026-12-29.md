# Test coverage and behaviour gaps (2026-12-29)

- **Checked date:** 2026-12-29
- **Sources:** `origin/main` at `abb9d22e` (PR #2000, `tools/` only, merged during the run and is not measured); `cargo-llvm-cov` 0.9.4 with `rustc` 1.100.1; `coverage.py` 7.13.0 with Python 3.13.18; Linux x86_64 cloud container, 4 cores, debug builds. Local data (git-ignored, never committed): OS v1.66 and v1.68 update files and the v1.66 factory bank, obtained as `AGENTS.md` describes.
- **Question:** What do the tests cover with and without local firmware data, where is the user risk, and which behaviour tests are missing?

## Result

- Line coverage is high (Rust 88.7 % without data, 89.9 % with data; Python 83.6 % and 83.7 %). It did not stop the recent bugs: each sits in a module with more than 90 % line coverage, because no test asserts the behaviour the player sees or hears.
- CI has no firmware data. 521 distinct Rust tests return early there and count as passed.
- The exact audio hashes pass today and CI never checks them.

## Method

| Step | Command or rule |
|---|---|
| Rust | `xvfb-run cargo llvm-cov --workspace --all-features --all-targets --no-fail-fast --lcov` |
| Rust line count | Product lines only: test files and inline `#[cfg(test)]` items are removed from the lcov data, with the filter in the appendix. |
| Python | `coverage run -m pytest` with `source=tools`, `tools/tests/` omitted, subprocesses included. Lines, not branches. |
| With data | `NS4_FACTORY_BACKUP`, `NS4_WAVE_TABLES`, `NS4_OS_UPDATE_{166,168}`, `NS4_ARM_{CODE,SRAM}_{166,168}`, `NS4_LLE_DIR`, `NORD_UOP_FW`, `NORD_SHARC_ORG_IMAGE`. |
| Skips | `NS4_SKIP_LOG` (Rust), `pytest -rs` (Python). |

Line coverage says a line ran, not that its result was checked. Debug builds; release-only paths were not measured. Windows and macOS code was not measured.

## Run results

| Run | Rust passed / failed / ignored | Python passed / failed / skipped |
|---|---|---|
| Without data | 10,862 / 0 / 10 | 5,409 / 0 / 51 |
| With data, first run | 10,837 / 25 / 10 | 5,439 / 0 / 21 |

The 10 ignored tests are 8 `nord-sharc` benchmarks and 2 JIT comparisons that need a real ORG image.

### The 25 failures with data

| Tests | Cause | Result of the rerun |
|---|---|---|
| 22 in `nord-lle` (`fw_values_*`, `fw_values_dsp_tests`, `fx_effect`, `fx_pump_self_start`, `live_audio`, `sample_layer_gate`, `sy_flash_ffs`, `sy_pitch_writer`) | My image folder lacked `boot_log.jsonl` at its root, `eeprom-blank.bin`, `eeprom-sample.bin`, `sample.nsmp4` and a factory program in `eeprom.bin` | Passed with the files built as the research notes describe |
| `nord-plugin` `bridge_off_is_byte_identical_to_the_path_without_it` | Its hash is recorded without `NS4_WAVE_TABLES` | Passed with that variable unset |
| `nord-lle` `fw_values_arm::applying_the_sty_struct_fills_the_parameter_block_the_senders_read` | **Not determined.** The hash of the posted words differs from the pinned one | Still fails |
| `nord-lle` `sample_layer_gate::sy_key_is_driven_once_the_sample_is_bound_and_the_stand_ins_run` | **Not determined.** Host to SY peak ratio 0.069, expected within 10 % under 0.108 | Still fails |

The two open failures were rerun after merging `main` (dev profile at opt-level 2):

| Change to the inputs | `fw_values_arm` STY test | `sample_layer_gate` `sy_key_is_driven...` |
|---|---|---|
| Empty store in `arm/eeprom.bin` | Fails, same hash | Fails, ratio 0.069, gain 0.108 |
| Also `eeprom-sample.bin` built from a blank store | Fails, same hash | Fails, same ratio |
| Also no `boot_log.jsonl` at the folder root | Fails, same hash | Fails, ratio 0.087, gain 0.132 |

[gated-tests-lle-2026-12-29](gated-tests-lle-2026-12-29.md) (PR #2002) ran the gated suite at `55538a84`, found 9 failures, all from fixtures, and reports neither of these two. That suggests a difference in the inputs built here, but it was not verified. They are recorded in `ns4-x6pn`.

## Rust coverage per crate

Product lines, covered / total.

| Crate | Lines | Without data | % | With data | % |
|---|---:|---:|---:|---:|---:|
| `nord-arm` | 9,192 | 8,743 | 95.1 | 8,807 | 95.8 |
| `nord-core` | 52,686 | 49,958 | 94.8 | 51,009 | 96.8 |
| `nord-gui` | 22,367 | 19,889 | 88.9 | 19,899 | 89.0 |
| `nord-lle` | 8,107 | 6,757 | 83.3 | 7,081 | 87.3 |
| `nord-manager` | 1,275 | 1,070 | 83.9 | 1,070 | 83.9 |
| `nord-panel` | 1,752 | 1,663 | 94.9 | 1,663 | 94.9 |
| `nord-plugin` | 8,372 | 7,907 | 94.4 | 7,970 | 95.2 |
| `nord-sharc` | 30,017 | 26,959 | 89.8 | 27,113 | 90.3 |
| `nord-testskip` | 32 | 30 | 93.8 | 30 | 93.8 |
| `nord-tools` | 18,003 | 11,705 | 65.0 | 11,890 | 66.0 |
| `xtask` | 3 | 0 | 0.0 | 0 | 0.0 |
| **Total** | 151,806 | 134,681 | 88.7 | 136,532 | 89.9 |

## Rust coverage per module

Modules over 200 product lines.

| Crate | Module | Lines | % without | % with |
|---|---|---:|---:|---:|
| `nord-arm` | `cpu` | 1,096 | 90.1 | 90.1 |
| `nord-arm` | `machine` | 7,752 | 96.0 | 96.7 |
| `nord-arm` | `mem` | 209 | 100.0 | 100.0 |
| `nord-core` | `bench` | 249 | 79.5 | 79.5 |
| `nord-core` | `bin` | 412 | 51.5 | 51.5 |
| `nord-core` | `cbin` | 5,055 | 96.6 | 96.7 |
| `nord-core` | `dsp_image` | 467 | 95.3 | 96.6 |
| `nord-core` | `engine` | 5,529 | 97.0 | 97.4 |
| `nord-core` | `firmware` | 510 | 88.4 | 89.8 |
| `nord-core` | `fx` | 11,160 | 98.9 | 99.0 |
| `nord-core` | `lle_io` | 400 | 99.2 | 99.2 |
| `nord-core` | `organ` | 9,056 | 88.0 | 97.7 |
| `nord-core` | `os_update` | 232 | 91.8 | 92.2 |
| `nord-core` | `piano` | 4,740 | 96.4 | 97.3 |
| `nord-core` | `render_opts` | 2,702 | 97.9 | 97.9 |
| `nord-core` | `sinc` | 239 | 99.6 | 99.6 |
| `nord-core` | `synth` | 7,468 | 97.4 | 97.9 |
| `nord-gui` | `audio` | 2,714 | 75.6 | 75.6 |
| `nord-gui` | `firmware_panel` | 225 | 92.4 | 92.4 |
| `nord-gui` | `library` | 1,715 | 90.6 | 90.6 |
| `nord-gui` | `main` | 489 | 17.2 | 17.2 |
| `nord-gui` | `modern_ui` | 14,135 | 93.1 | 93.1 |
| `nord-gui` | `panel` | 1,926 | 95.0 | 95.1 |
| `nord-gui` | `update` | 526 | 86.3 | 86.3 |
| `nord-lle` | `arm` | 336 | 80.1 | 93.2 |
| `nord-lle` | `engine` | 240 | 95.0 | 95.0 |
| `nord-lle` | `fw_route` | 853 | 93.2 | 95.9 |
| `nord-lle` | `fx_install_at` | 208 | 64.9 | 79.3 |
| `nord-lle` | `golden` | 2,167 | 81.4 | 86.7 |
| `nord-lle` | `library_flash` | 228 | 87.7 | 87.7 |
| `nord-lle` | `load` | 213 | 77.9 | 89.2 |
| `nord-lle` | `node` | 226 | 76.1 | 77.9 |
| `nord-lle` | `sy_frames` | 258 | 58.9 | 58.9 |
| `nord-manager` | `ui` | 656 | 76.4 | 76.4 |
| `nord-panel` | `inventory` | 925 | 97.6 | 97.6 |
| `nord-panel` | `layout` | 460 | 91.7 | 91.7 |
| `nord-plugin` | `auto_library` | 328 | 91.2 | 91.2 |
| `nord-plugin` | `core_sync` | 248 | 95.2 | 95.2 |
| `nord-plugin` | `editor` | 3,155 | 94.4 | 94.4 |
| `nord-plugin` | `lib` | 226 | 93.8 | 93.8 |
| `nord-plugin` | `lle_bridge` | 543 | 88.0 | 96.3 |
| `nord-plugin` | `params` | 443 | 100.0 | 100.0 |
| `nord-plugin` | `program_hold` | 344 | 96.5 | 96.5 |
| `nord-sharc` | `bin` | 3,814 | 64.9 | 66.1 |
| `nord-sharc` | `core` | 19,413 | 94.9 | 95.2 |
| `nord-sharc` | `runner` | 5,835 | 88.8 | 89.0 |
| `nord-sharc` | `visa` | 734 | 95.8 | 99.3 |
| `nord-tools` | `audio_compare` | 1,192 | 98.6 | 98.6 |
| `nord-tools` | `bin` | 12,057 | 50.4 | 51.7 |
| `nord-tools` | `full_census` | 470 | 95.1 | 95.1 |
| `nord-tools` | `stress` | 344 | 99.7 | 99.7 |
| `nord-tools` | `sweep_flags` | 214 | 100.0 | 100.0 |
| `nord-tools` | `synth_usage` | 564 | 94.5 | 98.9 |

Weakest large files: `nord-sharc/src/bin/sharc_jit_diff.rs` 13 %, `nord-gui/src/main.rs` 17 %, `nord-sharc/src/runner/aot_hot.rs` 23 %, `nord-gui/src/audio/output.rs` 29 %, `nord-core/src/bin/ns4.rs` 51 %, `nord-gui/src/modern_ui/overlays/browser.rs` 83 %.

## Python coverage (`tools/`)

Total: 59,077 / 70,637 (83.6 %) without data, 59,090 / 70,637 (83.7 %) with data, 797 files.

| Group (file prefix) | Files | % (with data) |
|---|---:|---:|
| `fx_*` | 122 | 71.7 |
| `arm_*` | 176 | 91.5 |
| `synth_*` | 123 | 88.2 |
| `organ_*` | 49 | 82.6 |
| `lle_*` | 50 | 76.6 |
| `ns4_*` | 29 | 86.1 |
| `check_*` (CI gates) | 21 | 81.9 |
| `key_*` | 17 | 91.1 |
| `sample_*` | 20 | 78.8 |
| `sharc_*` | 9 | 91.3 |
| `program_*` | 13 | 93.1 |
| `release_*` | 6 | 94.0 |
| `video_*` | 1 | 67.1 |
| `piano_*` | 7 | 80.1 |
| `score_*` | 8 | 94.0 |
| `fw_*` | 7 | 97.1 |

Most missed lines: `fx_model_leslie.py` 0 % (4 of 1,565), `fx_model_rvbmulti.py` 1 %, `video_ref.py` 67 %, `bake_panel_from_html.py` 33 %. These are research tools; users do not run them. Release and gate scripts are 75 to 100 %.

## Weak areas, ranked by user risk

| # | Area | Evidence | What the user sees |
|---:|---|---|---|
| 1 | Held notes across a program change | `synth` 97.9 %, `engine` 97.4 %; no test on `main` combines arpeggiator, held keys, program change and release | A note that does not stop, on stage |
| 2 | Desktop audio and MIDI device layer | `audio/output.rs` 29 %, `io.rs` 29 %, `probe.rs` 11 %, `midi_out.rs` 46 %, `main.rs` 17 %, `nord-plugin/src/midi.rs` 64 % | No sound or no start on their machine |
| 3 | Window fit | `editor` 94.4 %; fit tests check width only | Controls cut off (#1779, open) |
| 4 | Audible effect of panel switches, piano first | `piano` 97.3 %; #1977 passed | A switch that does nothing, notes damped that should ring |
| 5 | Firmware-gated behaviour | 521 Rust tests and part of 51 Python tests do not run in CI | A regression in the default sound merges green |
| 6 | Default sound identity | Exact hashes never verified in CI | Sound changes between releases without notice |
| 7 | Opt-in firmware engine (`nord-lle`, plugin bridge) | `sy_frames` 58.9 %, `node` 76.1 %, `fx_install_at` 78.8 % with data; much lower assurance in CI, where its tests skip | Silence or wrong sound for users who switch it on |
| 8 | Library and sound manager | `nord-manager/ui` 76.4 % (`jobs.rs` 44 %), browser overlay 83 % | A failed or confusing file operation |
| 9 | CLI and tools | `ns4` CLI 51 %, `nord-tools` binaries 52 % | Developers and power users only |

## Missing end-to-end behaviour tests

| Bug | What passes today | Missing test | Bean |
|---|---|---|---|
| Stuck arpeggiator notes after a program change | At `abb9d22e`, `tests_sound_change.rs` has no arpeggiator case; `a_held_note_sustains_through_a_program_change` does not check the release; `tests_arp_scene.rs` covers scenes | Press, change program, release, assert silence, across layers, arpeggiator, pedals, seamless and cut | `ns4-t7wf`; `ns4-stv2` was found in PR #1999, and its fix and three regression tests are in draft PR #2007 (not on `main`) |
| #1977 String Res and undamped keys | `piano/gating.rs` tests which voices String Res selects; `string_resonance_changes_rendered_audio` (`nord-plugin/src/piano_extra_params.rs`) asserts only that the on and off renders differ | An audible floor for that difference; a key above the last damper keeps ringing | `ns4-v4ea`; fix for the keys is draft PR #1998, whose notes say String Res stays inaudible by default |
| #1779 window fit | `editor/fit_tests.rs` (width and gear at 85 % in Tabs), `restore_view_tests.rs` (reopen), `host_editor.rs` (saved size) | Vertical clipping, and a host window smaller than the view. `ux_geometry.rs` uses height 1600 | `ns4-m9hd` |
| Audio device failure | Unit tests of the parts around the device | Fake host: no device, bad rate, stream error, switch | `ns4-q2rk` |

## Exact audio hashes

`crates/nord-core/tests/golden_render.rs` asserts its SHA-256 values only when `NS4_GOLDEN_EXACT` is set. `.github/workflows/ci.yml` does not set it.

| Run at `abb9d22e` | Result |
|---|---|
| `NS4_GOLDEN_EXACT=1 cargo test --release -p nord-core --test golden_render` | 2 / 2 passed |
| The same with `NS4_WAVE_TABLES` set | 2 / 2 passed |
| The same in a debug build, without data | 2 / 2 passed |

The module comment says a debug build gives other FX bits. This run does not show that on Linux x86_64. Bean `ns4-b3ju`.

`crates/nord-plugin/tests/lle_bridge.rs` does check an exact hash in CI (Linux x86_64). It was recorded without `NS4_WAVE_TABLES` and fails when that variable is set. The `lle_golden` digests need local images and a local pin file, so they are never checked in CI.

## Skipped gated tests

Distinct Rust tests that skipped.

| Crate | Without data | With data |
|---|---:|---:|
| `nord-arm` | 22 | 1 |
| `nord-core` | 321 | 2 |
| `nord-gui` | 2 | 0 |
| `nord-lle` | 128 | 62 |
| `nord-manager` | 3 | 0 |
| `nord-plugin` | 4 | 0 |
| `nord-sharc` | 31 | 2 |
| `nord-tools` | 10 | 4 |
| **Total** | **521** | **71** |

The "with data" column is the main run. What still skipped needs inputs that were not built here: piano and octave-sample EEPROM images, `NS4_STORE_TEMPLATE`, flash images, converted core scripts, `.npno` folders, the Salamander SFZ, a golden pin file and a libdsp fixture.

Python skips with data (21): `torch`, `peft` and `transkun` not installed (9), `capstone` not installed (4), CCES not installed (6), `NS4_BOOT_GATE` off (1), a local SHARC listing (1).

[gated-tests-lle-2026-12-29](gated-tests-lle-2026-12-29.md) (PR #2002, merged after this measurement) gets this down to 4 Rust tests with a skipped check, using a different fixture per group of tests (bean `ns4-gx7f`).

CI prints no skip total for Rust. Bean `ns4-x6pn`.

## Failures listed in the 2026-12-28 gated run

`docs/research/gated-tests-run-2026-12-28.md` (draft PR #1990, Windows) lists 15 failures outside the data gates.

| Item | Status on Linux at `abb9d22e` |
|---|---|
| Gallery snapshot `every_component_matches_its_snapshot` | Passed, with and without data |
| 14 Python tests | No Python failure in either run |

PR #2000 (merged into `main` after `abb9d22e`, `tools/` only) fixes the Windows causes. Windows was not run here.

## Implications

- Coverage percentage is a poor release gate here. Behaviour tests per panel control and per player action are what would have caught the recent bugs.
- "CI green" does not include firmware-dependent behaviour.
- `NS4_LLE_DIR` is hard to assemble: several files, from several tools, documented in several research notes. A missing file makes some tests skip and others fail with "No such file or directory". One folder cannot satisfy every test at once (PR #2002, `ns4-gx7f`).

## Follow-ups

| Bean | Topic |
|---|---|
| `ns4-t7wf` | No gated voice after release across a program change |
| `ns4-m9hd` | Window fit: vertical and small host window |
| `ns4-v4ea` | String Res audible, top keys ring |
| `ns4-x6pn` | Gated tests run on a schedule, skips counted |
| `ns4-q2rk` | Audio device open, failure and switch |
| `ns4-b3ju` | Exact audio hashes in CI |

## Appendix: Rust product-line filter

Save as a file and run from the repository root: `python3 <file> <lcov> <out.json>`. It prints covered and total product lines per crate, and writes them per file to `<out.json>`. It finds test code by file name and `#[cfg(test)]` attributes, so it is a heuristic.

```python
"""Aggregate an lcov file (Rust) into product-code line coverage per crate and module."""
import json, re, sys
from collections import defaultdict
from pathlib import Path

ROOT = Path.cwd()
TOK = re.compile(r'//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\.[^\']*|[^\'\\])\'', re.S)

def blank(src):
    return TOK.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)), src)

ATTR = re.compile(r"#\[cfg\((?:test|all\(test[^\]]*)\)\]")

def test_info(path):
    """(line set inside inline cfg(test) items, child files declared under cfg(test))"""
    src = blank(path.read_text(errors="replace"))
    raw = path.read_text(errors="replace")
    lines, children = set(), []
    for m in ATTR.finditer(src):
        i = m.end()
        while True:
            a = re.compile(r"\s*#\[[^\]]*\]").match(src, i)
            if not a: break
            i = a.end()
        brace = src.find("{", i); semi = src.find(";", i)
        if semi != -1 and (brace == -1 or semi < brace):
            d = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)", src[i:])
            if d:
                attr = re.search(r'#\[path\s*=\s*"([^"]+)"\]', raw[m.end():semi])
                children.append((d.group(1), attr.group(1) if attr else None))
            continue
        depth, j = 0, brace
        while j < len(src):
            if src[j] == "{": depth += 1
            elif src[j] == "}":
                depth -= 1
                if depth == 0: break
            j += 1
        lines.update(range(src.count("\n", 0, m.start()) + 1, src.count("\n", 0, j) + 2))
    return lines, children

def test_files():
    out, inline, queue = set(), {}, []
    for f in (ROOT / "crates").rglob("*.rs"):
        inline[f], kids = test_info(f)
        base = f.parent if f.name in ("mod.rs", "lib.rs", "main.rs") else f.parent / f.stem
        for name, p in kids:
            cands = [f.parent / p] if p else [base / f"{name}.rs", base / name / "mod.rs", f.parent / f"{name}.rs"]
            queue += [c.resolve() for c in cands if c.exists()][:1]
        rel = f.relative_to(ROOT).as_posix()
        if "/tests/" in rel or re.search(r"(^|/)(tests?|tests_\w+|\w+_tests?)\.rs$", rel):
            queue.append(f)
    while queue:
        f = queue.pop()
        if f in out: continue
        out.add(f)
        _, kids = test_info(f)
        for name, p in kids:
            queue += [c for c in (f.parent / f.stem / f"{name}.rs", f.parent / f"{name}.rs") if c.exists()][:1]
        if f.name in ("mod.rs", "tests.rs") and f.parent.name.startswith("test"):
            queue += list(f.parent.rglob("*.rs"))
        d = f.parent / f.stem
        if d.is_dir(): queue += list(d.rglob("*.rs"))
    return out, inline

def parse(lcov):
    files, cur = {}, None
    for l in open(lcov):
        if l.startswith("SF:"): cur = files.setdefault(l[3:].strip(), {})
        elif l.startswith("DA:"):
            n, c = l[3:].split(",")[:2]
            cur[int(n)] = max(cur.get(int(n), 0), int(c))
    return files

def main(lcov, out):
    tf, inline = test_files()
    res = {}
    for name, da in parse(lcov).items():
        p = Path(name)
        if not p.is_relative_to(ROOT / "crates") or p in tf or "tests" in p.relative_to(ROOT).parts:
            continue
        skip = inline.get(p, set())
        total = [n for n in da if n not in skip]
        if total:
            res[p.relative_to(ROOT).as_posix()] = [sum(da[n] > 0 for n in total), len(total)]
    json.dump(res, open(out, "w"))
    crates = defaultdict(lambda: [0, 0])
    for f, (c, t) in res.items():
        k = f.split("/")[1]
        crates[k][0] += c; crates[k][1] += t
    for k, (c, t) in sorted(crates.items()):
        print(f"{k:14} {c:7} {t:7} {100*c/t:6.1f}")
    c, t = map(sum, zip(*res.values()))
    print("TOTAL", c, t, round(100 * c / t, 1))

main(*sys.argv[1:3])
```
