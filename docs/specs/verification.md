# Verification, CI/CD & Testing Specification

## 1. Scope

Specifies the automated quality gates, unit-test coverage ratchet (`tools/check_tests.py`), deterministic DSP verification tests, and GitHub Actions CI/CD workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`).

---

## 2. Per-File Unit-Test Ratchet (`tools/check_tests.py`)

Every source file in the repository MUST have an accompanying unit test:
- **Rust (`crates/**/src/**/*.rs`):** Every implementation file must contain a `#[test]` module (declaration-only `lib.rs` files with only `pub mod` / `pub use` are exempt).
- **Python (`tools/**/*.py`):** Every tool module must be imported and exercised by a test file in `tools/tests/test_*.py`.
- **Ratchet Baseline (`tools/test-baseline.txt`):** Maintained at **0 uncovered files**. CI fails if any new file is added without unit tests or if a baseline entry becomes stale.

---

## 3. Deterministic DSP & Binary Format Verification

Because CI runners do not require a physical Nord Stage 4 connected via USB or an audio output device, all subsystems are verified deterministically in memory:

1. **Synthetic `CBIN` & Firmware Fixtures:**
   - Unit tests construct valid 868-byte `.ns4p`, 541-byte `.ns4y`, 183-byte `.ns4o`, 195-byte `.ns4n`, 868-byte `.ns4l`, and 124-byte `.ns4t` buffers matching the exact schema versions (`0x0139`, `0x00D0`, `0x00CD`, `0x00CB`, `0x006C`) and test lossless round-trip serialization.
   - Firmware container tests construct multi-segment headers (`SRAM`, `CODE`, `ARM0`, `DSPO`, `DSPS`, `DSPF`) and verify offset/length bounds checking.
2. **Offline Audio Rendering Assertions:**
   - **Organ Engine:** Verifies 91-tonewheel frequency accuracy ($A_4 = 440.0\text{ Hz}$), drawbar harmonic energy scaling, single-trigger percussion decay, and Rotary 122 Doppler modulation finite/bounded output (`!sample.is_nan()`, peak $\le 1.0$).
   - **Synth Engine:** Verifies PolyBLEP DC-zero balance, anti-aliasing step reduction vs naive sawtooth, and ZDF 24 dB Ladder low-pass attenuation of high-frequency harmonics above cutoff.
   - **Piano Engine:** Verifies velocity curve monotonicity (`Heavy < Medium < Light` at $v = 64$) and sympathetic string resonance energy increase when `CC64` sustain pedal is active.
   - **7-Layer Engine & Morphing:** Verifies 4-zone split crossfade continuity (`G_low(k) + G_high(k) == 1.0`), Layer Scene I/II switching, and 3-source Morph matrix additive clamping.

---

## 4. CI/CD Workflows

### 4.1 Continuous Integration (`.github/workflows/ci.yml`)

Triggered on every push to `main`, `v*` tags, `pull_request`, and `workflow_dispatch`:
- **Smart Concurrency:** Cancels superseded runs on PR pushes. Pushes to `main` share one group: a started run is never cancelled, and of the pending ones only the newest stays. `v*` tag runs, manual runs and re-runs are never cancelled. The `main` job selection diffs from the newest ancestor with a successful `main` run.
- **Job `changes`:** decides which jobs and runners a change needs (`tools/ci_changes.py`, D272).
- **Job `rust` (one per runner chosen by `changes`):**
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo test --workspace --all-targets --all-features`
- **Job `bundle`:** `cargo xtask bundle nord-plugin` (CLAP and VST3).
- **Job `python`:**
  - `uv sync --locked`
  - `uv run ruff check tools/`
  - `uv run ruff format --check tools/`
  - `uv run pytest`
  - `tools/check_tests.py`, `tools/check_fw_derived.py`, `tools/check_decisions.py` (on pull requests also with `--pr`), `tools/check_beans.py`, `tools/check_no_vendor_photos.py`
- **Job `licenses`:** `tools/check_licenses.py` (no copyleft crate in the plugin tree, D233).
- **Job `third-party-notices`:** `cargo about generate`.
- **Job `dco` (pull requests):** `tools/check_dco.py`.
- **Job `ci-result`:** green when every job that ran passed; skipped jobs count as passed.

### 4.1a Firmware-gated tests (`.github/workflows/firmware-gated.yml`, [D2036](../decisions/D2036-firmware-gated-tests-run-on-main-with-a-downloaded-update.md))

| Item | Rule |
|---|---|
| Triggers | daily schedule, `workflow_dispatch`; the job runs only on `refs/heads/main` of `ymatrix1/nd-matrix-1`. No pull request trigger |
| Permissions | `contents: read`, no secrets, checkout without persisted credentials |
| Vendor input | OS v1.66 update only, pinned SHA-256, downloaded each run; no factory bank |
| Kept | nothing: no cache, no artifact; files deleted in an `always()` step |
| Log | counts, names of failed tests with the panicking source line, skip counts per source line. Test output is never printed (a failed `assert_eq!` can hold firmware words) |
| Verdict | green when exactly the tests of `NEEDS_BANK` (`tools/gated_ci.py`, factory bank fixtures) fail; they print as failed. Red on any other failure, a crashed test binary, or a listed test that did not fail. The list may only shrink (`ns4-gx7f`) |
| Separate run | `bridge_off_is_byte_identical_to_the_path_without_it` runs without `NS4_WAVE_TABLES`, the condition its hash was recorded under |

### 4.2 Continuous Delivery / Releases (`.github/workflows/release.yml`)

Triggered on version tags (`v*.*.*`) and manual `workflow_dispatch`:
- Builds `ns4`, `nd-matrix-1`, `nd-matrix-1-standalone` and the CLAP/VST3 bundles for Linux (`x86_64-unknown-linux-gnu`, on `ubuntu-22.04`), Windows (`x86_64-pc-windows-msvc`) and macOS (`aarch64-apple-darwin` and `x86_64-apple-darwin`).
- Packages portable archives (`.zip` / `.tar.gz`) and installers (`-setup.exe`, `.pkg`, `.dmg`, `.deb`, `.AppImage`) with `SHA256SUMS.txt`, publishes them to GitHub Releases and verifies the published assets.
