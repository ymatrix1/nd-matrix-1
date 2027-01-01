//! Nord Piano Library (`.npno`) Binary Parser and `CNSP` Paged Fixed-LPC Decoder.
//!
//! Spec: `docs/specs/cbin-and-presets.md` §5.2, `docs/research/nsmp4-and-npno-cnsp-codec.md` §3

use super::container::CBIN_HEADER_SIZE;
use super::sample::fixed_lpc_predict;

/// Size of the 128-note MIDI mapping lookup tables in bytes.
pub const MIDI_NOTE_TABLE_SIZE: usize = 128;

/// Base offset of the `.npno` `CNSP` payload relative to file byte 0.
pub const NPNO_CNSP_BASE_OFFSET: usize = 0x002C;

/// Storage sample rate (Hz) used by Nord `.npno` piano sample banks.
pub const NPNO_SAMPLE_RATE_HZ: u32 = 35_000;

/// Byte offset of the 128-entry `[u16 BE; 128]` key stroke count table.
pub const NPNO_KEY_COUNTS_OFFSET: usize = 0x064E;

/// Byte offset where the stride-`0x76` stroke descriptor table begins.
pub const NPNO_STROKE_TABLE_OFFSET: usize = 0x0756;

/// Size in bytes of each stroke descriptor record (`0x76` = 118 bytes).
pub const NPNO_STROKE_RECORD_SIZE: usize = 0x76;

/// Normal sustain stroke kind (`flags_hi == 0`).
pub const NPNO_STROKE_NORMAL: u8 = 0;
/// Damper-down / sympathetic resonance stroke kind (`flags_hi == 1`).
pub const NPNO_STROKE_DAMPER: u8 = 1;
/// Key-off release stroke kind (`flags_hi == 2`).
pub const NPNO_STROKE_RELEASE: u8 = 2;

/// Descriptor for an individual acoustic/electric piano multisample stroke.
#[derive(Debug, Clone, PartialEq)]
pub struct NpnoStroke {
    pub data_offset: usize,
    pub data_size: usize,
    pub root_key: u8,
    pub sample_rate: u32,
    pub channels: u16,
    pub npages: u16,
    pub total_frames: usize,
    pub vel_low: u8,
    pub stroke_kind: u8,
    pub init_left: [i16; 4],
    pub init_right: [i16; 4],
    /// First frame of the sustain loop (`F-8 - F-7` of the SMP voice record), `None` when the stroke
    /// does not loop (key-up strokes, zero length). VERIFIED: see [`parse_loop`].
    /// Checked by `tests::factory_loop_words_equal_the_voice_record`.
    pub loop_start: Option<u32>,
    /// One past the last looped frame (`F-8`, the counter that wraps), `None` without a loop.
    pub loop_end: Option<u32>,
    /// Big-endian `i16` at record byte `0x38`: the ARM stores the SMP in-loop decay count
    /// `d = 2 * -loop_decay` (`F+6 = 1 - d / 2^24` per update). `0` without a loop.
    pub loop_decay: i16,
}

/// Record byte of the loop start frame (`u32`, big-endian).
const LOOP_START_FIELD: usize = 0x24;
/// Record byte of the loop length in frames (`u32`, big-endian).
const LOOP_LEN_FIELD: usize = 0x28;
/// Record byte of the in-loop decay field (`i16`, big-endian).
const LOOP_DECAY_FIELD: usize = 0x38;

/// Sustain loop `(start, end, decay)` of a stroke record, `None` when it has none or it is
/// inconsistent with the stroke length.
///
/// VERIFIED: the ARM copies these record words into the SMP voice record at note-on: `F-8` (loop
/// end) = start + length, `F-7` (loop length) = the `u32` at `0x28`, `F-9` = `total_frames`
/// (Astoria Grand strokes 513, 502: `0x27AC9 = 108356 + 54149`, `0xB385 = 54149`, `0x27AE4 =
/// 162532 = total_frames`; `tools/smp_stream_end.py loop-words`, `docs/research/piano-sample-end.md`
/// s2). Key-up strokes carry zeros. VERIFIED: the decay law `d = 2 * -i16` within 1 count and the
/// loop words, on 60 voices of three sounds at ten keys (`tools/arm_piano_loop_words.py`,
/// `docs/research/piano-hold-decay.md` s3).
fn parse_loop(rec: &[u8], total_frames: usize) -> Option<(u32, u32, i16)> {
    let start = u32::from_be_bytes(
        rec[LOOP_START_FIELD..LOOP_START_FIELD + 4]
            .try_into()
            .ok()?,
    );
    let len = u32::from_be_bytes(rec[LOOP_LEN_FIELD..LOOP_LEN_FIELD + 4].try_into().ok()?);
    let end = start.checked_add(len)?;
    if len == 0 || end as usize > total_frames {
        return None;
    }
    let decay = i16::from_be_bytes([rec[LOOP_DECAY_FIELD], rec[LOOP_DECAY_FIELD + 1]]);
    Some((start, end, decay))
}

