# What is still off by default

- **Checked:** 2026-12-28, `main` at `af372a52`.
- **Sources:** `FirmwareOptions::default()` (`crates/nord-core/src/render_opts.rs`) and `FirmwareFx::ALL` (`fx/firmware_fx.rs`), read for the off state; the notes and decisions named in the rows. Evidence and measurements are carried from [opt-in-default-audit](opt-in-default-audit.md) and the later decisions; **nothing was rendered or timed again**.
- **Question:** for each option that is off by default: what does it change audibly, what is the evidence, what was measured, what blocks it, and what should happen?

"Owner" rows need a listening decision or a veto lifted. "Guard" is the D22 17-clip and 26-segment comparison with hardware recordings (lower is better).

## 1. Flip now

**None.** No switch that is still off is validated against the firmware or the LLE, free of `ASSUMED` or `EMPIRICAL` parts and without a recorded blocker.

## 2. Needs the owner's ear or approval

| Switch | Audible change | Evidence | Measured | Blocker |
|---|---|---|---|---|
| `--synth-fw-shape` | SHAPE saw shaped instead of plain saw | firmware stage; level and rate open | 5 programs; `Leaky Stabs II` 6 dB further from the LLE | D1987; cause to trace (`ns4-sawl`) |
| `--firmware-piano-release-time`, `--firmware-piano-shaped-release`, `--firmware-piano-half-pedal`, `--piano-unison-fw` | piano tails, half pedal, unison | firmware, partly assumed | LLE: shaped release 7 tails closer, 10 further | no hardware check (D1484) |
| `--firmware-piano-timbre` | Soft, Mid, Bright voicing | partly assumed | no hardware clip | D223: needs a clip of each |
| `--firmware-piano-deemphasis` | piano top end | firmware | 280 programs change | D1547: audio check and approval |
| `--fx-reverb-piano-routine` | reverb on pianos | algorithm verified | no piano render confirms the sound | D1725 |
| `--synth-osc-stage-rate` | oscillator aliasing | `EMPIRICAL` | not judged | owner to judge aliasing |
| `--piano-type-gating` | String Res and Soft Release only on the pianos that have them | manual | no guard run; 34 of 384 change, max 0.00 dB | D1131 pending |
| `--program-performance`, `--pedal-follows-panel`, `--firmware-sustain-hold` | pitch stick, bend, pedal behaviour | unverified or assumed | no clip change; 384 sweep without pedals: 0. `--firmware-sustain-hold` in a pedal sweep: half pedal and sostenuto change 272 programs, up to 22 dB | `ASSUMED` parts |
| `--piano-fx1-front` | piano insert effects driven about 9 dB harder | recording (relayed, not re-run); LLE: [wah-input-level](wah-input-level.md) | guard: one segment worse (3.67 to 4.14), none better | D1621; draft #1946 closed on the owner's call (2026-12-29): stays opt-in |
| `--piano-slew-fw`, `--piano-smp-ring`, `--salamander-pedal-noise`, `--synth-filter-law` | various | firmware or assumed | owner heard and rejected (`--synth-fw-cutoff` left this row on 2027-01-01, [D9999](../decisions/D9999-synth-fw-cutoff-default.md)) | owner veto; reopen only on request |

## 3. Needs work

