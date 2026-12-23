//! Wiring of the two organ chain operand switches (`--firmware-pipe-velocity`,
//! `--firmware-b3-chain-swell`, `docs/research/organ-pipe-b3-chain.md`): flag, summary and both
//! organ layers. The switches themselves live in `render_opts.rs` and `organ/output_level.rs`.

#[cfg(test)]
mod tests {
    use crate::engine::Stage4Engine;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn each_flag_reaches_both_organ_layers_and_is_off_by_default() {
        let d = FirmwareOptions::default();
        assert!(!d.pipe_velocity && !d.b3_chain_swell);
        for (flag, name, pipe, b3) in [
            ("--firmware-pipe-velocity", "pipe-velocity", true, false),
            ("--firmware-b3-chain-swell", "b3-chain-swell", false, true),
        ] {
            let o = FirmwareOptions::from_args(&[flag.to_string()]).unwrap();
            assert_eq!((o.pipe_velocity, o.b3_chain_swell), (pipe, b3), "{flag}");
            assert!(o.summary().contains(name), "{}", o.summary());
            let read = |e: &Stage4Engine| {
                [&e.organ_a, &e.organ_b]
                    .map(|l| (l.firmware_pipe_velocity, l.firmware_b3_chain_swell))
            };
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(read(&e), [(pipe, b3); 2], "{flag}");
            d.apply_exact(&mut e);
            assert_eq!(read(&e), [(false, false); 2], "{flag}");
            o.apply_exact(&mut e);
            assert_eq!(read(&e), [(pipe, b3); 2], "{flag}");
        }
    }
}