/// Parsed Nord Piano (`.npno`) instrument format.
#[derive(Debug, Clone, PartialEq)]
pub struct NpnoInstrument {
    pub name: String,
    pub long_name: String,
    /// Optional variant/model label at file offset `0x88..0xA8` (ASCII, NUL-padded).
    /// VERIFIED: field encoding/offset in Factory Restore RevK v1.66 (all 38 `.npno` files:
    /// 30 non-empty, 8 empty, 0 non-ASCII, 0 non-zero bytes after first NUL; e.g.
    /// `1978 Stage Mk1`, `Stw B`, `YaS6`, `200A`), checked by
    /// `tests::factory_npno_labels_channels_and_stroke_strides` (via `NpnoInstrument::parse`),
    /// `tools/npno_field_audit.py`, and `test_audit_local_factory_and_arm_image`.
    pub variant_label: String,
    /// Audio channel count stored at `0x064A..0x064C` (`u16` BE: `1` = mono, `2` = stereo).
    /// VERIFIED: Factory Restore RevK v1.66 (38/38 `.npno` files: 17 mono, 21 stereo, 0 other
    /// values); 19,970/19,970 adjacent stroke pairs satisfy
    /// `next_offset == offset + npages * (1022 * channels)` (max err 0 bytes) and 20,008/20,008
    /// strokes fit within file length, checked by
    /// `tests::factory_npno_labels_channels_and_stroke_strides` (via `NpnoInstrument::parse`),
    /// `tools/npno_field_audit.py`, and `test_audit_local_factory_and_arm_image`.
    pub channels: u16,
    /// 128-entry lookup table mapping MIDI key (0..127) to multisample root key.
    pub key_map: [u8; MIDI_NOTE_TABLE_SIZE],
    /// 128-entry signed micro-cents detuning calibration per key (-128..+127 cents).
    pub tuning_cents: [i8; MIDI_NOTE_TABLE_SIZE],
    /// 128-entry velocity split threshold / layer boundary per key.
    pub velocity_tiers: [u8; MIDI_NOTE_TABLE_SIZE],
    /// Indexed multisample stroke descriptors.
    pub strokes: Vec<NpnoStroke>,
}

impl NpnoInstrument {
    /// Parses a complete `.npno` binary file.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < CBIN_HEADER_SIZE + 0x138 {
            return Err(format!(
                "npno buffer too short: {} bytes (minimum {})",
                bytes.len(),
                CBIN_HEADER_SIZE + 0x138
            ));
        }

        // Validate CBIN header magic and format tag
        if &bytes[0..4] != b"CBIN" {
            return Err("invalid CBIN magic".to_string());
        }
        let format_version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if format_version != 1 {
            return Err(format!("unsupported CBIN version {format_version}"));
        }
        if &bytes[8..12] != b"npno" {
            return Err(format!(
                "expected container format 'npno', found '{}'",
                String::from_utf8_lossy(&bytes[8..12])
            ));
        }

        // CNSP signature check at offset 0x2C
        if bytes.len() >= 0x30 && &bytes[0x2C..0x30] != b"CNSP" {
            return Err("missing CNSP marker at offset 0x2C".to_string());
        }

        // Instrument names
        let name_raw = if bytes.len() >= 0x68 {
            &bytes[0x48..0x68]
        } else {
            &[]
        };
        let long_name_raw = if bytes.len() >= 0x88 {
            &bytes[0x68..0x88]
        } else {
            &[]
        };
        let variant_label_raw = if bytes.len() >= 0xA8 {
            &bytes[0x88..0xA8]
        } else {
            &[]
        };

        let name = String::from_utf8_lossy(name_raw)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let long_name = String::from_utf8_lossy(long_name_raw)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        let variant_label = String::from_utf8_lossy(variant_label_raw)
            .trim_end_matches('\0')
            .trim()
            .to_string();

        // 128-note key mapping table at 0x00B8..0x0138
        let mut key_map = [0u8; MIDI_NOTE_TABLE_SIZE];
        if bytes.len() >= 0x0138 {
            key_map.copy_from_slice(&bytes[0x00B8..0x0138]);
        }

        // 128-note tuning cents table at 0x01B8..0x0238 (if present)
        let mut tuning_cents = [0i8; MIDI_NOTE_TABLE_SIZE];
        if bytes.len() >= 0x0238 {
            for (i, &b) in bytes[0x01B8..0x0238].iter().enumerate() {
                tuning_cents[i] = b as i8;
            }
        }

        // 128-note velocity tiers table at 0x0238..0x02B8 (if present)
        let mut velocity_tiers = [0u8; MIDI_NOTE_TABLE_SIZE];
        if bytes.len() >= 0x02B8 {
            velocity_tiers.copy_from_slice(&bytes[0x0238..0x02B8]);
        }

        let mut channels = if bytes.len() >= 0x064C {
            u16::from_be_bytes([bytes[0x064A], bytes[0x064B]])
        } else {
            1
        };
        if channels != 1 && channels != 2 {
            channels = 1;
        }

        // Parse 0x064E..0x074E key counts and 0x0756.. stride-0x76 stroke descriptor table.
        let mut strokes = Vec::new();
        if bytes.len() >= NPNO_STROKE_TABLE_OFFSET {
            let nstrokes = u16::from_be_bytes([bytes[0x064C], bytes[0x064D]]) as usize;
            let mut key_for_idx = Vec::with_capacity(nstrokes);
            for key in 0..MIDI_NOTE_TABLE_SIZE {
                let off = NPNO_KEY_COUNTS_OFFSET + key * 2;
                let count = u16::from_be_bytes([bytes[off], bytes[off + 1]]) as usize;
                // Only `nstrokes` records are read: 128 counts of 65,535 must not grow this.
                let count = count.min(nstrokes - key_for_idx.len());
                key_for_idx.resize(key_for_idx.len() + count, key as u8);
            }

            let page_bytes = 1022usize * usize::from(channels);
            for k in 0..nstrokes {
                let rec_off = NPNO_STROKE_TABLE_OFFSET + k * NPNO_STROKE_RECORD_SIZE;
                if rec_off + NPNO_STROKE_RECORD_SIZE > bytes.len() {
                    break;
                }
                let rec = &bytes[rec_off..rec_off + NPNO_STROKE_RECORD_SIZE];
                let rel_off = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as usize;
                let data_offset = NPNO_CNSP_BASE_OFFSET + rel_off;
                let u0c = u16::from_be_bytes([rec[12], rec[13]]);
                let stroke_kind = (u0c >> 8) as u8;
                let vel_low = (u0c & 0xFF) as u8;
                let total_frames =
                    u32::from_be_bytes([rec[14], rec[15], rec[16], rec[17]]) as usize;
                let npages = u16::from_be_bytes([rec[18], rec[19]]);
                let data_size = usize::from(npages) * page_bytes;

                let mut init_left = [0i16; 4];
                let mut init_right = [0i16; 4];
                for i in 0..4 {
                    init_left[i] = i16::from_be_bytes([rec[0x14 + i * 2], rec[0x15 + i * 2]]);
                    init_right[i] = i16::from_be_bytes([rec[0x1C + i * 2], rec[0x1D + i * 2]]);
                }

                let root_key = key_for_idx.get(k).copied().unwrap_or(60);
                if npages > 0 && data_offset < bytes.len() {
                    let lp = parse_loop(rec, total_frames);
                    strokes.push(NpnoStroke {
                        data_offset,
                        data_size: data_size.min(bytes.len() - data_offset),
                        root_key,
                        sample_rate: NPNO_SAMPLE_RATE_HZ,
                        channels,
                        npages,
                        total_frames,
                        vel_low,
                        stroke_kind,
                        init_left,
                        init_right,
                        loop_start: lp.map(|l| l.0),
                        loop_end: lp.map(|l| l.1),
                        loop_decay: lp.map_or(0, |l| l.2),
                    });
                }
            }
        }

        Ok(Self {
            name,
            long_name,
            variant_label,
            channels,
            key_map,
            tuning_cents,
            velocity_tiers,
            strokes,
        })
    }

    /// Resolves the multisample root key for a given MIDI note number (0..127).
    pub fn root_key_for_note(&self, note: u8) -> Option<u8> {
        let note_idx = (note as usize).min(MIDI_NOTE_TABLE_SIZE - 1);
        let root = self.key_map[note_idx];
        if root == 0xFF {
            None
        } else {
            Some(root)
        }
    }

    /// Returns the fine-tuning detune in cents for a given MIDI note number.
    pub fn cents_detune_for_note(&self, note: u8) -> i8 {
        let note_idx = (note as usize).min(MIDI_NOTE_TABLE_SIZE - 1);
        self.tuning_cents[note_idx]
    }

    /// Returns `long_name` (falling back to `name`), appending `variant_label` in parentheses
    /// when non-empty.
    pub fn full_display_name(&self) -> String {
        let base = if self.long_name.is_empty() {
            self.name.as_str()
        } else {
            self.long_name.as_str()
        };
        if self.variant_label.is_empty() {
            base.to_string()
        } else {
            format!("{base} ({})", self.variant_label)
        }
    }
}

