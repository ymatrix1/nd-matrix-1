//! Addresses and constants of the runner modules that are cited from a firmware listing, read back
//! from the unpacked images: a changed constant changes the expected listing text and fails.
//! Local data only (`NS4_LLE_DIR` with `<CHIP>/core<n>_sram.bin`, D20); without it each test prints
//! `SKIPPED` and passes.

use super::audio_bus_node::{LAYER_B_INPUT_OFFSET, LAYER_C_INPUT_OFFSET};
use super::audio_bus_voice::{VOICE_BASE, VOICE_STRIDE};
use super::live_presets::preset_named;
use super::{fx_run, live_bus, live_smp, live_sy, pass, periph_run, sy_service_feed, system};
use crate::core::periph::{epchain, fir_accel, iir_accel, sec, smpflash};
use crate::core::{IVT_BASE, VECTOR_PARCELS};
use crate::visa::{listing_line, parcels_le, tile};

#[track_caller]
fn image(file: &str) -> Option<Vec<u8>> {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR not set (firmware images)");
        return None;
    };
    let path = std::path::Path::new(&dir).join(file);
    let data = std::fs::read(&path).ok();
    if data.is_none() {
        nord_testskip::skip(format_args!("{} missing", path.display()));
    }
    data
}

/// Listing text of the instruction at byte `offset` of a flat image.
fn at(data: &[u8], offset: usize) -> String {
    let (insns, _) = tile(&parcels_le(&data[offset..offset + 6]));
    listing_line(offset, &insns[0])
}

/// The listing at `offset` holds `want` as a whole operand text.
#[track_caller]
fn expect(data: &[u8], offset: usize, want: &str) {
    let line = at(data, offset);
    assert!(line.trim_end().ends_with(want), "{line:?} is not {want:?}");
}

/// Byte offset of a short word address.
fn sw(address: u32) -> usize {
    2 * address as usize
}

#[test]
fn the_sy_image_holds_the_fifo_ring_service_loop_and_page_constants() {
    let Some(d) = image("SY/core1_sram.bin") else {
        return;
    };
    expect(
        &d,
        sw(0x1C_0DA0),
        &format!("B0 = 0x{:x}", live_sy::FIFO_BASE),
    );
    // the index bias of the SY start-up, the same value as the SMP image
    expect(&d, 0x38_1B4E, &format!("R3 = 0x{:x}", live_smp::INDEX_BIAS));
    expect(
        &d,
        sw(sy_service_feed::SERVICE_LOOP_TOP),
        "R0 = DM(0x93e20)",
    );
    expect(
        &d,
        sw(sy_service_feed::CHECKSUM_TEST),
        &format!("R0 = DM(0x{:x})", sy_service_feed::CHECKSUM_GO),
    );
    // the loop's exit on the stop word, and the checksum job's call
    expect(&d, 0x38_10E2, "R0 = DM(0x93df6)");
    expect(&d, 0x38_10EA, "IF EQ JUMP 0x1c08d2");
    expect(&d, 0x38_1198, "IF NE CALL 0x1c09a9");
    expect(
        &d,
        sw(0x1C_0C46),
        &format!("I0 = 0x{:x}", epchain::PAGE_TABLE),
    );
    expect(
        &d,
        sw(0x1C_0C4C),
        &format!("R3 = 0x{:x}", epchain::PAGE_HEADER),
    );
    expect(
        &d,
        sw(0x1C_0C52),
        &format!("R3 = 0x{:x}", epchain::PAGE_DATA),
    );
}

#[test]
fn the_sy_unpacker_addresses_the_staging_buffer_of_a_record() {
    let Some(d) = image("SY/core1_sram.bin") else {
        return;
    };
    // the unpacker holds `I3 = record + 0x26`
    let field = i64::from(live_sy::STAGING_FIELD) - 0x26;
    expect(&d, sw(0x1C_1228), &format!("R0 = DM({field}, I3)"));
    expect(
        &d,
        sw(0x1C_11AF),
        &format!("L1 = 0x{:x}", live_sy::STAGING_WORDS),
    );
}

