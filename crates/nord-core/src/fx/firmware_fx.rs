//! The opt-in switch that routes the engine's FX parameters through the firmware closed forms.

/// Which firmware-derived behaviours a [`super::LayerFxChain`] uses. `Default` is [`Self::DEFAULT`]:
/// only `amp` is on (the one switch verified end to end, D22); [`Self::OFF`] restores the engine
/// paths everywhere.
///
/// Status of each switch (`docs/specs/effects-and-routing.md` s4.0c):
///
/// * `delay_laws`: the delay's send and dry gains follow `kDlyMix` (`fw_map::delay_send`,
///   `delay_dry`; VERIFIED words, EMPIRICAL roles) instead of the engine's `dry + wet * mix`.
///   The feedback law (`v / 127`) equals the engine scale, so only the `0.95` stability clamp
///   remains.
/// * `delay_time`: the free-running delay time follows the firmware law of `kDlyRateClkDiv`
///   (`fw_delay_time`: 14 bit value to `c[0x15]` samples, first echo `c[0x15] + 2` samples
///   later). Both halves VERIFIED (ARM harness, `sharc-fx` oracle). It needs
///   `LayerFxChain::delay_rate_raw` (the preset's 14 bit value, set by `apply_fx_chain`); without
///   it, or in tempo sync, the engine time law is used. The firmware cross-fades two taps for
///   45 ms when the value changes; the engine keeps its own slew.
/// * `reverb_mix`: the reverb send and dry gains follow `kRvbAmt` (`fw_map::reverb_send` / `reverb_dry`,
///   equal power; words VERIFIED on all 128 values, role EMPIRICAL). Only the mix: the engine's
///   reverb network keeps its own taps, decay and damping (the multi-tap routines are not ported).
/// * `reverb`: the Spring reverbs (`kRvbType` 0 and 1, `ReverbModel::Spring` and its variation)
///   run the firmware routine `0x12417E` with the ported core `0x123F61` ([`super::FwReverb`],
///   bit exact against the `sharc-fx` oracle, `tests_fw_rvb_golden.rs`) instead of the engine FDN.
///   The routine does the dry/wet mix itself (`kRvbAmt` words), so `reverb_mix` is not applied on
///   top. **Latency 4 frames** while it runs; the other reverb types keep the engine FDN (their
///   routines are not ported). Default off: see `docs/research/fx-reverb-leslie.md` s10 for the
///   comparison with the video.
/// * `compressor`: the layer compressor is the firmware gain computer ([`super::FwCompressor`])
///   with the `kCmpAmt` words. Algorithm VERIFIED, `kCmpAmt` words VERIFIED, slope and log gain
///   ASSUMED. **Latency 4 frames (83 us at 48 kHz)** on that layer; the stage runs even when
///   `comp_enabled` is false (amount 0, unity) so every layer of the mix keeps the same latency.
///
/// * `amp`: the Twin, Twin II, JC, JC II, Small and Small II amps run the firmware drive stage
///   ([`super::FwAmpDrive`] with the real tables and the words of `kAmpTypeNew`, `kAmpDrive` =
///   `127 * drive / 10`) and then the firmware cabinet (measured impulse response of routine
///   `0x122A1D`, `fw_cabinet`) instead of the engine's `tanh` drive and RBJ cabinet voicing.
///   Words, tables, algorithm and cabinet taps VERIFIED against the oracle (`tests_amp_golden.rs`,
///   `tests_cabinet_golden.rs`); **latency 4 frames** on that layer. The organ unit's tone
///   routines are not modelled. To Rotary, LP24 and HP24 keep the engine path (their type switch
///   sends no drive stage words). Both stages need the OS update file: without it the level
///   matched stand-in runs (`drive_fallback.rs`, D1371).
///
/// * `mod1`: the Mod 1 types A-PAN (`kFx1Type` 0, 1) and TREM (2, 3) run the firmware routines
///   `0x122D93` ([`super::FwAutoPan`]) and `0x122C39` ([`super::FwAllpass`] at mix 0) with the
///   instance words of the FX image and the `kFx1Amt` / `kFx1RateClkDiv` words
///   (`fw_mod1`; `docs/research/fx-mod-types.md`). Routines VERIFIED against the oracle, words
///   VERIFIED, the TREM role EMPIRICAL. The LFO runs at the firmware frame rate (Hz equal), the
///   rate scale is 0.03 .. 5.3 Hz. **Latency 4 frames** on that layer. Free running only
///   (Master Clock sync keeps the engine path); RM, A-WAH, WAH and PUMP keep the engine models.
///
/// * `eq`: the Amp EQ (`kAmpBass`, `kAmpMid`, `kAmpMidFreq`, `kAmpTreble`) runs the ported tone
///   stack `0x1243F4` ([`super::FwToneStack2`]) with the ARM's words (`fw_eq`,
///   `docs/research/fx-eq-words.md`) instead of the engine's three biquads. Routine and words
///   VERIFIED; the joint mid words, the interpolation between captured indices and the
///   organ unit's routine layout are ASSUMED; the recurrence runs at the engine rate (the
///   firmware's is 43,402 Hz, so frequencies are 1.106 times higher at 48 kHz). **Latency 2
///   frames** on that layer. `kCmpResponse` reaches the compressor through
///   `compressor_response` (D362, default since D1314).
/// * `delay_fb_filter` (default since D1152), `delay_ping_pong` (default since D1314a, D486): the `kDlyFbkFilt` all-pass pair
///   and the `kDlyFbkPingPong` send matrix (`docs/research/fx-delay-feedback-words.md`). Words
///   VERIFIED against the ARM, kernels against the `sharc-fx` oracle.
///
/// Not switchable yet, because the audio path needs words or tables that are not decoded: the
/// delay line itself (`FwDelay` / the ring variant `0x120AB5`: ring length, waveshaper and damping
/// words) and the delay feedback effects. The 4-frame tone stack `FwToneStack4` is not wired: the
/// organ unit installs the 2-frame stack (`org-system-load-pno1.script` writes `0x1250CF`, never
/// `0x125172`), which `eq` already runs.
///
/// Check: `delay_laws_match_the_series`, `law_reproduces_the_captured_words`,
/// `reverb_law_is_equal_power_and_hits_the_captured_words`,
/// `e40_port_reproduces_the_oracle_word_for_word`,
/// `matches_the_oracle_golden_vector_over_six_blocks`,
/// `drive_plus_cabinet_matches_the_oracle_chain_on_broadband_input`,
/// `tests::matches_the_firmware_model_over_three_calls`,
/// `two_frame_routine_matches_the_firmware_model`, `the_shelf_laws_give_the_captured_series`,
/// `closed_form_reproduces_the_captured_arm_words`,
/// `ping_pong_matrix_nulls_against_the_oracle_sends`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareFx {
    /// Delay mix law of `kDlyMix`.
    pub delay_laws: bool,
    /// Firmware compressor with the `kCmpAmt` words.
    pub compressor: bool,
    /// Firmware delay time law of `kDlyRateClkDiv` (free-running delay only).
    pub delay_time: bool,
    /// Reverb mix law of `kRvbAmt`.
    pub reverb_mix: bool,
    /// Firmware reverb routine for the Spring types (`kRvbType` 0, 1); other types use the FDN.
    pub reverb: bool,
    /// Firmware Amp drive stage with the `kAmpTypeNew` words (Twin, JC, Small families).
    pub amp: bool,
    /// Opt-in: the synth layers run the synth units' own amp cabinet (routine `0x122B1D` at twice
    /// the DSP frame rate, [`super::fw_synth_cab`]) instead of the organ and piano one; about 6 dB
    /// louder. The words come from the user's OS update file (`NS4_WAVE_TABLES`, D128); without it
    /// the switch changes nothing. Only read with `amp`. EMPIRICAL: recorded oracle run
    /// (`docs/research/fx-synth-cabinet.md`). Not in `FX_PORT_NAMES`, not in `ALL`.
    pub synth_cab: bool,
    /// Firmware A-PAN (Fx1 types 0, 1) and TREM (types 2, 3) with the `kFx1Amt` /
    /// `kFx1RateClkDiv` words.
    pub mod1: bool,
    /// Firmware PUMP (Fx1 types 10, 11, `0x122D2C`), on by default (D134): follows the Master
    /// Clock when the program syncs to it (counter tick plus one cycle per division), free runs
    /// otherwise. `false` (`--legacy-pump`) restores the engine pump model (`fx/mod1_dynamic.rs`).
    /// Not in `FX_PORT_NAMES`: like `amp` it has its own opt-out. Independent of `mod1`.
    pub pump: bool,
    /// Firmware Amp EQ (tone stack `0x1243F4` with the `kAmpTreble` / `kAmpBass` / `kAmpMid` /
    /// `kAmpMidFreq` words) in place of the engine's three biquads.
    pub eq: bool,
    /// Firmware Mod 2 (`kFx2Type` 0 to 11: `PHAS`, `FLANG`, `CHOR`, `VIBE`, `ENS`, `SPIN`) with the
    /// `kFx2Amt` / `kFx2Rate` words. `ENS` runs with ASSUMED circular tap registers (D95).
    pub mod2: bool,
    /// Firmware Amp `LP24` / `HP24` (state variable pair `0x124EFA`, `kAmpMidFreq` / `kAmpMid`
    /// words) in place of the engine's two biquad pairs. On in [`Self::ALL`] and [`Self::PARITY`]
    /// since D325 (owner approval, 2026-12-18; `--legacy-lp24` and `--legacy-fx-ports` turn it
    /// off). Not in [`FX_PORT_NAMES`](super::FX_PORT_NAMES): it has its own opt-out. No hardware
    /// clip confirms it (`docs/research/amp-types-789.md`); routine, words and mappings VERIFIED.
    /// Latency 4 frames on an LP24 / HP24 layer.
    ///
    /// Check: `every_scenario_matches_the_oracle_over_24_calls`,
    /// `rust_block_matches_the_oracle_outputs`.
    pub lp24: bool,
    /// The `lp24` pair of a synth unit runs at `2F` (D1761, `fw_lp24_unit.rs`); off runs it at
    /// `F` as before. `--legacy-lp24-unit-rate`.
    pub lp24_unit_rate: bool,
    /// Default since D187: the compressor context carries the firmware's own gain-law words (SLOPE 0.75
    /// / 1.0, REDUCTION_SCALE 1/96, TABLE1 2^-16, LOG_GAIN 6.0, read from the FX image row and not
    /// written by the ARM or the routine) instead of the ASSUMED ones (`fw_params::CMP_SLOPE`).
    /// Only read with `compressor`. Not in `FX_PORT_NAMES`: it is a refinement of the `compressor`
    /// port, on in `ALL` and `PARITY`; `--legacy-compressor-row` and `--legacy-fx-ports` turn it off.
    pub compressor_row: bool,
    /// The compressor's second detector keeps the threshold the FX image holds (`c[-0x18]` =
    /// 0.0, a peak limiter at 0 dBFS), as the hardware does, instead of the `kCmpAmt` threshold the
    /// port writes there. VERIFIED: the ARM writes only `c[-0x20..=-0x1B]`, the image word is 0.0,
    /// and the port with 0.0 nulls the oracle (`docs/research/fx-compressor-limiter.md`). On by
    /// default since D1314b. Only read with `compressor` and `compressor_row`.
    /// Not in `FX_PORT_NAMES`; in `ALL`.
    ///
    /// Check: `the_limiter_threshold_is_the_image_word`.
    pub compressor_limiter: bool,
    /// Opt-in (D186): the firmware RM / A-WAH / WAH / PUMP stage runs the frames per call of the
    /// layer's unit (`LayerFxChain::mod1_unit_frames`: 2 for the organ and piano units, 4 for the
    /// synth units, the ARM's block count words times two frames) instead of
    /// `LayerFxChain::mod1_rest_frames`. Only read with `mod1`. Not in `FX_PORT_NAMES`, not in `ALL`.
    pub mod1_unit_calls: bool,
    /// On by default since D1314 (`--legacy-eq-unit-calls`, `--legacy-fx-ports` and `--legacy-all`
    /// turn it off): the Amp EQ runs the tone stack routine of the layer's unit, `0x124497` (4 frames per
    /// call) on the synth chains and `0x1243F4` elsewhere (`LayerFxChain::mod1_unit_frames`),
    /// instead of `LayerFxChain::eq_frames`. EMPIRICAL: recorded install rows (`tools/fx_tone_rows.py`). The
    /// words stay the piano's (ASSUMED for the synth units: no synth unit oracle run). Only read
    /// with `eq`. Not in `FX_PORT_NAMES`; on in `ALL` and `PARITY`.
    pub eq_unit_calls: bool,
    /// Default since D1314a (D1179a, `--legacy-eq-word-laws`): the Amp EQ words come from the ARM's
    /// laws (`fw_eq_words`) instead of the 13-point
    /// tables and the product form of mid gain and mid frequency. VERIFIED: the shelf gains against
    /// the captured series. EMPIRICAL (recorded ARM capture, not committed, `tools/fx_eq_law.py`):
    /// the joint mid words. Only read with `eq`. Not in `FX_PORT_NAMES`. In `ALL`.
    pub eq_word_laws: bool,
    /// Opt-in (`--eq-synth-words`): the Amp EQ of the synth layer chains runs the synth unit's
    /// routine and words (`fw_eq_synth`: piano words redesigned for `2 F`) at twice the engine
    /// frame rate. Only read with `eq`. Not in `FX_PORT_NAMES`, not in `ALL`.
    pub eq_synth_words: bool,
    /// On by default since D1588 (`--legacy-compressor-call-rate`, `--legacy-fx-ports` and
    /// `--legacy-all` turn it off): the layer compressor steps once per 2 frames, the chip's one
    /// call per DSP pass, instead of once per 4 (VERIFIED,
    /// `docs/research/fx-compressor-validate.md` s5). The synth chains' compressor then runs at the
    /// frame rate behind the rate converter like the others. Only read with `compressor`. Not in
    /// `FX_PORT_NAMES`; in `ALL`.
    ///
    /// Check: `the_call_lengths_are_two_frames_per_block_of_the_boot_counts`.
    pub compressor_call_rate: bool,
    /// Opt-in diagnostic (D214): the firmware compressor runs ahead of the amp / LP24 stage instead
    /// of after the EQ. **Not firmware behaviour** (D1288: the ARM links it after the amp / EQ,
    /// `docs/research/fx-compressor-validate.md` s2), so not a default candidate. The block-rate gain steps of the gain computer then meet the amp low-pass; after the
    /// amp they leave a broadband floor 15 to 17 dB above the hardware clip A:25 at 5 to 16 kHz
    /// (`docs/research/treble-excess-by-engine.md`). Only read with
    /// `compressor`. Not in `FX_PORT_NAMES`, not in `ALL`.
    pub compressor_first: bool,
    /// Verified Mod 1/2 law refinements across all 128 values and engine sample rates:
    /// SPIN `c[-17] = 0x21d2b` floor + phase/ramp scaling, ENS `c[6], c[7], c[10]` delay scaling,
    /// RM `c[-32]` 128-entry rate table, and A-WAH `c[-20] = (v / 256)^2` closed form.
    /// On in [`Self::ALL`] and [`Self::PARITY`] since D380 (owner approval 2026-12-21; opt-in D314,
    /// guard D367); `--legacy-mod-fx-laws`, `--legacy-fx-ports` and `--legacy-all` turn it off.
    /// Not in `FX_PORT_NAMES`: it has its own opt-out.
    pub mod_fx_laws: bool,
    /// Default since D1314a (D316, D353, D366): the PUMP Master Clock word follows the firmware law end to end: the ARM sends
    /// `R1 = round(bpm * 2^40 / (960 F))` to PNO core 1 `DM(0xB016E)`, the PNO routine adds `R1 / 256` to
    /// a 32 bit word every pass (two frames, `F / 2`), and nothing resets it (free run since the DSP
    /// start; the engine stage no longer restarts the word when the sync turns on or off). Only read
    /// with `pump`. Not in `FX_PORT_NAMES`. In `ALL` since D1314a (`--legacy-pump-clock-law`).
    pub pump_clock_law: bool,
    /// Opt-in: with `pump_clock_law`, a program whose `MasterClockKbdSync` is 2 restarts the clock
    /// word on the first key after all keys were released, as the ARM does (EMPIRICAL: recorded LLE run,
    /// `docs/research/pump-clock-boot-pools.md`). Not in `FX_PORT_NAMES`, not in `ALL`.
    pub pump_clock_kbd_restart: bool,
    /// Not a switch: set with `MasterClock::wide_range` (`Stage4Engine::set_clock_tempo`), so the
    /// synced delay follows the firmware clock estimator past 30..=300 BPM.
    pub wide_tempo: bool,
    /// Default since D1467 (`--legacy-delay-loop-latency`): on the piano unit the delay's feedback uses the taps of one call (two frames) ago,
    /// as `0x1206B0` does, so the repeats follow every `D + 2` frames (VERIFIED on the
    /// oracle-held port, `fw_delay_loop.rs`). Synth and organ units are left alone (not checked).
    /// Not in `FX_PORT_NAMES`; in `ALL`.
    ///
    /// Check: `the_extra_length_is_the_captured_number_of_blocks`.
    pub delay_loop_latency: bool,
    /// Default (`--legacy-delay-loop-latency-units`, `--legacy-fx-ports` and `--legacy-all` opt
    /// out): the same on the synth and organ units ([`super::fw_delay_loop`]): two frames of the
    /// unit's own rate. VERIFIED on the single-routine oracle (`tools/fx_delay_loop_lag.py`) and
    /// on the full LLE (`tools/lle_delay_loop_lag.py`, `docs/research/fx-delay-loop-units.md`).
    /// Not in `FX_PORT_NAMES`; in `ALL`.
    ///
    /// Check: `the_extra_length_is_the_captured_number_of_blocks`.
    pub delay_loop_latency_units: bool,
    /// On by default since D1314 (`--legacy-compressor-response`, `--legacy-fx-ports` and
    /// `--legacy-all` turn it off): `LayerFxChain::comp_fast` (`kCmpResponse`, 0 / 1) writes the
    /// compressor attack pair `c[-0x20]` and release pair `c[-0x1E]` the way the ARM does (word
    /// values of the Q16.16 capture, `fx::fw_map::CMP_RESPONSE_*`). VERIFIED words and bit polarity
    /// (D1288, `docs/research/fx-compressor-validate.md`). Only read with `compressor`. Not in
    /// `FX_PORT_NAMES`; on in `ALL` and `PARITY`.
    ///
    /// Check: `the_response_constants_equal_the_committed_csv_rows`,
    /// `the_response_words_are_the_captured_pairs_and_leave_the_right_words`.
    pub compressor_response: bool,
    /// On by default since D1913 (opt-in D365; `--legacy-chorus-ext40`, `--legacy-fx-ports` and
    /// `--legacy-all` turn it off): the CHOR variation (Mod 2 type 5) runs on 40-bit
    /// extended-precision registers (`fw_chorus5x`), which the firmware has and the f32 port lacks;
    /// null against the live oracle -90 dB (f32) against -150 dB or better
    /// (`docs/research/fx-chor5-ext40.md`). Only read with `mod2`. Not in `FX_PORT_NAMES`.
    ///
    /// Check: `the_ext40_variation_state_equals_the_oracle_and_the_f32_port_does_not`.
    pub chorus_ext40: bool,
    /// The delay line input runs the firmware high-pass / low-pass all-pass pair of `kDlyFbkFilt`
    /// (`fw_delay_fb`, words VERIFIED), in place of the engine's feedback filter. It runs for `Off`
    /// too (5 Hz and 7.5 kHz). On in [`Self::ALL`] and [`Self::PARITY`] (opt-in D485;
    /// `--legacy-delay-fb-filter`, `--legacy-fx-ports` and `--legacy-all` turn it off). Not in
    /// `FX_PORT_NAMES`.
    ///
    /// Check: `closed_form_reproduces_the_captured_arm_words`.
    pub delay_fb_filter: bool,
    /// On by default since D1314 (`--legacy-delay-fb-rate`, `--legacy-fx-ports` and `--legacy-all`
    /// turn it off): the corners of the firmware feedback filter at the sample rate of the delay
    /// unit, an octave above those of `delay_fb_filter` alone (`fw_delay_fb::design_rate`;
    /// VERIFIED words and rates). Only where that filter runs. Not in `FX_PORT_NAMES`; on in `ALL`
    /// and `PARITY`.
    ///
    /// Check: `at_the_unit_rate_the_firmware_words_need_corners_an_octave_up`.
    pub delay_fb_unit_rate: bool,
    /// On by default since D1725 (`--legacy-reverb-call-rate`, `--legacy-fx-ports` and
    /// `--legacy-all` turn it off): the reverb of the synth layers runs as often as the firmware
    /// calls it (`fw_rvb_rate`: the 4-frame routine at `2F`), which halves the tail. Organ and
    /// piano layers and the GLOBAL reverb are unchanged. Not in
    /// `FX_PORT_NAMES`; on in `ALL`.
    pub reverb_call_rate: bool,
    /// Opt-in (`--fx-reverb-piano-routine`): the piano layers' reverb runs the firmware's 2-frame
    /// routine. Not in `FX_PORT_NAMES`, not in `ALL`: closer to the LLE on 61 of 64 programs and
    /// farther on none in residual (`fx-reverb-piano-lle.md`), but four have a secondary gap over
    /// 1 dB larger, so D2026 asks the owner (D2149).
    ///
    /// Check: `tools/lle_reverb_piano.py`.
    pub reverb_piano_routine: bool,
    /// On by default since D2150 (`--legacy-delay-line`, `--legacy-fx-ports` and `--legacy-all`
    /// turn it off): what the firmware routine does to the samples it writes into the delay line
    /// (`fw_delay_line`): the level ratio that makes up for the feedback filter's loss (up to
    /// +3.5 dB) and packed 16-bit float storage. Implies the `delay_fb_filter` all-passes. Not on
    /// an Analog delay unless `delay_analog_fw` is on too. The
    /// engine sample as the FX bus sample is ASSUMED, approved by the owner (D2150). Not in
    /// `FX_PORT_NAMES`; on in `ALL`.
    ///
    /// Check: `tools/lle_delay_line.py`.
    pub delay_line: bool,
    /// Opt-in: the delay stage sees its input in FX bus units (`fw_delay_bus`): `1 / (2 * master *
    /// word behind the delay)` times the engine sample. Only level dependent parts can hear it
    /// (`delay_line`, `delay_analog_fw`). Not in `FX_PORT_NAMES`, not in `ALL`, off by default.
    pub delay_bus_scale: bool,
    /// Opt-in: a Wah in PED mode keeps the position of its Rate knob until the Control Pedal has
    /// moved (manual p.49); off, a load writes the pedal value, 0 with no pedal. Not in
    /// `FX_PORT_NAMES`, not in `ALL`, off by default.
    pub wah_ped_rest: bool,
    /// The pump pedal (CC 87, Triple Pedal or Foot Switch set to Pump) reaches a PED Pump: each
    /// press restarts the firmware routine of a loaded `kFx1Type` 11, and ducks a PED Pump chosen on
    /// the panel. On by default since D1792 (`--legacy-pump-pedal` turns it off).
    ///
    /// VERIFIED: a press (a CC 87 value of 64 or more after one below) increments the restart
    /// counter of a type 11 unit set through the edit buffer (ARM, `tools/arm_pump_ped.py`). The
    /// jack path and the duck of a panel unit (engine model) are ASSUMED.
    /// In `ALL`, not in `FX_PORT_NAMES`.
    pub pump_ped: bool,
    /// `SPACE`, `VIBE`, `ENS` and `CHOR` below are on by default since D1592, `FLAM` since D1993
    /// (`--legacy-delay-fb-<name>`, `--legacy-fx-ports` and `--legacy-all` turn them off).
    /// The delay feedback effect `SPACE` as the stage the firmware installs after the delay,
    /// four all-passes per channel on the whole delay output (`fw_delay_space`), in place of the
    /// engine's effect on the repeats. Not on organ layers. Not in `FX_PORT_NAMES`; in `ALL`.
    pub delay_fb_space: bool,
    /// The delay feedback effect `VIBE` as the stage the firmware installs after the delay,
    /// three swept all-passes per channel on the whole delay output (`fw_delay_vibe`), in place of
    /// the engine's effect on the repeats. Not on organ layers. Not in `FX_PORT_NAMES`; in `ALL`.
    pub delay_fb_vibe: bool,
    /// The delay feedback effect `FLAM` as the firmware stage after the delay, on every chain:
    /// the first channel of the whole delay output comes back 41 ms (variation 83 ms) late
    /// (`fw_delay_flam`), in place of the engine's effect on the repeats. Default
    /// (`--legacy-delay-fb-flam` turns it off); organ layers keep the engine effect. The manual names
    /// 20 and 40 ms on the right channel (OQ92). EMPIRICAL: recorded oracle runs
    /// (`docs/research/fx-delay-flam.md`).
    pub delay_fb_flam: bool,
    /// Opt-in (`--fx-delay-fb-type-words`): the words of the delay that follow `kDlyFbFxType`
    /// (`fw_delay_fb_type`): `ENS`, `CHOR` and the `SPACE` variation narrow the corners of the
    /// `delay_fb_filter` all-passes, and `FLAM` lowers the feedback of the left line. Not in
    /// `FX_PORT_NAMES`, not in `ALL`, off by default.
    ///
    /// VERIFIED: `tools/fx_delay_fb_type_words.py` (ARM harness, OS v1.66).
    pub delay_fb_type_words: bool,
    /// The delay feedback effect `ENS` as the firmware stage after the delay, on every chain: the
    /// whole delay output goes once through the ensemble (`fw_delay_ens`), in place of the
    /// engine's effect on the repeats. No hardware check yet.
    pub delay_fb_ens: bool,
    /// Opt-in: a delay time change in Digital mode cross-fades from the old tap to the new one as
    /// the firmware does (`fw_delay_fade`: 50 ms; the DSP ramps it on the organ units, the PRU on
    /// piano and synth), in place of the engine's jump. Not in `FX_PORT_NAMES`, not in `ALL`, off
    /// by default.
    pub delay_time_fade: bool,
    /// Opt-in (`--fx-delay-analog`): what `kDlyMode` Analog does in the firmware (`fw_delay_analog`), in place of the
    /// engine's `tanh` and 80 ms slew: a soft asymmetric saturation of the line write, a low-pass
    /// on the wet output (cutoff per engine type) and a time glide (75 ms
    /// on the organ units, 94 ms on piano and synth, `fx-delay-pru.md`). Implies the
    /// `delay_fb_filter` all-passes. An analog ping-pong delay then takes the firmware send matrix
    /// (not on organ units). No effect in Digital mode. Not in `FX_PORT_NAMES`, not in `ALL`, off by
    /// default: the shaper's input scale is ASSUMED and the owner has not approved it (D2119).
    ///
    /// Check: `tools/lle_delay_analog.py`.
    pub delay_analog_fw: bool,
    /// Default since D1314a (D486, `--legacy-delay-ping-pong`): a digital `kDlyFbkPingPong` delay uses the firmware send matrix (input to the left
    /// line, left to right at unity, right to left at the feedback; words VERIFIED). Not in
    /// `FX_PORT_NAMES`. The D22 guard scores it slightly worse (D1152, D1314a).
    ///
    /// Check: `ping_pong_matrix_nulls_against_the_oracle_sends`.
    pub delay_ping_pong: bool,
    /// `delay_ping_pong` also on an analog delay and on the organ units. Opt-in, in no preset
    /// (`--fx-delay-ping-pong` sets it): where the drive sits in the crossed analog loop is ASSUMED,
    /// and the organ unit's capture stays straight (D1314a).
    pub delay_ping_pong_analog: bool,
    /// Default since D1314a (D1084, `--legacy-delay-swing`): the engine's tempo synced delay (no `kDlyRateClkDiv` value, so no firmware
    /// time) takes the three swing divisions from the ARM ratio table (`fw_delay_sync`) instead of
    /// the `8/7` placeholders of `DELAY_SYNC_BEATS`. Not in `FX_PORT_NAMES`.
    pub delay_swing: bool,
    /// Opt-in: a layer on amp type 7 `To Rotary` skips the engine tube drive. The firmware type
    /// switch installs no drive stage words for type 7 (EMPIRICAL: recorded ARM observation, D148 / D195, `fw_amp_types`:
    /// `type_for(ToRotary) == None`); the engine drive adds +9.2 dB at drive 0.5 (D356). Whether
    /// the hardware drive knob does anything under type 7 is unconfirmed (ASSUMED). Not in
    /// `FX_PORT_NAMES`, not in `ALL`.
    pub to_rotary_no_drive: bool,
    /// With the amp off, `LP24` or `HP24` (organ layers: `To Rotary` too), the drive is the
    /// firmware routine `0x12500A` after the Amp EQ (`fw_clean_drive`, bit for bit at drive 0)
    /// instead of the engine's `tanh` ahead of it. Latency: one unit block (2 or 4 DSP frames),
    /// plus the converter's with the FX rate match, only while the drive is up.
    ///
    /// On by default since D1208 (owner decision 2026-12-22; `--legacy-clean-drive` restores the
    /// `tanh` drive). The input scale is EMPIRICAL (D1198). On in `ALL` and `PARITY`.
    pub clean_drive: bool,
    /// Default since D1314a (D1140, `--legacy-eq-comp-rate`): the firmware Amp EQ and compressor run once per DSP frame (43,402.34 Hz) behind
    /// their own rate converter, like the amp and reverb stages, so the tone stack's response in
    /// Hz and the compressor's attack and release are the firmware's (`fx/amp_tone.rs`). The
    /// compressor of a synth unit is the exception and stays at the host rate (cadence at `2 F`
    /// not measured). Adds
    /// about 0.8 ms of latency per layer. Needs the FX rate match; only read with `eq`,
    /// `compressor` or `clean_drive`, and the default EQ and compressor
    /// stages always run, so every layer carries that latency. Not in `FX_PORT_NAMES`.
    pub eq_comp_rate: bool,
    /// Default since D1314a (D1155, `--legacy-mod1-rate-morph`): the Morph depth of `kFx1RateClkDiv` reaches the firmware Mod 1 stages, with the
    /// per type fraction law of `fx::mod1_rate_morph` (EMPIRICAL: recorded ARM run). Without it the stages
    /// keep the stored rate word and only the engine models follow the wheel. Only read with
    /// `mod1` or `pump`. Not in `FX_PORT_NAMES`.
    pub mod1_rate_morph: bool,
    /// Default since D1314a (D1165, `--legacy-spring-color`): the firmware Spring reverb (`reverb`,
    /// `kRvbType` 0, 1) runs the output filter words
    /// of `kRvbColor` Dark / Bright (`fw_rvb_words.rs`) instead of Normal for every colour. Not in
    /// `FX_PORT_NAMES`. In `ALL`.
    pub spring_color: bool,
    /// An A-PAN or TREM program with MST CLK follows the Master Clock in its firmware
    /// routine (`fx/mod1_clock.rs`) instead of running free at the stored rate. Without `mod1` the
    /// engine's auto-pan and tremolo take the tempo too.
    /// On by default since D1314b. Not in `FX_PORT_NAMES`; in `ALL`.
    pub mod1_clock: bool,
    /// On by default since D1314 (`--legacy-mod-call-rate`, `--legacy-fx-ports` and `--legacy-all`
    /// turn it off): the A-Pan, Tremolo and Mod 2 routines run one call per 2 frames, the
    /// firmware's rate (VERIFIED, `docs/research/fx-mod-call-rate.md`), in place of one per 4. Their
    /// LFOs and per call smoothers then run twice as fast as before, and the stage latency is 2
    /// frames. Not in `FX_PORT_NAMES`; on in `ALL` and `PARITY`.
    ///
    /// Check: `the_call_lengths_are_two_frames_per_block_of_the_boot_counts`.
    pub mod_call_rate: bool,
    /// Default since D1467 (`--legacy-mod2-fw-rate`): the Mod 2 stages run at the DSP frame rate behind the rate converter, so their
    /// filters and all-passes sit where the firmware puts them (`fx/fw_mod2_rate.rs`). Only read
    /// with `mod2`. Not in `FX_PORT_NAMES`; in `ALL`.
    pub mod2_fw_rate: bool,
    /// The Mod 2 variations that inherit words of their base type run the firmware's own:
    /// type 7 (`VIBE`) silences the delayed copy and leaves the all-pass output flat, type 3
    /// (`FLANG`) is mono (`docs/research/fx-mod2-variations.md`). Only read with `mod2`. On by default since D1314b
    /// (no hardware recording yet). Not in `FX_PORT_NAMES`; in `ALL`.
    pub mod2_variation_words: bool,
    /// Default since D1467 (`--legacy-mod2-unit-words`): the Mod 2 stages of the synth layers run the synth unit's own words at its own
    /// rate, twice the piano unit's (`docs/research/fx-mod2-unit-port.md`). Organ and piano
    /// layers are unchanged. Adds about 0.7 ms to a synth layer while its Mod 2 is on (the rate
    /// converter). Only read with `mod2`. Not in `FX_PORT_NAMES`; in `ALL`. No hardware recording
    /// yet.
    pub mod2_unit_words: bool,
    /// Delay feedback effect `CHOR` as installed by the firmware: the Mod 2 chorus on the whole
    /// delay output (dry included) instead of the engine's effect on the repeats
    /// (`fx/fw_delay_chorus.rs`). No hardware recording yet.
    pub delay_fb_chorus: bool,
    /// Opt-in: the multi-tap reverb (`reverb`, `kRvbType` 2..11) wraps its delay line index as a
    /// SHARC+ does (`ReverbMulti::set_signed_bounds`,
    /// `docs/research/fx-rvbmulti-bounds.md`). Changes the echo pattern audibly. Not in
    /// `FX_PORT_NAMES`, not in `ALL`, off by default.
    pub reverb_sharc_bounds: bool,
    /// The multi-tap reverb (`reverb`, `kRvbType` 2..11) runs the tap list pointer words the
    /// firmware sends (`ReverbMulti::set_ring_words`, `docs/research/fx-rvbmulti-bounds.md`):
    /// much louder and longer than the captured set. On by default (owner approval);
    /// `--legacy-reverb-ring-words`, `--legacy-fx-ports` and `--legacy-all` restore the captured
    /// words. VERIFIED words against an emulated full boot (`lle_golden`); no hardware recording,
    /// and the ARM table `0xC02BB530` is a tap size multiplier, not T60. Not in `FX_PORT_NAMES`.
    ///
    /// Check: `the_port_with_the_firmware_words_reproduces_the_oracle`.
    pub reverb_ring_words: bool,
    /// The program reverb (`reverb`) computes in `f32` instead of the DSP's 40-bit registers: the
    /// same routines, cheaper, and no longer word for word with the DSP (D1775). On by default;
    /// `--legacy-reverb-f32`, `--legacy-fx-ports` and `--legacy-all` restore the 40 bits. Not in
    /// `FX_PORT_NAMES`.
    pub reverb_f32: bool,
}