/// Decodes a single `.npno` paged `CNSP` fixed-LPC stroke into normalized `f32` PCM (`y / 8192.0`).
///
/// Supports both mono (`channels == 1`, 1022-byte pages) and sample-interleaved stereo
/// (`channels == 2`, 2044-byte pages), handling the 64-frame page overlap continuity window.
pub fn decode_npno_stroke(
    stroke: &NpnoStroke,
    file_bytes: &[u8],
) -> Result<(Vec<f32>, Option<Vec<f32>>), String> {
    let ch = usize::from(stroke.channels);
    if ch != 1 && ch != 2 {
        return Err(format!("unsupported .npno channel count {ch}"));
    }
    let page_bytes = 1022 * ch;
    let npages = usize::from(stroke.npages);
    let total_bytes = npages
        .checked_mul(page_bytes)
        .ok_or_else(|| "npno stroke size overflow".to_string())?;
    let end = stroke
        .data_offset
        .checked_add(total_bytes)
        .ok_or_else(|| "npno stroke offset overflow".to_string())?;
    if end > file_bytes.len() {
        return Err(format!(
            "npno stroke truncated: need byte {end}, buffer length {}",
            file_bytes.len()
        ));
    }

    // `total_frames` is a file word: never size a buffer from it unchecked. A page holds at most
    // one frame per payload bit per channel (the 1 bit residual).
    let max_frames = npages.saturating_mul((page_bytes - 2) * 8 / ch);
    if stroke.total_frames > max_frames {
        return Err(format!(
            "npno stroke declares {} frames, {npages} pages hold at most {max_frames}",
            stroke.total_frames
        ));
    }
    // What these pages decode to at their own residual widths (the loop below rejects width 0).
    let decoded_frames: usize = file_bytes[stroke.data_offset..end]
        .chunks_exact(page_bytes)
        .map(|page| (page_bytes - 2) * 8 / ch / usize::from(page[1] & 0x0F).max(1))
        .sum();
    let capacity = stroke.total_frames.min(decoded_frames);

    let mut hl: [i64; 4] = stroke.init_left.map(i64::from);
    let mut hr: [i64; 4] = stroke.init_right.map(i64::from);
    let mut left_i = Vec::with_capacity(capacity);
    let mut right_i = if ch == 2 {
        Vec::with_capacity(capacity)
    } else {
        Vec::new()
    };

    for page_idx in 0..npages {
        let p_off = stroke.data_offset + page_idx * page_bytes;
        let page = &file_bytes[p_off..p_off + page_bytes];
        let b1 = page[1];
        let order = b1 >> 5;
        let nbits = u32::from(b1 & 0x0F);
        if order > 4 || nbits == 0 {
            return Err(format!(
                "invalid .npno page header byte 0x{b1:02x} (order={order}, nbits={nbits})"
            ));
        }

        let payload = &page[2..];
        let nf = ((payload.len() * 8) / ch) / (nbits as usize);
        let mask = (1u64 << nbits) - 1;
        let sign_shift = 32 - nbits;

        let mut bit_buf: u64 = 0;
        let mut bits_avail: u32 = 0;
        let mut word_idx = 0usize;

        let mut next_res = || -> Result<i32, String> {
            while bits_avail < nbits {
                let wi = word_idx * 2;
                if wi + 1 >= payload.len() {
                    return Err("unexpected end of .npno page bitstream".to_string());
                }
                let word = u16::from_be_bytes([payload[wi], payload[wi + 1]]);
                bit_buf |= u64::from(word) << bits_avail;
                bits_avail += 16;
                word_idx += 1;
            }
            let raw = (bit_buf & mask) as u32;
            bit_buf >>= nbits;
            bits_avail -= nbits;
            Ok(((raw << sign_shift) as i32) >> sign_shift)
        };

        let mut page_l = Vec::with_capacity(nf);
        let mut page_r = if ch == 2 {
            Vec::with_capacity(nf)
        } else {
            Vec::new()
        };

        for _ in 0..nf {
            let res_l = next_res()?;
            let yl = fixed_lpc_predict(order, &hl) + i64::from(res_l);
            hl = [hl[1], hl[2], hl[3], yl];
            page_l.push(yl);

            if ch == 2 {
                let res_r = next_res()?;
                let yr = fixed_lpc_predict(order, &hr) + i64::from(res_r);
                hr = [hr[1], hr[2], hr[3], yr];
                page_r.push(yr);
            }
        }

        let skip = if page_idx == 0 {
            0
        } else {
            64.min(page_l.len())
        };
        left_i.extend_from_slice(&page_l[skip..]);
        if ch == 2 {
            right_i.extend_from_slice(&page_r[skip..]);
        }

        // Next page initializes from the 4 samples ending 64 frames before the end of this page.
        if page_idx + 1 < npages && page_l.len() >= 68 {
            let tail = page_l.len() - 64;
            hl = [
                page_l[tail - 4],
                page_l[tail - 3],
                page_l[tail - 2],
                page_l[tail - 1],
            ];
            if ch == 2 {
                hr = [
                    page_r[tail - 4],
                    page_r[tail - 3],
                    page_r[tail - 2],
                    page_r[tail - 1],
                ];
            }
        }
    }

    if stroke.total_frames > 0 {
        left_i.truncate(stroke.total_frames);
        if ch == 2 {
            right_i.truncate(stroke.total_frames);
        }
    }

    let left = left_i.into_iter().map(|s| (s as f32) / 8192.0).collect();
    let right = (ch == 2).then(|| right_i.into_iter().map(|s| (s as f32) / 8192.0).collect());
    Ok((left, right))
}