#[test]
fn the_smp_image_holds_the_fifo_index_bias_and_cap() {
    let Some(d) = image("SMP/core1_sram.bin") else {
        return;
    };
    expect(&d, 0x38_2786, &format!("B0 = 0x{:x}", live_smp::FIFO_BASE));
    expect(&d, 0x38_2794, &format!("R3 = 0x{:x}", live_smp::INDEX_BIAS));
    expect(
        &d,
        sw(0x1C_05C9),
        &format!("R1 = DM(0x{:x})", live_smp::FIFO_CAP),
    );
}

#[test]
fn the_smp_page_routine_uses_the_bank_windows_and_directory_of_the_flash_model() {
    let Some(d) = image("SMP/core1_sram.bin") else {
        return;
    };
    // mono routine at 0x3818C2, stereo routine behind it: the same latch and bank sequence
    for (dir, stride, pages, shift) in [
        (0x38_18DE, 0x38_18F4, 127, 0),
        (0x38_19C4, 0x38_19DA, 63, 1),
    ] {
        let words = smpflash::GROUP_WORDS / (pages + 1);
        expect(&d, dir, &format!("I0 = 0x{:x}", smpflash::DIR_BASE));
        expect(&d, stride, &format!("R4 = 0x{words:x}"));
        assert_eq!(words, [0x1FF, 0x3FE][shift]);
    }
    for latch in [0x38_1904, 0x38_19EA] {
        expect(&d, latch, &format!("R0 = 0x{:x}", smpflash::BANK_WORDS - 1));
        expect(&d, latch + 8, &format!("R0 = 0x{:x}", smpflash::BANK1));
        expect(&d, latch + 18, &format!("R0 = 0x{:x}", smpflash::BANK2));
    }
    // the refill chain's data bank
    expect(&d, 0x38_1AA4, &format!("R0 = 0x{:x}", smpflash::BANK3));
}

#[test]
fn the_fx_images_hold_the_peer_hand_over_and_the_layer_sums() {
    let (Some(c1), Some(c2)) = (image("FX/core1_sram.bin"), image("FX/core2_sram.bin")) else {
        return;
    };
    expect(&c2, 0x24_256A, &format!("R1 = 0x{:x}", fx_run::PING_VALUE));
    expect(
        &c2,
        0x24_25CC,
        &format!("R1 = DM(0x{:x})", fx_run::SELF_COUNTER),
    );
    expect(
        &c2,
        0x24_25D4,
        &format!("R0 = DM(0x{:x})", fx_run::PEER_COUNTER),
    );
    for (modify, sum, offset) in [
        (0x24_2B0C, 0x24_2B14, LAYER_B_INPUT_OFFSET),
        (0x24_2C8C, 0x24_2C94, LAYER_C_INPUT_OFFSET),
    ] {
        expect(&c1, modify, &format!("M4 = 0x{offset:x}"));
        let bus = if offset == LAYER_B_INPUT_OFFSET {
            0xC0460
        } else {
            0xC0468
        };
        expect(&c1, sum, &format!("I5 = 0x{bus:x}"));
    }
}

#[test]
fn the_fx_core2_hand_over_waits_for_the_peer_count() {
    let Some(d) = image("FX/core2_sram.bin") else {
        return;
    };
    let mask = format!("R2 = 0x{:x}", fx_run::CORE1_PERIOD - 1);
    for (at, text) in [
        (0x24_25C8, mask.as_str()),
        (0x24_25D2, "R1 = R1 - 1"),
        (0x24_25DA, "R3 = R0 AND R2"),
        (0x24_25DE, "COMP(R1, R3)"),
        // back to the read of the peer counter
        (0x24_25E0, "IF NE JUMP 0x1212ea"),
        (0x24_25EC, "R0 = R0 AND R2"),
        // skips the pointer rebase
        (0x24_25EE, "IF NE JUMP 0x121338"),
    ] {
        expect(&d, at, text);
    }
    expect(
        &d,
        0x24_25E6,
        &format!("DM(0x{:x}) = R0", fx_run::SELF_COUNTER),
    );
}