| Switch | Audible change | Evidence | Measured | Blocker |
|---|---|---|---|---|
| `--fx-delay-loop-latency-units` | delay time by the routine lag | oracle + full LLE (`tools/lle_delay_loop_lag.py`) | guard flat; 98 programs, RMS up to 0.099 dB | **Flipped to default** (`--legacy-delay-loop-latency-units` opts out) |
| `--synth-octave-limit` | keys outside a zone's range | per-zone rule verified | not measured | synth port incomplete |
| `--synth-voice-channels` | strip arrangement per voice | firmware | LLE: 8 better, 3 worse (D1871, guard not run there). Guard in the audit run: worse (clips 3.435 to 3.490) | trace the worse clips |
| `--program-fx-global` | GLOBAL compressor, delay, reverb | stored flag; native path not matched | 35 of 45 programs move, up to +3.66 dB | D1983: match the LLE first |
| `--synth-fw-env-law`, `--synth-fw-adr-law`, `--synth-fw-filter`, `--synth-filter-gain`, `--synth-noise-row-oracle` | envelope and filter level and colour | oracle, partly fitted | guard worse | D1743: clip inputs unobserved |
| `--synth-p <variant>`, `--measured-laws`, `--synth-oracle` | filter P rows | `EMPIRICAL` | oracle rows close 6 large census gaps | ARM values of the rows ([census-gap-causes](census-gap-causes.md)) |
| `--synth-fm-phases`, `--synth-filter-2f`, `--synth-ladder-oversample`, `--synth-unison-sync`, `--synth-drive-filter-off`, `--synth-layer-pan`, `--synth-fw-rare-waves` | phase, filter, pan, level | assumed inputs | mixed or none | `ASSUMED` parts (D1595, D1731) |
| `--sample-unison-fw`, `--sample-octave-slots-fw`, `--sample-string-release`, `--zone-transposed-key` | sample layers | firmware, partly assumed | not heard | D1769, D1838, OQ80 |
| `--firmware-piano-resonance-voices`, `--firmware-piano-string-res`, `--firmware-piano-string-res-gate`, `--firmware-piano-soft-release` | resonance and release | mostly assumed | no A/B; the gate removes resonators on 52 layers | D1579, D1262 |
| `--farfisa-processor`, `--farfisa-vibrato`, `--pipe-vibrato`, `--tone-source farfisa` | Farfisa and Pipe organ | partly verified | no Farfisa clip | `ASSUMED` parts (D1458, D1489) |
| `--b3-processor`, `--b3-processor-fast`, `--b3-voice-alloc`, `--b3-scanner`, `--b3-bass-processor`, `--b3-bass-exact`, `--b3-bass-leak` | B3 and Bass | firmware, partly assumed | guard or LLE worse; over the CPU budget | D1314b, D1489; CPU work is another session's |
| `--leslie firmware`, `--leslie-bus`, `--leslie-drive`, `--leslie-ring` | rotary speaker | mapping not verified | guard or LLE worse; CPU | D1308, D1314a |
| `--rotary-drive`, `--rotary-cabinet` | rotary colour | `EMPIRICAL` | guard not clean for drive (B3 clip level +3.8 to -9.3 dB); 11 and 20 of 384 change, up to 6.9 dB | D1082 |
| `--fx-delay-line`, `--fx-delay-analog`, `--fx-delay-bus-scale`, `--fx-delay-fb-flam`, `--fx-delay-ping-pong` (organ, engine Analog), `--fx-delay-time-fade` | delay level and tone | partly assumed | not guarded clean | `ASSUMED` mappings (D1314a, D1592) |
| `--fx-synth-cab`, `--fx-to-rotary-bypass`, `--fx-wah-ped-rest`, `--mod1-unit-calls`, `--pump-clock-kbd-restart`, `--eq-synth-words`, `--fx-defaults-firmware` | cabinet, rotary send, pedal and clock cases, EQ | assumed | no guard run; EQ words 274 programs (0.15 dB), Mod 1 9 (0.97 dB), cabinet 7 (5.87 dB), clock 1, others 0 | `ASSUMED` paths (OQ34) |
| `--firmware-bend-law`, `--firmware-swell-law`, `--firmware-velocity-curves`, `--firmware-master-stage`, `--firmware-master-compressor`, `--firmware-piano-bus`, `--organ-drawbar-morph`, `--firmware-appendix-cc` | controllers, master bus, morphs | assumed mapping or position | no guard run; master stage and compressor change all 384 (under 0.4 dB), bend, swell, velocity curves and piano bus change 0 in a sweep without controllers; drawbar morph and Appendix CC not measured | D1081, D1877, D1919 |

## 4. Never (as a default)

| Switch | Why |
|---|---|
| `--tone-source legacy`, `vox`, `b3wheels`, `firmware`; `--organ-level firmware` | fallbacks or overrides, not hardware behaviour, or superseded (D1486) |
| `--firmware-piano-dyn-comp` | contradicts the default ARM law (D1594); remove |
| `--firmware-synth-restrike`, `--firmware-piano-chain`, `--firmware-piano-extra-mute`, `--synth-fm-unison`, `--synth-lfo-clock`, `--filter-engine firmware`, `--fx-reverb-sharc-bounds` | already effective or inert on the default path; retire or merge |
| `--fx-idle-skip` | not bit exact (D161) |
| `--fx-compressor-first`, `--fx-defaults-reset-firmware`, `--fx-defaults-reset7-firmware` | diagnostics; the resets discard saved FX settings |
| `--leslie-gain-db`, `--synth-shape`, `--synth-super-lp24`, `--synth-unison-gain` | user or tuning values, not switches |

## 5. Outside the render switches

| Option | Recommendation |
|---|---|
| Follow an external MIDI clock; arpeggiator to Extern (D1573) | needs owner |
| Preset and Live Program Change (D1879); `--extern-octave-shift` (D1929) | needs validation: manual only |
| UI styles (D1916) | needs owner pick |

On with an OS update file and off without it, so not listed above: the B3 wheel law and key weights, Pipe2 wave, scanner only, sample voice EQ, pipe steps, the synth wave bank and stage unison (D128: the tables are the user's file). LLE settings are excluded.

## Implications

- Since the audit, `--chorus-ext40` (D1913) and the piano key-up (D1912) became defaults.
- `--synth-settled-rates` is **on** on `main`; draft #1949 proposes turning it off, pending the owner.

## Follow-ups

1. LLE check for `--fx-delay-loop-latency-units`.
2. Retire the inert switches of section 4.