/// Decodes 4-bit signed differential PCM (DPCM) audio bytes into 32-bit floating point samples.
///
/// Each byte encodes two 4-bit signed samples (high nibble first, then low nibble).
/// Samples represent signed delta deviations integrated into the cumulative waveform:
/// `s[n] = s[n-1] + delta * scale`.
pub fn decode_4bit_dpcm(raw_payload: &[u8], scale: f32) -> Vec<f32> {
    let mut pcm = Vec::with_capacity(raw_payload.len() * 2);
    let mut accumulator = 0.0f32;

    for &byte in raw_payload {
        // High nibble
        let hi_raw = (byte >> 4) & 0x0F;
        let hi_delta = if hi_raw >= 8 {
            (hi_raw as i8) - 16
        } else {
            hi_raw as i8
        };
        accumulator += (hi_delta as f32) * scale;
        accumulator = accumulator.clamp(-1.0, 1.0);
        pcm.push(accumulator);

        // Low nibble
        let lo_raw = byte & 0x0F;
        let lo_delta = if lo_raw >= 8 {
            (lo_raw as i8) - 16
        } else {
            lo_raw as i8
        };
        accumulator += (lo_delta as f32) * scale;
        accumulator = accumulator.clamp(-1.0, 1.0);
        pcm.push(accumulator);
    }

    pcm
}