impl Default for FirmwareFx {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl FirmwareFx {
    /// The engine default: [`Self::ALL`], every firmware FX port including the two reverb ports
    /// since D410 (owner decision 2026-12-21: the native reverb follows the firmware;
    /// `--legacy-reverb` restores the D173 default [`Self::PARITY`], `--legacy-fx-ports` restores
    /// [`Self::PRE_PARITY`], `--legacy-mod2` also turns Mod 2 off). Mod 2 has been on since D163
    /// and the amp earlier; D173 added the delay laws and time, the compressor, Mod 1 and the EQ
    /// after the owner's approval of 2026-11-20 (`docs/research/program-ranking-fx.md` s7).
    pub const DEFAULT: Self = Self::ALL;

    /// The default of D163 to D170: the amp and Mod 2. What `--legacy-fx-ports` restores.
    pub const PRE_PARITY: Self = Self {
        amp: true,
        pump: true,
        mod2: true,
        ..Self::OFF
    };

    /// The default before D163 (`amp` and `pump`), what `--legacy-all` and `--legacy-mod2` restore.
    pub const LEGACY: Self = Self {
        amp: true,
        pump: true,
        ..Self::OFF
    };

    /// Every switch off.
    pub const OFF: Self = Self {
        delay_laws: false,
        compressor: false,
        delay_time: false,
        reverb_mix: false,
        reverb: false,
        amp: false,
        mod1: false,
        pump: false,
        eq: false,
        mod2: false,
        lp24: false,
        lp24_unit_rate: false,
        compressor_row: false,
        compressor_limiter: false,
        mod1_unit_calls: false,
        eq_unit_calls: false,
        eq_word_laws: false,
        eq_synth_words: false,
        compressor_call_rate: false,
        compressor_first: false,
        mod_fx_laws: false,
        pump_clock_law: false,
        pump_clock_kbd_restart: false,
        wide_tempo: false,
        delay_loop_latency: false,
        delay_loop_latency_units: false,
        compressor_response: false,
        chorus_ext40: false,
        delay_fb_filter: false,
        delay_line: false,
        delay_bus_scale: false,
        wah_ped_rest: false,
        pump_ped: false,
        delay_fb_space: false,
        delay_fb_vibe: false,
        delay_fb_flam: false,
        delay_fb_ens: false,
        delay_fb_type_words: false,
        delay_time_fade: false,
        delay_fb_unit_rate: false,
        reverb_call_rate: false,
        reverb_piano_routine: false,
        delay_analog_fw: false,
        delay_ping_pong: false,
        delay_ping_pong_analog: false,
        delay_swing: false,
        to_rotary_no_drive: false,
        clean_drive: false,
        spring_color: false,
        eq_comp_rate: false,
        mod1_rate_morph: false,
        mod1_clock: false,
        mod_call_rate: false,
        mod2_fw_rate: false,
        mod2_variation_words: false,
        mod2_unit_words: false,
        delay_fb_chorus: false,
        reverb_sharc_bounds: false,
        reverb_ring_words: false,
        reverb_f32: false,
        synth_cab: false,
    };