#[test]
fn the_tone_images_hold_the_output_pointer_and_voice_record_words() {
    let (Some(pno), Some(org)) = (image("PNO/core1_sram.bin"), image("ORG/core1_sram.bin")) else {
        return;
    };
    let has = |d: &[u8], text: &str| {
        (0x24_2000..0x25_0000)
            .step_by(2)
            .any(|o| at(d, o).trim_end().ends_with(text))
    };
    assert!(
        has(&pno, &format!("DM(0x{:x})", system::PNO_PING_PONG.0))
            || has(&pno, &format!("DM(0x{:x}) = R0", system::PNO_PING_PONG.0))
    );
    // the start-up stores the six set pointers in consecutive words
    for (k, at) in [
        0x24_21FA, 0x24_2206, 0x24_2214, 0x24_2220, 0x24_222E, 0x24_223A,
    ]
    .into_iter()
    .enumerate()
    {
        let word = periph_run::OUT_POINTERS + k as u32;
        expect(&pno, at, &format!("DM(0x{word:x}) = R0"));
    }
    let record = VOICE_BASE + 13;
    expect(&org, 0x24_F53E, &format!("I2 = 0x{record:x}"));
    expect(
        &org,
        0x24_F560,
        &format!("I2 = 0x{:x}", record + VOICE_STRIDE),
    );
    // the P4I vector (ISA words, low parcel first) reads the SEC source id register
    let csid = pass::SEC_CSID;
    let word = [
        (csid as u16).to_le_bytes(),
        ((csid >> 16) as u16).to_le_bytes(),
    ]
    .concat();
    assert!(org[0x24_0000..0x24_0600].windows(4).any(|w| w == word));
}

#[test]
fn every_reset_vector_jumps_to_the_preset_entry() {
    for (file, name) in [
        ("ORG/core1_sram.bin", "org1"),
        ("ORG/core2_sram.bin", "org"),
        ("PNO/core1_sram.bin", "pno"),
        ("PNO/core2_sram.bin", "org"),
        ("FX/core1_sram.bin", "fx1"),
        ("FX/core2_sram.bin", "fx2"),
        ("SY/core1_sram.bin", "sy"),
        ("SMP/core1_sram.bin", "smp"),
    ] {
        let Some(d) = image(file) else {
            continue;
        };
        // second 48-bit word of vector 1, ISA mode (least significant parcel first):
        // `JUMP addr32` is target low, target high, 0x063E
        let offset = sw(IVT_BASE + VECTOR_PARCELS + 3);
        let entry = preset_named(name).unwrap().entry;
        let want = [entry as u16, (entry >> 16) as u16, 0x063E];
        assert_eq!(parcels_le(&d[offset..offset + 6]), want, "{file}");
    }
}

#[test]
fn every_poll_loop_reads_its_mailbox_and_jumps_back() {
    for (file, name) in [
        ("ORG/core1_sram.bin", "org1"),
        ("ORG/core2_sram.bin", "org"),
        ("PNO/core1_sram.bin", "pno"),
        ("FX/core1_sram.bin", "fx1"),
        ("FX/core2_sram.bin", "fx2"),
    ] {
        let Some(d) = image(file) else {
            continue;
        };
        let p = preset_named(name).unwrap();
        let near: Vec<String> = (sw(p.idle_pc) - 8..sw(p.idle_pc) + 20)
            .step_by(2)
            .map(|o| at(&d, o))
            .collect();
        let read = format!("R0 = DM(0x{:x})", p.trigger);
        assert!(
            near.iter().any(|l| l.trim_end().ends_with(&read)),
            "{file}: {near:?}"
        );
        // the loop top is the poll address or up to four short words before it
        let back = |l: &String| {
            (p.idle_pc - 4..=p.idle_pc)
                .any(|t| l.trim_end().ends_with(&format!("IF EQ JUMP 0x{t:x}")))
        };
        assert!(near.iter().any(back), "{file}: {near:?}");
    }
}