/// Encodes 32-bit floating point audio samples into 4-bit differential PCM (DPCM) bytes.
///
/// Emits 1 byte per 2 input samples.
pub fn encode_4bit_dpcm(pcm: &[f32], scale: f32) -> Vec<u8> {
    if pcm.is_empty() || scale <= 0.0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(pcm.len().div_ceil(2));
    let mut accumulator = 0.0f32;
    let inv_scale = 1.0 / scale;

    let mut i = 0;
    while i < pcm.len() {
        // High sample
        let target_hi = pcm[i].clamp(-1.0, 1.0);
        let diff_hi = (target_hi - accumulator) * inv_scale;
        let delta_hi = diff_hi.round().clamp(-8.0, 7.0) as i8;
        accumulator += (delta_hi as f32) * scale;
        accumulator = accumulator.clamp(-1.0, 1.0);
        let nibble_hi = (delta_hi as u8) & 0x0F;

        // Low sample (or 0 if odd length)
        let nibble_lo = if i + 1 < pcm.len() {
            let target_lo = pcm[i + 1].clamp(-1.0, 1.0);
            let diff_lo = (target_lo - accumulator) * inv_scale;
            let delta_lo = diff_lo.round().clamp(-8.0, 7.0) as i8;
            accumulator += (delta_lo as f32) * scale;
            accumulator = accumulator.clamp(-1.0, 1.0);
            (delta_lo as u8) & 0x0F
        } else {
            0
        };

        out.push((nibble_hi << 4) | nibble_lo);
        i += 2;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_npno() -> Vec<u8> {
        let mut buf = vec![0u8; 0x1F50];
        // 48-byte CBIN header
        buf[0..4].copy_from_slice(b"CBIN");
        buf[4..8].copy_from_slice(&1u32.to_le_bytes());
        buf[8..12].copy_from_slice(b"npno");
        buf[12..16].copy_from_slice(&3u32.to_le_bytes());
        buf[16..20].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());

        // CNSP tag
        buf[0x2C..0x30].copy_from_slice(b"CNSP");

        // Names
        let name = b"Grand Imperial\0";
        buf[0x48..0x48 + name.len()].copy_from_slice(name);
        let long_name = b"Bosendorfer 290 Grand Imperial\0";
        buf[0x68..0x68 + long_name.len()].copy_from_slice(long_name);
        let variant_label = b"Stw B\0";
        buf[0x88..0x88 + variant_label.len()].copy_from_slice(variant_label);

        // Key map table (0..127) at 0x00B8
        for note in 0..128 {
            let root = match note {
                0..=29 => 25,
                30..=34 => 30,
                35..=39 => 35,
                40..=44 => 40,
                45..=49 => 45,
                50..=54 => 50,
                55..=59 => 55,
                60..=107 => 60,
                _ => 0xFF,
            };
            buf[0x00B8 + note] = root;
        }

        // Tuning cents table at 0x01B8..0x0238
        buf[0x01B8 + 60] = 3i8 as u8; // +3 cents on Middle C
        buf[0x01B8 + 61] = -5i8 as u8; // -5 cents on C#4
        buf[0x01B8 + 108] = 7i8 as u8; // +7 cents on C8 (must not overlap velocity_tiers at 0x0238)

        // Velocity tiers table at 0x0238..0x02B8
        buf[0x0238 + 60] = 64;
        buf[0x0238 + 92] = 50; // Guard against the former +16 byte offset bug at 0x01C8+92 = 0x0224

        // Channel count (1) and nstrokes (1)
        buf[0x064A..0x064C].copy_from_slice(&1u16.to_be_bytes());
        buf[0x064C..0x064E].copy_from_slice(&1u16.to_be_bytes());
        buf[NPNO_KEY_COUNTS_OFFSET + 60 * 2..NPNO_KEY_COUNTS_OFFSET + 60 * 2 + 2]
            .copy_from_slice(&1u16.to_be_bytes());

        // 0x76-byte stroke descriptor at 0x0756 pointing to offset 0x1000 (rel_off = 0x1000 - 0x2C)
        let rec =
            &mut buf[NPNO_STROKE_TABLE_OFFSET..NPNO_STROKE_TABLE_OFFSET + NPNO_STROKE_RECORD_SIZE];
        let rel_off = (0x1000 - NPNO_CNSP_BASE_OFFSET) as u32;
        rec[8..12].copy_from_slice(&rel_off.to_be_bytes());
        rec[12..14].copy_from_slice(&0x0001u16.to_be_bytes()); // normal, vel_low = 1
        rec[14..18].copy_from_slice(&512u32.to_be_bytes()); // total_frames
        rec[18..20].copy_from_slice(&1u16.to_be_bytes()); // npages = 1

        buf
    }

    #[test]
    fn test_parse_npno_header_and_tables() {
        let raw = build_synthetic_npno();
        let npno = NpnoInstrument::parse(&raw).expect("synthetic npno should parse");

        assert_eq!(npno.name, "Grand Imperial");
        assert_eq!(npno.long_name, "Bosendorfer 290 Grand Imperial");
        assert_eq!(npno.variant_label, "Stw B");
        assert_eq!(
            npno.full_display_name(),
            "Bosendorfer 290 Grand Imperial (Stw B)"
        );
        assert_eq!(npno.channels, 1);
        assert_eq!(npno.root_key_for_note(21), Some(25)); // A0 mapped to C#1
        assert_eq!(npno.root_key_for_note(60), Some(60)); // Middle C
        assert_eq!(npno.root_key_for_note(110), None); // Out of physical range

        assert_eq!(npno.cents_detune_for_note(60), 3);
        assert_eq!(npno.cents_detune_for_note(61), -5);
        assert_eq!(npno.cents_detune_for_note(108), 7);
        assert_eq!(npno.cents_detune_for_note(92 + 16), 7);
        assert_eq!(npno.velocity_tiers[60], 64);

        assert_eq!(npno.strokes.len(), 1);
        assert_eq!(npno.strokes[0].data_offset, 0x1000);
        assert_eq!(npno.strokes[0].data_size, 1022);
        assert_eq!(npno.strokes[0].root_key, 60);
        assert_eq!(npno.strokes[0].sample_rate, NPNO_SAMPLE_RATE_HZ);
        assert_eq!(npno.strokes[0].total_frames, 512);
    }

    #[test]
    fn test_full_display_name_fallbacks() {
        let mut npno = NpnoInstrument::parse(&build_synthetic_npno()).expect("parses");
        assert_eq!(
            npno.full_display_name(),
            "Bosendorfer 290 Grand Imperial (Stw B)"
        );

        npno.variant_label.clear();
        assert_eq!(npno.full_display_name(), "Bosendorfer 290 Grand Imperial");

        npno.long_name.clear();
        assert_eq!(npno.full_display_name(), "Grand Imperial");

        npno.variant_label = "YaS6".to_string();
        assert_eq!(npno.full_display_name(), "Grand Imperial (YaS6)");
    }

    #[test]
    fn test_parse_npno_rejects_corrupted() {
        assert!(NpnoInstrument::parse(&[0u8; 10]).is_err());

        let mut bad_magic = build_synthetic_npno();
        bad_magic[8..12].copy_from_slice(b"nsmp"); // wrong kind
        assert!(NpnoInstrument::parse(&bad_magic).is_err());

        let mut bad_cnsp = build_synthetic_npno();
        bad_cnsp[0x2C..0x30].copy_from_slice(b"XXXX");
        assert!(NpnoInstrument::parse(&bad_cnsp).is_err());
    }

    #[test]
    fn test_dpcm_4bit_decode_distribution() {
        // Feed sample bytes with deltas: 0, +1, -1, +2, -2
        // Byte 0: 0x01 -> hi = 0, lo = +1
        // Byte 1: 0xF2 -> hi = -1, lo = +2
        // Byte 2: 0xE0 -> hi = -2, lo = 0
        let bytes = [0x01, 0xF2, 0xE0];
        let pcm = decode_4bit_dpcm(&bytes, 0.01);
        assert_eq!(pcm.len(), 6);

        // Check integrated values
        // s0 = 0
        // s1 = 0 + 0.01 = 0.01
        // s2 = 0.01 - 0.01 = 0.00
        // s3 = 0.00 + 0.02 = 0.02
        // s4 = 0.02 - 0.02 = 0.00
        // s5 = 0.00 + 0.00 = 0.00
        assert!((pcm[0] - 0.0).abs() < 1e-5);
        assert!((pcm[1] - 0.01).abs() < 1e-5);
        assert!((pcm[2] - 0.0).abs() < 1e-5);
        assert!((pcm[3] - 0.02).abs() < 1e-5);
        assert!((pcm[4] - 0.0).abs() < 1e-5);
        assert!((pcm[5] - 0.0).abs() < 1e-5);
    }

    #[test]
    fn test_dpcm_4bit_roundtrip_reconstruction() {
        // Sine wave test
        let mut original = Vec::new();
        for i in 0..100 {
            let t = (i as f32) * 0.1;
            original.push(t.sin() * 0.5);
        }

        let scale = 0.05f32;
        let encoded = encode_4bit_dpcm(&original, scale);
        assert_eq!(encoded.len(), 50); // 100 samples -> 50 bytes (2 samples/byte)

        let decoded = decode_4bit_dpcm(&encoded, scale);
        assert_eq!(decoded.len(), 100);

        // Verify correlation / reasonable tracking error
        let mut max_err = 0.0f32;
        for i in 0..100 {
            let err = (original[i] - decoded[i]).abs();
            if err > max_err {
                max_err = err;
            }
        }
        assert!(max_err < 0.1, "tracking error {max_err} too high");
    }

    #[test]
    fn test_dpcm_empty_and_clamping() {
        assert!(decode_4bit_dpcm(&[], 0.1).is_empty());
        assert!(encode_4bit_dpcm(&[], 0.1).is_empty());

        // Extreme deltas should clamp to [-1.0, 1.0]
        let extreme = [0x77, 0x77, 0x77, 0x77];
        let pcm = decode_4bit_dpcm(&extreme, 0.5);
        for s in pcm {
            assert!((-1.0..=1.0).contains(&s));
        }
    }

    fn encode_npno_page(
        residuals: &[i32],
        channels: usize,
        b0: u8,
        order: u8,
        nbits: u32,
    ) -> Vec<u8> {
        let page_bytes = 1022 * channels;
        let payload_len = page_bytes - 2;
        let mut page = vec![0u8; page_bytes];
        page[0] = b0;
        page[1] = (order << 5) | ((nbits as u8) & 0x0F);

        let mask = (1u64 << nbits) - 1;
        let mut bit_buf: u64 = 0;
        let mut bits_used: u32 = 0;
        let mut word_idx = 0usize;

        for &r in residuals {
            let masked = (r as u64) & mask;
            bit_buf |= masked << bits_used;
            bits_used += nbits;
            while bits_used >= 16 {
                let w = (bit_buf & 0xFFFF) as u16;
                let wi = 2 + word_idx * 2;
                if wi + 1 < page_bytes {
                    page[wi..wi + 2].copy_from_slice(&w.to_be_bytes());
                }
                bit_buf >>= 16;
                bits_used -= 16;
                word_idx += 1;
            }
        }
        if bits_used > 0 {
            let wi = 2 + word_idx * 2;
            if wi + 1 < 2 + payload_len {
                let w = (bit_buf & 0xFFFF) as u16;
                page[wi..wi + 2].copy_from_slice(&w.to_be_bytes());
            }
        }
        page
    }

    fn encode_npno_lpc_sequence(samples: &[i32], order: u8, init: [i16; 4]) -> Vec<i32> {
        let mut hist = init.map(i64::from);
        let mut out = Vec::with_capacity(samples.len());
        for &s in samples {
            let pred = fixed_lpc_predict(order, &hist);
            out.push((i64::from(s) - pred) as i32);
            hist = [hist[1], hist[2], hist[3], i64::from(s)];
        }
        out
    }

    #[test]
    fn test_decode_npno_mono_multipage_overlap_and_truncation() {
        let nbits = 8u32;
        let order = 2u8;
        let nf = (1020 * 8) / (nbits as usize); // 1020 frames/page
        let total_unique = nf + 300; // span 2 pages, truncated mid-page-1
        let signal: Vec<i32> = (0..total_unique)
            .map(|i| (((i as f32) * 0.05).sin() * 1500.0).round() as i32)
            .collect();

        // Pad page 1 source up to full 64 + (nf - 64) = nf samples
        let mut padded_signal = signal.clone();
        while padded_signal.len() < nf + (nf - 64) {
            let prev = *padded_signal.last().unwrap_or(&0);
            padded_signal.push(prev.saturating_sub(1).max(-1500));
        }

        let init = [-40i16, -20, -10, -2];
        let p0_samples = &padded_signal[0..nf];
        let p0_res = encode_npno_lpc_sequence(p0_samples, order, init);
        let p0_bytes = encode_npno_page(&p0_res, 1, 0, order, nbits);

        let p1_init = [
            p0_samples[nf - 68] as i16,
            p0_samples[nf - 67] as i16,
            p0_samples[nf - 66] as i16,
            p0_samples[nf - 65] as i16,
        ];
        let p1_samples = &padded_signal[nf - 64..nf - 64 + nf];
        let p1_res = encode_npno_lpc_sequence(p1_samples, 4, p1_init);
        let p1_bytes = encode_npno_page(&p1_res, 1, 3, 4, nbits);

        let mut raw = build_synthetic_npno();
        let data_off = 0x1000usize;
        raw.resize(data_off + p0_bytes.len() + p1_bytes.len(), 0);
        raw[data_off..data_off + p0_bytes.len()].copy_from_slice(&p0_bytes);
        raw[data_off + p0_bytes.len()..data_off + p0_bytes.len() + p1_bytes.len()]
            .copy_from_slice(&p1_bytes);

        let rec =
            &mut raw[NPNO_STROKE_TABLE_OFFSET..NPNO_STROKE_TABLE_OFFSET + NPNO_STROKE_RECORD_SIZE];
        rec[14..18].copy_from_slice(&(total_unique as u32).to_be_bytes());
        rec[18..20].copy_from_slice(&2u16.to_be_bytes());
        for i in 0..4 {
            rec[0x14 + i * 2..0x16 + i * 2].copy_from_slice(&init[i].to_be_bytes());
        }

        let inst = NpnoInstrument::parse(&raw).expect("parse mono multipage npno");
        let (left, right) = decode_npno_stroke(&inst.strokes[0], &raw).expect("decode mono stroke");
        assert!(right.is_none());
        assert_eq!(left.len(), total_unique);
        for (i, (&got, &exp_i)) in left.iter().zip(signal.iter()).enumerate() {
            let exp = (exp_i as f32) / 8192.0;
            assert!(
                (got - exp).abs() < 1e-6,
                "sample {i}: got {got}, expected {exp}"
            );
        }
    }

    #[test]
    fn test_decode_npno_stereo_interleaved_and_errors() {
        let nbits = 8u32;
        let order = 1u8;
        let nf = (2042 * 8 / 2) / (nbits as usize); // 1021 frames
        let total_frames = 600usize;
        let left_s: Vec<i32> = (0..nf).map(|i| ((i as i32) * 3) % 4000).collect();
        let right_s: Vec<i32> = (0..nf).map(|i| -(((i as i32) * 5) % 4000)).collect();
        let init_l = [10i16, 20, 30, 40];
        let init_r = [-10i16, -20, -30, -40];
        let res_l = encode_npno_lpc_sequence(&left_s, order, init_l);
        let res_r = encode_npno_lpc_sequence(&right_s, order, init_r);
        let mut interleaved = Vec::with_capacity(nf * 2);
        for (l, r) in res_l.into_iter().zip(res_r) {
            interleaved.push(l);
            interleaved.push(r);
        }
        let page = encode_npno_page(&interleaved, 2, 1, order, nbits);

        let mut raw = build_synthetic_npno();
        raw[0x064A..0x064C].copy_from_slice(&2u16.to_be_bytes());
        let data_off = 0x1000usize;
        raw.resize(data_off + page.len(), 0);
        raw[data_off..data_off + page.len()].copy_from_slice(&page);

        let rec =
            &mut raw[NPNO_STROKE_TABLE_OFFSET..NPNO_STROKE_TABLE_OFFSET + NPNO_STROKE_RECORD_SIZE];
        rec[12..14].copy_from_slice(&((2u16 << 8) | 30).to_be_bytes()); // release stroke, vel 30
        rec[14..18].copy_from_slice(&(total_frames as u32).to_be_bytes());
        rec[18..20].copy_from_slice(&1u16.to_be_bytes());
        for i in 0..4 {
            rec[0x14 + i * 2..0x16 + i * 2].copy_from_slice(&init_l[i].to_be_bytes());
            rec[0x1C + i * 2..0x1E + i * 2].copy_from_slice(&init_r[i].to_be_bytes());
        }

        let inst = NpnoInstrument::parse(&raw).expect("parse stereo npno");
        assert_eq!(inst.channels, 2);
        assert_eq!(inst.strokes[0].stroke_kind, NPNO_STROKE_RELEASE);
        assert_eq!(inst.strokes[0].vel_low, 30);

        let (l, r_opt) = decode_npno_stroke(&inst.strokes[0], &raw).expect("decode stereo");
        let r = r_opt.expect("stereo right channel");
        assert_eq!(l.len(), total_frames);
        assert_eq!(r.len(), total_frames);
        for i in 0..total_frames {
            assert!((l[i] - (left_s[i] as f32) / 8192.0).abs() < 1e-6);
            assert!((r[i] - (right_s[i] as f32) / 8192.0).abs() < 1e-6);
        }

        // Error checks: bad order (5), truncated buffer
        let mut bad_order = inst.strokes[0].clone();
        bad_order.npages = 1;
        let mut bad_raw = raw.clone();
        bad_raw[data_off + 1] = 5 << 5 | 8;
        assert!(decode_npno_stroke(&bad_order, &bad_raw).is_err());

        assert!(decode_npno_stroke(&inst.strokes[0], &raw[..data_off + 10]).is_err());
    }
    /// A `total_frames` word no page could hold used to reach `with_capacity` and abort.
    #[test]
    fn a_frame_count_beyond_the_pages_is_an_error() {
        for ch in [1u8, 2] {
            let page_bytes = 1022 * usize::from(ch);
            let max = (page_bytes - 2) * 8 / usize::from(ch);
            let mut file = vec![0u8; page_bytes];
            file[1] = 8; // order 0, 8 bit residuals
            let mut stroke = NpnoInstrument::parse(&build_synthetic_npno())
                .unwrap()
                .strokes[0]
                .clone();
            stroke.data_offset = 0;
            stroke.npages = 1;
            stroke.channels = u16::from(ch);
            for frames in [u32::MAX as usize, max + 1] {
                stroke.total_frames = frames;
                assert!(
                    decode_npno_stroke(&stroke, &file).is_err(),
                    "{ch}ch {frames}"
                );
            }
            // More than this page's width gives, but within the format bound: the decoded audio.
            stroke.total_frames = max;
            let (left, _) = decode_npno_stroke(&stroke, &file).unwrap();
            assert_eq!(left.len(), max / 8);
        }
    }

    /// The record words the ARM copies into `F-8` / `F-7` give the sustain loop (issue #640).
    #[test]
    fn stroke_loop_fields_follow_the_record() {
        let mut raw = build_synthetic_npno();
        let base = NPNO_STROKE_TABLE_OFFSET;
        raw[base + 0x24..base + 0x28].copy_from_slice(&300u32.to_be_bytes());
        raw[base + 0x28..base + 0x2C].copy_from_slice(&200u32.to_be_bytes());
        raw[base + 0x38..base + 0x3A].copy_from_slice(&(-185i16).to_be_bytes());
        let s = &NpnoInstrument::parse(&raw).unwrap().strokes[0];
        // total_frames is 512: loop end = 500, loop length = 200.
        assert_eq!(
            (s.loop_start, s.loop_end, s.loop_decay),
            (Some(300), Some(500), -185)
        );

        // A loop that ends past the stroke, or has no length, is no loop.
        raw[base + 0x28..base + 0x2C].copy_from_slice(&300u32.to_be_bytes());
        let s = &NpnoInstrument::parse(&raw).unwrap().strokes[0];
        assert_eq!((s.loop_start, s.loop_end, s.loop_decay), (None, None, 0));
        raw[base + 0x28..base + 0x2C].copy_from_slice(&0u32.to_be_bytes());
        let s = &NpnoInstrument::parse(&raw).unwrap().strokes[0];
        assert_eq!(s.loop_end, None);
    }

    /// The loop words of two Astoria Grand strokes against the SMP voice record the ARM filled
    /// (`tools/smp_stream_end.py loop-words`, `piano-sample-end.md` s2): `F-8` `0x27AC9`,
    /// `F-7` `0xB385`, `F-9` `0x27AE4`. Returns without the factory backup.
    #[test]
    fn factory_loop_words_equal_the_voice_record() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
            || {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            },
            std::path::PathBuf::from,
        );
        if !path.is_file() {
            nord_testskip::skip("factory backup not found");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let entry = archive
            .entries_with_ext(".npno")
            .into_iter()
            .find(|e| e.name.contains("Astoria Grand Lrg"))
            .expect("Astoria Grand");
        let bytes = archive.read_entry(&mut file, &entry.name).unwrap();
        let npno = NpnoInstrument::parse(&bytes).unwrap();
        let hit = npno.strokes.iter().any(|s| {
            (s.loop_start, s.loop_end, s.total_frames) == (Some(108_356), Some(0x2_7AC9), 0x2_7AE4)
        });
        assert!(hit, "no stroke with the recorded loop words");
    }

    /// Exercises `NpnoInstrument::parse` across all 38 factory `.npno` entries to verify
    /// `variant_label`, `channels`, and stroke stride/bounds. Returns early without the backup.
    #[test]
    fn factory_npno_labels_channels_and_stroke_strides() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            nord_testskip::skip("factory backup not found");
            return;
        };
        let mut files = 0usize;
        let mut non_empty_labels = 0usize;
        let mut mono = 0usize;
        let mut stereo = 0usize;
        let mut total_strokes = 0usize;
        let mut adjacent_pairs = 0usize;
        for entry in archive.entries_with_ext(".npno") {
            let bytes = archive.read_entry(&mut file, &entry.name).unwrap();
            let npno = NpnoInstrument::parse(&bytes).unwrap();
            files += 1;
            assert!(npno.variant_label.is_ascii(), "{}", entry.name);
            if !npno.variant_label.is_empty() {
                non_empty_labels += 1;
            }
            match npno.channels {
                1 => mono += 1,
                2 => stereo += 1,
                other => panic!("{}: unexpected channels {other}", entry.name),
            }
            for s in &npno.strokes {
                let end = s.data_offset + usize::from(s.npages) * 1022 * usize::from(s.channels);
                assert!(end <= bytes.len(), "{}: stroke out of bounds", entry.name);
            }
            total_strokes += npno.strokes.len();
            for pair in npno.strokes.windows(2) {
                let want = pair[0].data_offset
                    + usize::from(pair[0].npages) * 1022 * usize::from(pair[0].channels);
                assert_eq!(pair[1].data_offset, want, "{}", entry.name);
                adjacent_pairs += 1;
            }
        }
        assert_eq!(files, 38);
        assert_eq!(non_empty_labels, 30);
        assert_eq!((mono, stereo), (17, 21));
        assert_eq!(total_strokes, 20_008);
        assert_eq!(adjacent_pairs, 19_970);
    }
}