    /// Every firmware port except the two reverb ports: delay laws and time, compressor, Mod 1,
    /// EQ, Mod 2 and the amp. The default from D173 to D356 (reverb flipped by D410); what
    /// `--legacy-reverb` restores (`--firmware-fx-ports parity` names it).
    ///
    /// EMPIRICAL: the set `docs/research/program-ranking-fx.md` found to explain the ranked
    /// distance of the worst 20 programs (mean score 18.14 to 2.19 with this set switched on,
    /// against 0 for `ALL`); the reverb ports are left out because the owner hears the firmware
    /// reverb worse than the engine reverb on A:21 (`docs/research/firmware-flag-audit.md`).
    pub const PARITY: Self = Self {
        reverb_mix: false,
        reverb: false,
        ..Self::ALL
    };

    /// Every switch on.
    pub const ALL: Self = Self {
        delay_laws: true,
        compressor: true,
        delay_time: true,
        reverb_mix: true,
        reverb: true,
        amp: true,
        mod1: true,
        pump: true,
        eq: true,
        mod2: true,
        lp24: true,
        lp24_unit_rate: true,
        compressor_row: true,
        compressor_limiter: true,
        mod1_unit_calls: false,
        eq_unit_calls: true,
        eq_word_laws: true,
        eq_synth_words: false,
        compressor_call_rate: true,
        compressor_first: false,
        mod_fx_laws: true,
        pump_clock_law: true,
        pump_clock_kbd_restart: false,
        wide_tempo: false,
        delay_loop_latency: true,
        delay_loop_latency_units: true,
        compressor_response: true,
        chorus_ext40: true,
        delay_fb_filter: true,
        delay_line: true,
        delay_bus_scale: false,
        wah_ped_rest: false,
        pump_ped: true,
        delay_fb_space: true,
        delay_fb_vibe: true,
        delay_fb_flam: true,
        delay_fb_ens: true,
        delay_fb_type_words: false,
        delay_time_fade: false,
        delay_fb_unit_rate: true,
        reverb_call_rate: true,
        reverb_piano_routine: false,
        delay_analog_fw: false,
        delay_ping_pong: true,
        delay_ping_pong_analog: false,
        delay_swing: true,
        to_rotary_no_drive: false,
        clean_drive: true,
        spring_color: true,
        eq_comp_rate: true,
        mod1_rate_morph: true,
        mod1_clock: true,
        mod_call_rate: true,
        mod2_fw_rate: true,
        mod2_variation_words: true,
        mod2_unit_words: true,
        delay_fb_chorus: true,
        reverb_sharc_bounds: false,
        reverb_ring_words: true,
        reverb_f32: true,
        synth_cab: false,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_pump() -> bool {
        std::hint::black_box(FirmwareFx::ALL).pump
    }

    #[test]
    fn default_is_off_and_all_turns_every_switch_on() {
        assert_eq!(FirmwareFx::default(), FirmwareFx::DEFAULT);
        let d = std::hint::black_box(FirmwareFx::DEFAULT);
        assert!(
            d.amp && d.pump && d.delay_laws && d.compressor,
            "PARITY is the default (D173)"
        );
        assert!(
            !FirmwareFx::OFF.pump && all_pump(),
            "PUMP is on by default (D134)"
        );
        assert!(d.mod2, "the firmware Mod 2 is the default since D163");
        let pre = std::hint::black_box(FirmwareFx::PRE_PARITY);
        assert!(pre.amp && pre.mod2 && !pre.delay_laws && !pre.compressor && !pre.eq && !pre.mod1);
        let legacy = std::hint::black_box(FirmwareFx::LEGACY);
        assert!(!legacy.mod2 && legacy.amp && legacy.pump);
        let all = std::hint::black_box(FirmwareFx::ALL);
        assert!(
            all.delay_laws
                && all.compressor
                && all.delay_time
                && all.reverb_mix
                && all.reverb
                && all.amp
                && all.mod1
                && all.eq
                && all.mod2
        );
        assert!(d.reverb && d.reverb_mix, "the firmware reverb is on (D410)");
        assert!(
            !std::hint::black_box(FirmwareFx::PARITY).reverb,
            "PARITY is the D173 default"
        );
        assert!(
            d.mod1 && all.mod1,
            "the firmware Mod 1 is on by default since D173"
        );
        assert!(all.mod2, "the firmware Mod 2 is part of ALL");
        assert!(
            d.eq && all.eq,
            "the firmware EQ is on by default since D173"
        );
        assert_ne!(all, FirmwareFx::OFF);
    }

    #[test]
    fn parity_is_all_without_the_reverb_ports_and_all_is_the_default() {
        let p = std::hint::black_box(FirmwareFx::PARITY);
        assert!(p.delay_laws && p.delay_time && p.compressor && p.mod1 && p.eq && p.mod2 && p.amp);
        assert!(!p.reverb && !p.reverb_mix);
        assert_eq!(FirmwareFx::ALL, FirmwareFx::DEFAULT, "D410");
        assert_ne!(p, FirmwareFx::DEFAULT);
        assert_ne!(p, FirmwareFx::ALL);
        assert_ne!(p, FirmwareFx::PRE_PARITY);
    }
}