#[test]
fn the_sy_start_up_stores_the_default_frame_buffer_pointer() {
    let Some(d) = image("SY/core1_sram.bin") else {
        return;
    };
    expect(
        &d,
        0x38_0B2C,
        &format!("R0 = 0x{:x}", live_sy::FRAME_DEFAULT),
    );
    expect(
        &d,
        0x38_0B3A,
        &format!("DM(0x{:x}) = R0", live_sy::FRAME_POINTER),
    );
}

#[test]
fn the_smp_post_stage_converts_the_bus_word_by_the_tap_scale() {
    let Some(d) = image("SMP/core1_sram.bin") else {
        return;
    };
    // `BUS_SCALE` is 2^n with n the shift of the firmware's `FLOAT R0 BY R11`
    let shift = live_bus::BUS_SCALE.log2() as i32;
    assert_eq!(live_bus::BUS_SCALE, 2f32.powi(shift));
    expect(&d, sw(0x1C_0920), &format!("R11 = 0x{:x}", shift as u32));
    expect(&d, sw(0x1C_0940), "F0 = FLOAT R0 BY R11");
}

#[test]
fn the_sy_image_arms_external_port_channel_zero_at_the_modelled_registers() {
    let Some(d) = image("SY/core1_sram.bin") else {
        return;
    };
    expect(
        &d,
        sw(0x1C_0955),
        &format!("DM(0x{:x}) = R0", epchain::CPEP0),
    );
    expect(
        &d,
        sw(0x1C_0958),
        &format!("USTAT1 = DM(0x{:x})", epchain::DMAC0),
    );
    expect(&d, sw(0x1C_095B), "BIT SET USTAT1 0x125");
    expect(
        &d,
        sw(0x1C_095E),
        &format!("DM(0x{:x}) = USTAT1", epchain::DMAC0),
    );
}

#[test]
fn the_smp_image_programs_the_iir_accelerator_at_the_modelled_registers() {
    let Some(d) = image("SMP/core1_sram.bin") else {
        return;
    };
    expect(
        &d,
        sw(0x1C_11EF),
        &format!("DM(0x{:x}) = R0", iir_accel::CHNPTR),
    );
    expect(
        &d,
        sw(0x1C_11F2),
        &format!("USTAT3 = DM(0x{:x})", iir_accel::CTL1),
    );
}

#[test]
fn smp_tcb_ring_executes_deemphasis_and_identifies_hrm_order() {
    use crate::core::periph::Bus;
    let Some(d) = image("SMP/core1_sram.bin") else {
        return;
    };
    let mut mem: Vec<u32> = d
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect();
    struct FlatBus<'a>(&'a mut [u32]);
    impl Bus for FlatBus<'_> {
        fn read32(&mut self, a: u32) -> u32 {
            self.0.get(a as usize).copied().unwrap_or(0)
        }
        fn write32(&mut self, a: u32, v: u32) {
            if let Some(slot) = self.0.get_mut(a as usize) {
                *slot = v;
            }
        }
    }
    // Check all 8 descriptors of the SMP ring (0xB2313, stride 13).
    for ch in 0..8u32 {
        let b = (0xB_2313 + ch * 13) as usize;
        assert_eq!(mem[b + 1], 0x2A, "ch {ch} CCIIR");
        assert_eq!(mem[b + 2], 1, "ch {ch} CMIIR");
        assert_eq!(mem[b + 3], 0xB_2073 + 0x54 * ch, "ch {ch} CIIIR");
        assert_eq!(mem[b + 4], 0xB_2053 + ch, "ch {ch} OBIIR");
        assert_eq!(mem[b + 8], 0xB_2033 + ch, "ch {ch} IBIIR");
        assert_eq!(mem[b + 12], 0xB, "ch {ch} IIRCTL2 (12 biquads, window 1)");
    }
    // Row 1 on left (0xB2073), Row 2 on right (0xB20C7): [b0, 0, -a1, 0, -0].
    let rows: [[u32; 5]; 2] = [
        [0x3EBA_CD9F, 0, 0x3F22_9931, 0, 0x8000_0000],
        [0x3E86_CB53, 0, 0x3F3C_9A56, 0, 0x8000_0000],
    ];
    for (ch, row) in rows.iter().enumerate() {
        let at = (0xB_2073 + 0x54 * ch as u32) as usize;
        for (k, &w) in row.iter().enumerate() {
            mem[at + k] = w;
        }
    }
    let mut bus = FlatBus(&mut mem);
    let mut accel = iir_accel::IirAccel::default();
    accel.write(iir_accel::CHNPTR, 0x3_231F, &mut bus);
    let go = 0x10F; // 8 channels, EN, DMAEN (matches SMP boot PC 0x1C11F2..F8)
    let mut out = [[0.0f32; 16]; 2];
    for n in 0..16 {
        let x = if n == 0 { 1.0f32 } else { 0.0 };
        bus.write32(0xB_2033, x.to_bits());
        bus.write32(0xB_2034, x.to_bits());
        accel.write(iir_accel::CTL1, go & !0x100, &mut bus);
        accel.write(iir_accel::CTL1, go, &mut bus);
        out[0][n] = f32::from_bits(bus.read32(0xB_2053));
        out[1][n] = f32::from_bits(bus.read32(0xB_2054));
    }
    for (ch, row) in rows.iter().enumerate() {
        let (b0, a1) = (f32::from_bits(row[0]), f32::from_bits(row[2]));
        let mut y_prev = 0.0f32;
        for (n, &got) in out[ch].iter().enumerate() {
            let want = if n == 0 { b0 } else { a1 * y_prev };
            assert!(
                (got - want).abs() < 1e-6,
                "row {} n {n}: got {got} want {want}",
                ch + 1,
            );
            y_prev = want;
        }
        // Negative feedback sign would fail immediately at n=1.
        assert!(
            (out[ch][1] - (-a1 * b0)).abs() > 0.1,
            "row {} sign check failed",
            ch + 1
        );
    }
}

#[test]
fn the_pno_image_programs_the_fir_accelerator_at_the_modelled_registers() {
    let Some(d) = image("PNO/core1_sram.bin") else {
        return;
    };
    expect(
        &d,
        sw(0x12_105E),
        &format!("DM(0x{:x}) = R0", fir_accel::CHNPTR),
    );
    // every 8th pass: stop (DMA off), rebase the pointers out of the DMA view, restart
    expect(&d, sw(0x12_1138), "USTAT1 = 0x7");
    expect(
        &d,
        sw(0x12_113A),
        &format!("DM(0x{:x}) = USTAT1", fir_accel::CTL1),
    );
    expect(
        &d,
        sw(0x12_1143),
        &format!("R8 = 0x{:x}", fir_accel::DMA_BASE),
    );
    expect(&d, sw(0x12_1161), "USTAT1 = 0x107");
}

#[test]
fn each_core1_image_stores_to_one_sec_source_register() {
    // `SB[n].SCTL` is at `SCTL0 + 8 n`; the block ends with the SEC window
    let block = sec::BASE + sec::SCTL0;
    for (file, store, source) in [
        ("FX/core1_sram.bin", 0x24_5E54, 94),
        ("PNO/core1_sram.bin", 0x24_66F4, 94),
        ("ORG/core1_sram.bin", 0x25_1724, 90),
    ] {
        let Some(d) = image(file) else {
            continue;
        };
        let want = format!("DM(0x{:x}) = USTAT1", block + 8 * source);
        expect(&d, store, &want);
        // every direct store into the block, over the core 1 code region
        let (insns, _) = tile(&parcels_le(&d[0x24_0000..0x26_0000]));
        let stores: Vec<String> = insns
            .iter()
            .map(|i| listing_line(0x24_0000, i))
            .filter(|l| {
                l.split_once("DM(0x")
                    .and_then(|(_, rest)| rest.split_once(") ="))
                    .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok())
                    .is_some_and(|a| (block..sec::BASE + sec::SIZE).contains(&a))
            })
            .collect();
        assert_eq!(stores.len(), 1, "{file}: {stores:?}");
        assert!(stores[0].trim_end().ends_with(&want), "{file}: {stores:?}");
    }
}
