//! Nord Sample Library 4 (`.nsmp4`) binary parser and multisample metadata models.
//!
//! Spec: `docs/specs/cbin-and-presets.md`, section "NSMP Sample Library Metadata".
//! Metadata parsing runs at load time; this module does not render sample audio.

use super::container::{CbinError, CbinFile, CbinHeader, CbinKind};
use super::sample_style::SampleStyle;
use super::sample_unison::SampleUnison;
use serde::{Deserialize, Serialize};

/// A single key mapping zone within a multisample instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleZone {
    /// Zero-based zone index.
    pub zone_index: u16,
    /// Root MIDI note number (e.g. 60 = C4).
    pub root_key: u8,
    /// Lower MIDI note boundary (inclusive).
    pub key_low: u8,
    /// Upper MIDI note boundary (inclusive).
    pub key_high: u8,
    /// Minimum velocity boundary (0..127).
    pub vel_low: u8,
    /// Maximum velocity boundary (1..127).
    pub vel_high: u8,
    /// Associated stroke chunk ID.
    pub stroke_id: u32,
}

impl SampleZone {
    /// Returns true if this zone matches the given MIDI note and velocity.
    #[inline]
    #[must_use]
    pub fn matches(&self, note: u8, velocity: u8) -> bool {
        note >= self.key_low
            && note <= self.key_high
            && velocity >= self.vel_low
            && velocity <= self.vel_high
    }
}

/// A sample stroke descriptor; audio payload contents are not decoded or retained.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleStroke {
    /// Unique stroke identifier matching zone definitions.
    pub stroke_id: u32,
    /// Stroke chunk version / ID.
    pub chunk_id: u32,
    /// Length of the raw payload in bytes.
    pub payload_bytes: usize,
    /// Root MIDI note stored in the `\0stk` header.
    pub root_key: u8,
    /// Native sample rate in Hz stored in the `\0stk` header.
    pub sample_rate: u16,
    /// Number of audio channels (`1` mono, `2` stereo).
    pub channels: u8,
}

/// Decoded PCM audio and loop metadata from a single `.nsmp4` `\0stk` chunk.
#[derive(Debug, Clone, PartialEq)]
pub struct Nsmp4DecodedStroke {
    /// Unique stroke identifier matching `\0map` zones.
    pub stroke_id: u32,
    /// Root MIDI note stored in the `\0stk` header (`+0x05`).
    pub root_key: u8,
    /// Native sample rate in Hz (`+0x06..+0x08`).
    pub sample_rate: u16,
    /// Number of audio channels (`1` mono, `2` stereo).
    pub channels: u8,
    /// Playback gain in dB (`+0x39..+0x3D`).
    pub gain_db: f32,
    /// Left (or mono) normalized PCM samples (`raw / 8192.0`).
    pub left: Vec<f32>,
    /// Right channel normalized PCM samples when `channels == 2`.
    pub right: Option<Vec<f32>>,
    /// Seamless sustain loop start frame index (`w3` boundary), if looped.
    pub loop_start: Option<usize>,
    /// Seamless sustain loop end frame index (`total_frames`), if looped.
    pub loop_end: Option<usize>,
    /// Loop of a stroke whose decay field (`+0x29`) is not zero, as `(start frame, field)`; it
    /// runs to the last frame.
    /// EMPIRICAL: census of Factory Restore RevK v1.66 (7,418 `\0stk` chunks) by
    /// `tools/cbin_sample_verify.py`, which re-implements the parsing and does not run this module.
    /// Raw strokes, not the `decay_loop` values this decoder keeps: all 1,914
    /// `decay != 0` strokes (794 distinct values) have `w3 > w1`, 1,504 of 1,504 in-bounds loop
    /// starts carry frame bit 18, the remaining 410 point at the 4-byte EOF sentinel, and 0 are
    /// out of bounds (all 4,682 in-bounds `decay == 0` loops also carry bit 18).
    /// EMPIRICAL: the runtime decay law itself (`synth-sample-loop-words.md` section 7) is from
    /// LLE runs not re-run by that verifier.
    pub decay_loop: Option<(usize, u16)>,
    /// Tail filter selector (`+0x37`, [`super::sample_tail`]); the PCM here is before the tail.
    pub tail_mode: u8,
    /// First frame under Fast Atk: the frame at stroke word `w2` (`+0x1B`), `None` when no frame
    /// starts there. VERIFIED (LLE, `tools/sample_loop_check.py`,
    /// [synth-sample-loop-words](../../../../docs/research/synth-sample-loop-words.md)).
    pub fast_start: Option<usize>,
}

impl Nsmp4DecodedStroke {
    /// Returns the linear amplitude multiplier corresponding to `gain_db`.
    pub fn gain_linear(&self) -> f32 {
        if self.gain_db.is_finite() {
            10.0f32.powf(self.gain_db.clamp(-24.0, 24.0) / 20.0)
        } else {
            1.0
        }
    }
}

/// A tagged chunk within the NSMP chunk stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsmpChunk<'a> {
    /// 4-byte chunk tag (e.g., `\x00hdr`, `\x00cat`, `\x00map`, `\x00stk`, `\x00sty`, `meta`).
    pub tag: [u8; 4],
    /// Chunk version or sub-id.
    pub chunk_id: u32,
    /// Length of payload in bytes.
    pub length: u32,
    /// Payload slice.
    pub payload: &'a [u8],
}

/// Category and subcategory stored in the 8-byte `.nsmp4` `\0cat` chunk (version 7).
///
/// VERIFIED: Factory Restore RevK v1.66 (195 `.nsmp4` files), checked by
/// `test_cat_chunk_factory_bank_bijection`, exact: every `\0cat` chunk is version 7 and 8 bytes,
/// bytes `2..8` are zero, and `(category, subcategory)` forms a 1:1 bijection with the 15 factory
/// sample folders.
/// VERIFIED: `bank0_CODE.bin` (OS v1.66), checked by `test_cat_tag_scan_v166`, exact: `tac\0`
/// appears 235 times across `0xC00164C8..=0xC0048224` and 0 times at or above `0xC00A0000`.
/// Whether the ARM sample audio loader reads `\0cat` via a table-driven lookup is unknown (not
/// ruled out by the absence of literal `tac\0` hits in `>= 0xC00A0000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nsmp4Category {
    /// Primary category byte (`payload[0]`).
    pub category: u8,
    /// Subcategory byte (`payload[1]`).
    pub subcategory: u8,
}

impl Nsmp4Category {
    /// Parses an 8-byte `\0cat` chunk payload; returns `None` if shorter than 2 bytes.
    #[must_use]
    pub fn parse(payload: &[u8]) -> Option<Self> {
        Some(Self {
            category: *payload.first()?,
            subcategory: *payload.get(1)?,
        })
    }
}

/// Per-key value and section fields read from `.nsmp4` `\0map` version 21.
///
/// Default audio rendering ignores these fields. Under the opt-in `--sample-map-gain` a sample
/// note plays at the header word times the word of its sounding key
/// ([sample-map-gain](../../../../docs/research/sample-map-gain.md)). The OS v1.66 Unison
/// voice builder (`0xC01E54BC..0xC01E595C`) reads `0x506` (`+0x27C`), `0x507`
/// (`+0x2A0`, unsigned `ldrb`), `0x508..0x50F` (`+0x2A2/+0x2A4/+0x2A6/+0x28E`),
/// `0x510..0x512` (via `SampleUnison`), `0x517` (`+0x2C8`), `0x51A` (`+0x2D0`),
/// `0x51D` (`+0x2D8`), and `0x523` (`+0x288`). It does not read `0x513..0x516`
/// (`+0x2C0..+0x2C2`, `+0x290`), `0x520` (`+0x298`), or per-key `0..2` (`+0x7D0`);
/// consumers for those fields remain unknown/untraced. Per-key bytes `3..5` are
/// skipped by OS v1.66 without loading (`0xC01D7F08..0xC01D7F30`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleMapGains {
    /// Header 24-bit BE word at `\0map` offset `0..3` (combined with `key_gains_q20` at `0xC01D7F34..0xC01D7F74`).
    /// EMPIRICAL: a factor of the note level on the LLE (`tools/sample_map_gain_check.py`). The
    /// instruction that applies it is untraced; `+0x7D0` has no read in `0xC01C0000..0xC01F5000`.
    pub header_q20: u32,
    /// Per-key signed 24-bit BE values at `6 + 10 * k + 0..3` (unity `0x100000`).
    /// VERIFIED: `bank0_CODE.bin` (OS v1.66) has only 3 direct `+0x7D0` refs in
    /// `0xC01C0000..0xC01F5000` (init `0xC01D7078`, load `0xC01D7DD8`, clear `0xC01DB034`)
    /// and 0 literal pool hits, checked by `test_map_gains_arm_offsets_v166`, exact.
    /// EMPIRICAL: the value of the sounding key is a factor of the note level on the LLE
    /// (`tools/sample_map_gain_check.py`); the instruction that applies it is untraced.
    pub key_gains_q20: [i32; 128],
    /// Byte at `0x506`, clamped to `0` or `1` -> `sample_obj + 0x27C` (Unison mode at `0xC01E54E8`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D85C8,0xC01D85DC,0xC01E54E8` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    pub section_flag_506: u8,
    /// Byte at `0x507` -> `sample_obj + 0x2A0` (threshold key read unsigned via `ldrb` at `0xC01E55CC` when `0x523 != 0`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D8604,0xC01D8610,0xC01E55CC` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    pub section_507: u8,
    /// Four `u16 BE` words at `0x508..0x510` -> `sample_obj + 0x2A2, 0x2A4, 0x2A6, 0x28E`
    /// (Unison 1/2/3 detune words read at `0xC01E5534`, `0xC01E5554`, `0xC01E58DC`, `0xC01E5934`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D861C..0xC01D8648,0xC01E5534,0xC01E5554,0xC01E58DC,0xC01E5934` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    pub section_508: [u16; 4],
    /// Three bytes at `0x513..0x516` -> `sample_obj + 0x2C0..0x2C2` (loaded `ldrsb` into `strb`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D8800,0xC01D882C,0xC01D8858` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    /// ASSUMED: signedness/meaning is unknown; not read in the Unison voice builder (`0xC01E54BC..0xC01E595C`).
    pub section_513: [i8; 3],
    /// Byte at `0x516` -> `sample_obj + 0x290` (loaded `ldrsb` into `strb`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D8888` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    /// ASSUMED: signedness/meaning is unknown; not read in the Unison voice builder (`0xC01E54BC..0xC01E595C`).
    pub section_516: i8,
    /// Four `u24 BE` Q20 gains at `0x517..0x523` -> `f64` at `sample_obj + 0x2C8, 0x2D0, 0x2D8, 0x298`.
    /// Only the first three (`0x517`, `0x51A`, `0x51D`) are read in the Unison voice builder
    /// (`0xC01E5528`, `0xC01E5928`, `0xC01E58D0`); `0x520` is stored at `+0x298` (`strd [r5, #-8]`
    /// with `r5 = obj + 0x2A0` at `0xC01D89D0`) and is not read there (consumer unknown).
    /// `section_gains_q20[2]` (`0x51D`) is the Unison setting-3 centre gain (`sample_unison.rs`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D8894,0xC01D88DC,0xC01D892C,0xC01D897C,0xC01D8980,0xC01D89D0` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    pub section_gains_q20: [u32; 4],
    /// Byte at `0x523` -> `sample_obj + 0x288` (enables the `0x507` threshold check at `0xC01E54BC`).
    /// VERIFIED: `bank0_CODE.bin@0xC01D8A00,0xC01E54BC` (OS v1.66),
    /// checked by `test_map_gains_arm_offsets_v166`, exact.
    pub section_523: u8,
}

impl SampleMapGains {
    /// [`Self::parse`] of a `\0map` chunk of `version`, `None` for a version other than 21.
    #[must_use]
    pub fn parse_chunk(version: u32, payload: &[u8]) -> Option<Self> {
        (version == 21).then(|| Self::parse(payload)).flatten()
    }

    /// Parses the per-key value table and section fields from a `\0map` payload (`>= 0x524` bytes).
    #[must_use]
    pub fn parse(payload: &[u8]) -> Option<Self> {
        if payload.len() < 0x524 {
            return None;
        }
        let header_q20 = u32::from_be_bytes([0, payload[0], payload[1], payload[2]]);
        let mut key_gains_q20 = [0i32; 128];
        for (k, slot) in key_gains_q20.iter_mut().enumerate() {
            let off = 6 + k * 10;
            let raw = ((payload[off] as i32) << 24)
                | ((payload[off + 1] as i32) << 16)
                | ((payload[off + 2] as i32) << 8);
            *slot = raw >> 8;
        }
        let section_flag_506 = if payload[0x506] == 0 { 0 } else { 1 };
        let section_507 = payload[0x507];
        let section_508 = [
            u16::from_be_bytes([payload[0x508], payload[0x509]]),
            u16::from_be_bytes([payload[0x50A], payload[0x50B]]),
            u16::from_be_bytes([payload[0x50C], payload[0x50D]]),
            u16::from_be_bytes([payload[0x50E], payload[0x50F]]),
        ];
        let section_513 = [
            payload[0x513] as i8,
            payload[0x514] as i8,
            payload[0x515] as i8,
        ];
        let section_516 = payload[0x516] as i8;
        let section_gains_q20 = [
            u32::from_be_bytes([0, payload[0x517], payload[0x518], payload[0x519]]),
            u32::from_be_bytes([0, payload[0x51A], payload[0x51B], payload[0x51C]]),
            u32::from_be_bytes([0, payload[0x51D], payload[0x51E], payload[0x51F]]),
            u32::from_be_bytes([0, payload[0x520], payload[0x521], payload[0x522]]),
        ];
        let section_523 = payload[0x523];
        Some(Self {
            header_q20,
            key_gains_q20,
            section_flag_506,
            section_507,
            section_508,
            section_513,
            section_516,
            section_gains_q20,
            section_523,
        })
    }
}

/// Parsed Nord Sample Library 4 (`.nsmp4`) metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nsmp4Instrument {
    /// Container header information.
    pub header: CbinHeader,
    /// Instrument name (from `\x00hdr` chunk).
    pub name: String,
    /// Author / sound designer name.
    pub author: String,
    /// Byte 6 of every key's entry in the map table. EMPIRICAL (LLE): it is the first of the key's
    /// Unison neighbour keys ([`Self::unison`]), not its root; a table of zeros is filled with the
    /// zones' roots. Nothing plays from it.
    pub key_map: Vec<u8>,
    /// All active sample zones.
    pub zones: Vec<SampleZone>,
    /// All parsed stroke descriptors.
    pub strokes: Vec<SampleStroke>,
    /// Per-sample preset of the `\0sty` chunk, `None` when the chunk is missing or short.
    pub style: Option<SampleStyle>,
    /// Unison fields of the `\0map` chunk ([`super::sample_unison`]).
    pub unison: Option<SampleUnison>,
    /// The `\0sty` chunk begins `00 01`: Fast Atk keeps the start of this sample.
    /// EMPIRICAL: census of Factory Restore RevK v1.66 (195 `.nsmp4` files) by
    /// `tools/cbin_sample_verify.py`, which does not run this module: all 195
    /// `\0sty` chunks begin with `00 00` (132) or `00 01` (63); `tools/sample_loop_check.py`
    /// verified the Fast Atk start rule on 39 of 39 single-layer programs
    /// ([synth-sample-loop-words](../../../../docs/research/synth-sample-loop-words.md)).
    pub fast_atk_keeps_start: bool,
    /// Fine tune of the whole multisample, `\0map` bytes 3..6 as a signed 24-bit number in units
    /// of 1/3072 octave (1/256 semitone), positive = sharper. The ARM adds it to every zone's
    /// tune.
    /// EMPIRICAL: census of Factory Restore RevK v1.66 (195 `.nsmp4` files) by
    /// `tools/cbin_sample_verify.py`, which does not run this module: 4 of 195
    /// samples set `\0map` bytes `3..6` non-zero (`[-40, -25, 7, 40]`).
    /// EMPIRICAL (LLE, `tools/sample_pitch_census.py` with patched values -200, -40, -25, 0,
    /// 7, 40 and 200: the zone word moves by that many units within 0.05).
    /// ASSUMED: the width (bytes above 3 were not patched).
    pub fine_tune: i32,
    /// Category and subcategory from the 8-byte `\0cat` chunk (loader usage unknown; see [`Nsmp4Category`]).
    pub category: Option<Nsmp4Category>,
    /// Per-key values and section fields from `\0map` (read-only metadata; default audio unchanged).
    pub map_gains: Option<SampleMapGains>,
}

impl Nsmp4Instrument {
    /// Parses an `.nsmp4` file from raw binary slice.
    pub fn parse(bytes: &[u8]) -> Result<Self, CbinError> {
        let cbin = CbinFile::parse(bytes)?;
        if cbin.header.kind != CbinKind::SampleLibrary {
            return Err(CbinError::BitstreamError(
                "Expected nsmp kind for .nsmp4 file".to_string(),
            ));
        }

        let chunks = parse_nsmp_chunks(bytes)?;
        let mut name = String::new();
        let mut author = String::new();
        let mut key_map = vec![0u8; 128];
        let mut zones = Vec::new();
        let mut strokes = Vec::new();
        let mut style = None;
        let mut unison = None;
        let mut fast_atk_keeps_start = false;
        let mut fine_tune = 0;
        let mut category = None;
        let mut map_gains = None;

        for chunk in chunks {
            match &chunk.tag {
                b"\0sty" => {
                    style = SampleStyle::parse(chunk.payload);
                    fast_atk_keeps_start = chunk.payload.starts_with(&[0, 1]);
                }
                b"\0hdr" => {
                    let (n, a) = parse_hdr_chunk(chunk.payload);
                    name = n;
                    author = a;
                }
                b"\0cat" => {
                    category = Nsmp4Category::parse(chunk.payload);
                }
                b"\0map" => {
                    let (km, z) = parse_map_chunk(chunk.payload);
                    key_map = km;
                    zones = z;
                    fine_tune = parse_map_fine_tune(chunk.payload);
                    unison = SampleUnison::parse_chunk(chunk.chunk_id, chunk.payload);
                    map_gains = SampleMapGains::parse_chunk(chunk.chunk_id, chunk.payload);
                }
                b"\0stk" => {
                    if let Some(stroke) = parse_stk_chunk(&chunk) {
                        strokes.push(stroke);
                    }
                }
                _ => {}
            }
        }

        // Default name from kind if header string is missing
        if name.is_empty() {
            name = format!("Sample Bank {:#04x}", cbin.header.location_index);
        }

        // If direct map table was empty, synthesize from zones if available
        if key_map.iter().all(|&k| k == 0) && !zones.is_empty() {
            for zone in &zones {
                for note in zone.key_low..=zone.key_high {
                    if (note as usize) < key_map.len() {
                        key_map[note as usize] = zone.root_key;
                    }
                }
            }
        }

        Ok(Self {
            header: cbin.header,
            name,
            author,
            key_map,
            zones,
            strokes,
            style,
            unison,
            fast_atk_keeps_start,
            fine_tune,
            category,
            map_gains,
        })
    }

    /// Finds the best matching zone for a given MIDI note and velocity.
    #[must_use]
    pub fn find_zone(&self, note: u8, velocity: u8) -> Option<&SampleZone> {
        self.zones.iter().find(|z| z.matches(note, velocity))
    }
}

/// Parses big-endian tagged chunk hierarchy starting at offset 0x3C.
pub fn parse_nsmp_chunks(data: &[u8]) -> Result<Vec<NsmpChunk<'_>>, CbinError> {
    if data.len() < 0x3C {
        return Err(CbinError::TooShort {
            actual: data.len(),
            min: 0x3C,
        });
    }
    if &data[0x2C..0x30] != b"NSMP" {
        return Err(CbinError::BitstreamError(
            "Expected NSMP marker at offset 0x2C".into(),
        ));
    }

    let mut chunks = Vec::new();
    let mut pos = 0x3C;

    while pos < data.len() {
        let header_end = pos
            .checked_add(12)
            .ok_or_else(|| CbinError::BitstreamError("Chunk header offset overflow".into()))?;
        if header_end > data.len() {
            return Err(CbinError::BitstreamError(format!(
                "Truncated chunk header at offset {pos:#x}"
            )));
        }
        let tag = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
        let chunk_id =
            u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        let chunk_len =
            u32::from_be_bytes([data[pos + 8], data[pos + 9], data[pos + 10], data[pos + 11]])
                as usize;

        let payload_start = header_end;
        let payload_end = payload_start
            .checked_add(chunk_len)
            .ok_or_else(|| CbinError::BitstreamError("Chunk payload length overflow".into()))?;
        if payload_end > data.len() {
            return Err(CbinError::BitstreamError(format!(
                "Chunk payload out of bounds: end {payload_end} > total {}",
                data.len()
            )));
        }

        chunks.push(NsmpChunk {
            tag,
            chunk_id,
            length: chunk_len as u32,
            payload: &data[payload_start..payload_end],
        });

        pos = payload_end;
    }

    Ok(chunks)
}

fn parse_hdr_chunk(payload: &[u8]) -> (String, String) {
    if payload.len() < 32 {
        return (String::new(), String::new());
    }

    let mut name = String::new();
    if payload.len() >= 42 {
        let name_slice = &payload[10..42];
        let nul_pos = name_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(name_slice.len());
        name = String::from_utf8_lossy(&name_slice[..nul_pos])
            .trim()
            .to_string();
    }

    // EMPIRICAL: census of Factory Restore RevK v1.66 (195 `.nsmp4` files) by
    // `tools/cbin_sample_verify.py`, which does not run this module: every
    // `\0hdr` chunk is 112 bytes, `payload[72..76]` is zero in 195/195, `payload[76]` is non-zero
    // in 191/195, `payload[76..108]` is NUL-terminated printable ASCII (max len 13, 0 non-ASCII)
    // in 195/195, and `payload[108..112]` is zero in 195/195 (`docs/research/file-feature-gaps.md`).
    let mut author = String::new();
    if payload.len() >= 108 {
        let author_slice = &payload[76..108];
        let nul_pos = author_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(author_slice.len());
        author = String::from_utf8_lossy(&author_slice[..nul_pos])
            .trim()
            .to_string();
    }

    (name, author)
}

/// [`Nsmp4Instrument::fine_tune`]; `0` for a chunk too short to hold it.
fn parse_map_fine_tune(payload: &[u8]) -> i32 {
    payload
        .get(3..6)
        .map_or(0, |b| i32::from_be_bytes([b[0], b[1], b[2], 0]) >> 8)
}

fn parse_map_chunk(payload: &[u8]) -> (Vec<u8>, Vec<SampleZone>) {
    let mut key_map = vec![0u8; 128];
    let mut zones = Vec::new();

    if payload.len() >= 1286 {
        for (k, entry) in key_map.iter_mut().enumerate().take(128) {
            let offset = 6 + k * 10;
            *entry = payload[offset + 6];
        }
    }

    // VERIFIED: a `u16` record count at `0x524`, then 16-byte records from `0x526`
    // (`root, high, low, 0, 0, 0, 0, 1, stroke_id: u32, 0, vel_min, 0, vel_max`). On the 195
    // factory samples the count is the number of strokes and the ids are exactly theirs, stroke
    // 0 included, and on the census samples the ARM picks the zones these records give
    // (`docs/research/sample-pitch-census.md`).
    // Checked by `tests::no_factory_sample_has_velocity_layers` (record count and ids; the ARM zone
    // pick is not re-run).
    if let Some(count) = payload.get(0x524..0x526) {
        let count = usize::from(u16::from_be_bytes([count[0], count[1]]));
        let records = payload[0x526..].as_chunks::<16>().0.iter().take(count);
        // a bounded range: `zip` steps it once past the last record, which `0u16..` cannot after 65,535
        for (idx, rec) in (0..u16::MAX).zip(records) {
            zones.push(SampleZone {
                zone_index: idx,
                root_key: rec[0],
                key_high: rec[1],
                key_low: rec[2],
                stroke_id: u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]),
                vel_low: rec[13],
                vel_high: rec[15],
            });
        }
    }

    (key_map, zones)
}

fn parse_stk_chunk(chunk: &NsmpChunk<'_>) -> Option<SampleStroke> {
    if chunk.payload.len() < 4 {
        return None;
    }
    let stroke_id = u32::from_be_bytes([
        chunk.payload[0],
        chunk.payload[1],
        chunk.payload[2],
        chunk.payload[3],
    ]);
    let root_key = chunk.payload.get(5).copied().unwrap_or(60);
    let sample_rate = if chunk.payload.len() >= 8 {
        u16::from_be_bytes([chunk.payload[6], chunk.payload[7]])
    } else {
        0
    };
    let channels = chunk.payload.get(8).copied().unwrap_or(1).clamp(1, 2);
    Some(SampleStroke {
        stroke_id,
        chunk_id: chunk.chunk_id,
        payload_bytes: chunk.payload.len(),
        root_key,
        sample_rate,
        channels,
    })
}

/// Decodes a single `.nsmp4` `\0stk` chunk payload using the `CNSP` fixed-LPC bitstream codec.
pub fn decode_nsmp_stk_payload(payload: &[u8]) -> Result<Nsmp4DecodedStroke, CbinError> {
    if payload.len() < 0x44 {
        return Err(CbinError::BitstreamError(
            ".nsmp4 \\0stk payload shorter than 68-byte header".to_string(),
        ));
    }

    let stroke_id = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let root_key = payload[0x05];
    let sample_rate = u16::from_be_bytes([payload[0x06], payload[0x07]]);
    let channels = payload[0x08];
    if channels != 1 && channels != 2 {
        return Err(CbinError::BitstreamError(format!(
            "Unsupported .nsmp4 channel count: {channels}"
        )));
    }

    let w1 = u32::from_be_bytes([payload[0x12], payload[0x13], payload[0x14], payload[0x15]]);
    let w2 = u32::from_be_bytes([payload[0x1B], payload[0x1C], payload[0x1D], payload[0x1E]]);
    let w3 = u32::from_be_bytes([payload[0x24], payload[0x25], payload[0x26], payload[0x27]]);
    let decay = u16::from_be_bytes([payload[0x29], payload[0x2A]]);
    let gain_db = f32::from_be_bytes([payload[0x39], payload[0x3A], payload[0x3B], payload[0x3C]]);

    let mut p = 0x44usize;
    while p + 4 <= payload.len() && payload[p..p + 4] == [0, 0, 0, 0] {
        p += 4;
    }
    let hdr_end = p;
    let target_loop_rel = (w3 > w1).then(|| ((w3 - w1) as usize) * 4);

    let mut left = Vec::new();
    let mut right = (channels == 2).then(Vec::new);
    let mut hist_l = [0i64; 4];
    let mut hist_r = [0i64; 4];
    let mut loop_start: Option<usize> = None;
    let target_fast_rel = (w2 >= w1).then(|| ((w2 - w1) as usize) * 4);
    let mut fast_start: Option<usize> = None;

    while p + 4 <= payload.len() {
        // Last 4 bytes of `\0stk` hold the end-of-stream sentinel (`0x00800020` / `0x00800040`).
        if p + 4 == payload.len() {
            break;
        }

        if let Some(rel) = target_loop_rel {
            if loop_start.is_none() && (p - hdr_end) == rel {
                loop_start = Some(left.len());
            }
        }

        if target_fast_rel == Some(p - hdr_end) {
            fast_start = Some(left.len());
        }

        let w = u32::from_be_bytes([payload[p], payload[p + 1], payload[p + 2], payload[p + 3]]);
        p += 4;

        let ns = (w & 0x3FFF) as usize;
        let spc = if channels == 1 { ns } else { ns / 2 };
        let order = ((w >> 14) & 0x7) as u8;
        let nbits = ((w >> 19) & 0xF) + 1;

        if spc == 0 || order > 4 {
            return Err(CbinError::BitstreamError(format!(
                "Invalid .nsmp4 frame header word 0x{w:08x} (spc={spc}, order={order})"
            )));
        }

        let wpc = (spc * (nbits as usize)).div_ceil(32);
        let frame_bytes = wpc * (channels as usize) * 4;
        if p + frame_bytes > payload.len() {
            return Err(CbinError::BitstreamError(
                ".nsmp4 frame payload truncated before end of chunk".to_string(),
            ));
        }

        if channels == 1 {
            decode_nsmp_channel_words(
                &payload[p..p + frame_bytes],
                4,
                wpc,
                spc,
                order,
                nbits,
                &mut hist_l,
                &mut left,
            );
        } else {
            decode_nsmp_channel_words(
                &payload[p..p + frame_bytes],
                8,
                wpc,
                spc,
                order,
                nbits,
                &mut hist_l,
                &mut left,
            );
            if let Some(ref mut r_out) = right {
                decode_nsmp_channel_words(
                    &payload[p + 4..p + frame_bytes],
                    8,
                    wpc,
                    spc,
                    order,
                    nbits,
                    &mut hist_r,
                    r_out,
                );
            }
        }

        p += frame_bytes;
    }

    let total_frames = left.len();
    let looped = loop_start.filter(|&s3| s3 < total_frames);
    let decay_loop = looped.filter(|_| decay != 0).map(|s3| (s3, decay));
    let loop_start = looped.filter(|_| decay == 0);
    let loop_end = loop_start.map(|_| total_frames);

    Ok(Nsmp4DecodedStroke {
        stroke_id,
        root_key,
        sample_rate,
        channels,
        gain_db,
        left,
        right,
        loop_start,
        loop_end,
        decay_loop,
        tail_mode: payload[super::sample_tail::STK_TAIL_OFFSET],
        fast_start,
    })
}

#[inline]
pub(crate) fn fixed_lpc_predict(order: u8, hist: &[i64; 4]) -> i64 {
    match order {
        0 => 0,
        1 => hist[3],
        2 => 2 * hist[3] - hist[2],
        3 => 3 * hist[3] - 3 * hist[2] + hist[1],
        4 => 4 * hist[3] - 6 * hist[2] + 4 * hist[1] - hist[0],
        _ => 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_nsmp_channel_words(
    words_bytes: &[u8],
    stride: usize,
    wpc: usize,
    spc: usize,
    order: u8,
    nbits: u32,
    hist: &mut [i64; 4],
    out: &mut Vec<f32>,
) {
    let mut bit_buf: u64 = 0;
    let mut bits_avail: u32 = 0;
    let mut word_idx = 0usize;
    let mask = (1u64 << nbits) - 1;
    let sign_shift = 32 - nbits;

    out.reserve(spc);
    for _ in 0..spc {
        while bits_avail < nbits && word_idx < wpc {
            let off = word_idx * stride;
            let word = u32::from_be_bytes([
                words_bytes[off],
                words_bytes[off + 1],
                words_bytes[off + 2],
                words_bytes[off + 3],
            ]);
            bit_buf = (bit_buf << 32) | u64::from(word);
            bits_avail += 32;
            word_idx += 1;
        }
        bits_avail -= nbits;
        let raw = ((bit_buf >> bits_avail) & mask) as u32;
        if bits_avail > 0 {
            bit_buf &= (1u64 << bits_avail) - 1;
        } else {
            bit_buf = 0;
        }
        let residual = ((raw << sign_shift) as i32) >> sign_shift;
        let sample = fixed_lpc_predict(order, hist) + i64::from(residual);
        *hist = [hist[1], hist[2], hist[3], sample];
        out.push((sample as f32) / 8192.0);
    }
}

impl Nsmp4Instrument {
    /// Decodes all `\0stk` chunks from the original `.nsmp4` byte slice.
    pub fn decode_strokes(&self, bytes: &[u8]) -> Result<Vec<Nsmp4DecodedStroke>, CbinError> {
        decode_nsmp4_strokes(bytes)
    }
}

/// Decodes all `\0stk` chunks inside an `.nsmp4` byte slice into normalized PCM strokes.
pub fn decode_nsmp4_strokes(bytes: &[u8]) -> Result<Vec<Nsmp4DecodedStroke>, CbinError> {
    let chunks = parse_nsmp_chunks(bytes)?;
    let mut out = Vec::new();
    for chunk in chunks {
        if &chunk.tag == b"\0stk" {
            out.push(decode_nsmp_stk_payload(chunk.payload)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_nsmp4() -> Vec<u8> {
        // 48-byte CBIN header + 12-byte NSMP header prefix
        let mut data = vec![0u8; 48];
        data[0..4].copy_from_slice(b"CBIN");
        data[4..8].copy_from_slice(&1u32.to_le_bytes());
        data[8..12].copy_from_slice(b"nsmp");
        data[12..14].copy_from_slice(&12u16.to_le_bytes());
        data[14..16].copy_from_slice(&10u16.to_le_bytes());
        data[16..20].copy_from_slice(&458753u32.to_le_bytes());
        data[20..22].copy_from_slice(&410u16.to_le_bytes());
        data[24..28].copy_from_slice(&0x12345678u32.to_le_bytes());
        data[0x2c..0x30].copy_from_slice(b"NSMP");

        // 12 bytes of NSMP payload prefix (at 0x30..0x3c)
        data.extend_from_slice(&[
            0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x04, 0x00, 0x02, 0x00, 0x05,
        ]);

        // Chunk 1: \0hdr
        let hdr_name = b"Synthetic Kalimba\0";
        let mut hdr_payload = vec![0u8; 112];
        hdr_payload[10..10 + hdr_name.len()].copy_from_slice(hdr_name);
        data.extend_from_slice(b"\0hdr");
        data.extend_from_slice(&11u32.to_be_bytes());
        data.extend_from_slice(&(hdr_payload.len() as u32).to_be_bytes());
        data.extend_from_slice(&hdr_payload);

        // Chunk 2: \0map
        let mut map_payload = vec![0u8; 1576];
        map_payload[0..6].copy_from_slice(&[0x1a, 0x8d, 0xab, 0x00, 0x00, 0x00]);
        for k in 0..128 {
            let off = 6 + k * 10;
            map_payload[off + 6] = 60; // assign all to middle C root
            map_payload[off + 7] = 72;
        }
        // One zone record after the count at 0x524
        map_payload[0x524..0x526].copy_from_slice(&1u16.to_be_bytes());
        let p = 0x526;
        map_payload[p] = 60; // root
        map_payload[p + 1] = 72; // high
        map_payload[p + 2] = 48; // low
        map_payload[p + 8..p + 12].copy_from_slice(&1u32.to_be_bytes()); // stroke_id = 1
        map_payload[p + 13] = 1; // vel_min
        map_payload[p + 15] = 127; // vel_max

        data.extend_from_slice(b"\0map");
        data.extend_from_slice(&21u32.to_be_bytes());
        data.extend_from_slice(&(map_payload.len() as u32).to_be_bytes());
        data.extend_from_slice(&map_payload);

        // Chunk 3: \0stk
        let mut stk_payload = vec![0u8; 64];
        stk_payload[0..4].copy_from_slice(&1u32.to_be_bytes());
        data.extend_from_slice(b"\0stk");
        data.extend_from_slice(&11u32.to_be_bytes());
        data.extend_from_slice(&(stk_payload.len() as u32).to_be_bytes());
        data.extend_from_slice(&stk_payload);

        data
    }

    #[test]
    fn test_parse_synthetic_nsmp4() {
        let bytes = build_synthetic_nsmp4();
        let inst = Nsmp4Instrument::parse(&bytes).expect("valid synthetic nsmp4");
        assert_eq!(inst.name, "Synthetic Kalimba");
        assert_eq!(inst.zones.len(), 1);
        let zone = &inst.zones[0];
        assert_eq!(zone.root_key, 60);
        assert_eq!(zone.key_low, 48);
        assert_eq!(zone.key_high, 72);
        assert_eq!(zone.vel_low, 1);
        assert_eq!(zone.vel_high, 127);
        assert_eq!(zone.stroke_id, 1);
        assert_eq!(inst.strokes.len(), 1);
        assert_eq!(inst.strokes[0].stroke_id, 1);

        // Test zone lookup
        let hit = inst.find_zone(60, 100);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().root_key, 60);
        assert!(inst.find_zone(36, 100).is_none());
    }

    #[test]
    fn test_map_records_follow_the_count_and_stroke_zero_is_a_zone() {
        let mut map = vec![0u8; 0x526 + 16 * 3];
        map[0x524..0x526].copy_from_slice(&2u16.to_be_bytes());
        // two records; the third slot is past the count and is not read
        for (i, rec) in [
            [72u8, 108, 60, 0, 0, 0, 0, 1, 0, 0, 0, 7, 0, 1, 0, 127],
            [48, 59, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 100],
            [1, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 9, 0, 1, 0, 127],
        ]
        .iter()
        .enumerate()
        {
            map[0x526 + 16 * i..0x526 + 16 * (i + 1)].copy_from_slice(rec);
        }
        let (_, zones) = parse_map_chunk(&map);
        let got: Vec<_> = zones
            .iter()
            .map(|z| {
                (
                    z.root_key,
                    z.key_low,
                    z.key_high,
                    z.vel_low,
                    z.vel_high,
                    z.stroke_id,
                )
            })
            .collect();
        assert_eq!(got, [(72, 60, 108, 1, 127, 7), (48, 0, 59, 1, 100, 0)]);
    }

    #[test]
    fn the_map_fine_tune_is_a_signed_24_bit_number() {
        for (bytes, want) in [([0, 0, 40], 40), ([0xFF, 0xFF, 0xD8], -40), ([0, 0, 0], 0)] {
            let mut map = vec![0u8; 8];
            map[3..6].copy_from_slice(&bytes);
            assert_eq!(parse_map_fine_tune(&map), want);
        }
        assert_eq!(parse_map_fine_tune(&[0; 4]), 0, "short chunk");
    }

    #[test]
    fn test_a_forged_record_count_does_not_overflow_the_zone_index() {
        let mut map = vec![0u8; 0x526 + 16 * 65_536];
        map[0x524..0x526].copy_from_slice(&u16::MAX.to_be_bytes());
        let (_, zones) = parse_map_chunk(&map);
        assert_eq!(zones.len(), usize::from(u16::MAX));
        assert_eq!(zones.last().map(|z| z.zone_index), Some(u16::MAX - 1));
    }

    #[test]
    fn test_parse_reads_the_sty_chunk_preset() {
        let mut bytes = build_synthetic_nsmp4();
        assert_eq!(Nsmp4Instrument::parse(&bytes).unwrap().style, None);
        let mut sty = vec![0u8; 92];
        sty[3] = 3;
        sty[7] = 44;
        sty[79] = 30;
        bytes.extend_from_slice(b"\0sty");
        bytes.extend_from_slice(&17u32.to_be_bytes());
        bytes.extend_from_slice(&(sty.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&sty);
        let style = Nsmp4Instrument::parse(&bytes).unwrap().style.unwrap();
        assert_eq!(
            (
                style.amp_velocity,
                style.release_knob,
                style.vibrato_rate_raw
            ),
            (3, 30, 43)
        );
    }

    #[test]
    fn test_parse_hdr_chunk_reads_author_at_offset_76() {
        let mut hdr_payload = vec![0u8; 112];
        let name = b"Synthetic Synth\0";
        hdr_payload[10..10 + name.len()].copy_from_slice(name);
        // Offset 74..76 is zero in all 195 factory .nsmp4 files; author text starts at +76.
        let author = b"Nord Sound Designer\0";
        hdr_payload[76..76 + author.len()].copy_from_slice(author);
        let (parsed_name, parsed_author) = parse_hdr_chunk(&hdr_payload);
        assert_eq!(parsed_name, "Synthetic Synth");
        assert_eq!(parsed_author, "Nord Sound Designer");
    }

    #[test]
    fn test_rejects_wrong_container_kind() {
        let mut bytes = build_synthetic_nsmp4();
        bytes[8..12].copy_from_slice(b"ns4p");
        assert!(Nsmp4Instrument::parse(&bytes).is_err());
    }

    #[test]
    fn test_rejects_truncated_chunk_header() {
        let mut bytes = build_synthetic_nsmp4();
        bytes.extend_from_slice(b"tail");
        assert!(parse_nsmp_chunks(&bytes).is_err());
    }

    #[test]
    fn test_rejects_chunk_payload_out_of_bounds() {
        let mut bytes = build_synthetic_nsmp4();
        let last_chunk = bytes.len() - 64 - 12;
        bytes[last_chunk + 8..last_chunk + 12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(parse_nsmp_chunks(&bytes).is_err());
    }

    #[test]
    fn test_rejects_missing_nsmp_marker() {
        let mut bytes = build_synthetic_nsmp4();
        bytes[0x2c..0x30].copy_from_slice(b"NOPE");
        assert!(parse_nsmp_chunks(&bytes).is_err());
    }

    fn pack_msb_words(residuals: &[i32], nbits: u32) -> Vec<u32> {
        let spc = residuals.len();
        let wpc = (spc * (nbits as usize)).div_ceil(32);
        let mask = (1u32 << nbits) - 1;
        let mut words = Vec::with_capacity(wpc);
        let mut acc: u64 = 0;
        let mut bits = 0u32;
        for &r in residuals {
            let masked = (r as u32) & mask;
            acc = (acc << nbits) | u64::from(masked);
            bits += nbits;
            while bits >= 32 {
                bits -= 32;
                words.push((acc >> bits) as u32);
                acc &= if bits > 0 { (1u64 << bits) - 1 } else { 0 };
            }
        }
        if bits > 0 {
            words.push((acc << (32 - bits)) as u32);
        }
        while words.len() < wpc {
            words.push(0);
        }
        words
    }

    fn encode_lpc_residuals(samples: &[i32], order: u8, hist: &mut [i64; 4]) -> Vec<i32> {
        let mut out = Vec::with_capacity(samples.len());
        for &s in samples {
            let pred = fixed_lpc_predict(order, hist);
            let res = i64::from(s) - pred;
            out.push(res as i32);
            *hist = [hist[1], hist[2], hist[3], i64::from(s)];
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn build_stk_with_frames(
        stroke_id: u32,
        root_key: u8,
        sample_rate: u16,
        channels: u8,
        gain_db: f32,
        sustained: bool,
        frames: &[(u8, u32, Vec<i32>, Vec<i32>)],
        loop_frame_idx: Option<usize>,
    ) -> Vec<u8> {
        let mut payload = vec![0u8; 0x44 + 8]; // includes two 0x0000_0000 padding words
        payload[0..4].copy_from_slice(&stroke_id.to_be_bytes());
        payload[0x05] = root_key;
        payload[0x06..0x08].copy_from_slice(&sample_rate.to_be_bytes());
        payload[0x08] = channels;
        let w1: u32 = 0x1000;
        payload[0x12..0x16].copy_from_slice(&w1.to_be_bytes());
        if !sustained {
            payload[0x29] = 0x11;
            payload[0x2A] = 0x18;
        }
        payload[0x39..0x3D].copy_from_slice(&gain_db.to_be_bytes());

        let hdr_end = payload.len();
        let mut hist_l = [0i64; 4];
        let mut hist_r = [0i64; 4];

        for (idx, (order, nbits, l_samps, r_samps)) in frames.iter().enumerate() {
            if loop_frame_idx == Some(idx) {
                let w3 = w1 + ((payload.len() - hdr_end) / 4) as u32;
                payload[0x24..0x28].copy_from_slice(&w3.to_be_bytes());
            }
            let spc = l_samps.len();
            let ns = if channels == 1 { spc } else { spc * 2 };
            let loop_seek_bit = u32::from(loop_frame_idx == Some(idx)) << 18;
            let ctrl = (ns as u32 & 0x3FFF)
                | (u32::from(*order) << 14)
                | loop_seek_bit
                | ((*nbits - 1) << 19);
            payload.extend_from_slice(&ctrl.to_be_bytes());

            let res_l = encode_lpc_residuals(l_samps, *order, &mut hist_l);
            let words_l = pack_msb_words(&res_l, *nbits);
            if channels == 1 {
                for w in words_l {
                    payload.extend_from_slice(&w.to_be_bytes());
                }
            } else {
                let res_r = encode_lpc_residuals(r_samps, *order, &mut hist_r);
                let words_r = pack_msb_words(&res_r, *nbits);
                for (wl, wr) in words_l.iter().zip(words_r.iter()) {
                    payload.extend_from_slice(&wl.to_be_bytes());
                    payload.extend_from_slice(&wr.to_be_bytes());
                }
            }
        }

        // EOF sentinel (4 bytes)
        let sentinel: u32 = if channels == 1 {
            0x0080_0020
        } else {
            0x0080_0040
        };
        payload.extend_from_slice(&sentinel.to_be_bytes());
        payload
    }

    #[test]
    fn test_decode_nsmp_mono_all_lpc_orders_and_sustain_loop() {
        let f0 = vec![10, 20, 35, 55, 80, 110]; // order 0
        let f1 = vec![112, 115, 117, 118, 120, 121]; // order 1
        let f2 = vec![122, 123, 124, 125, 126, 127]; // order 2
        let f3 = vec![129, 132, 136, 141, 147, 154]; // order 3
        let f4 = vec![162, 171, 181, 192, 204, 217]; // order 4 (loop starts here)
        let frames = vec![
            (0u8, 8u32, f0.clone(), Vec::new()),
            (1, 4, f1.clone(), Vec::new()),
            (2, 4, f2.clone(), Vec::new()),
            (3, 5, f3.clone(), Vec::new()),
            (4, 6, f4.clone(), Vec::new()),
        ];

        let stk = build_stk_with_frames(7, 60, 35_002, 1, 3.0, true, &frames, Some(4));
        let decoded = decode_nsmp_stk_payload(&stk).expect("decode mono nsmp4");
        assert_eq!(decoded.stroke_id, 7);
        assert_eq!(decoded.root_key, 60);
        assert_eq!(decoded.sample_rate, 35_002);
        assert_eq!(decoded.channels, 1);
        assert!((decoded.gain_db - 3.0).abs() < 1e-5);
        assert!(decoded.right.is_none());
        assert_eq!(decoded.loop_start, Some(24));
        assert_eq!(decoded.loop_end, Some(30));

        let expected: Vec<i32> = [f0, f1, f2, f3, f4].concat();
        assert_eq!(decoded.left.len(), expected.len());
        for (got, exp) in decoded.left.iter().zip(expected.iter()) {
            let exp_f = (*exp as f32) / 8192.0;
            assert!((got - exp_f).abs() < 1e-6);
        }
    }

    #[test]
    fn the_fast_attack_start_is_the_frame_at_w2_unless_the_sty_chunk_keeps_the_start() {
        let frames: Vec<_> = (0..3)
            .map(|_| (0u8, 8u32, vec![1, 2, 3, 4, 5, 6], Vec::new()))
            .collect();
        let mut stk = build_stk_with_frames(1, 60, 35_002, 1, 0.0, true, &frames, Some(2));
        // one header word and two data words a frame: the second frame starts at word 3
        stk[0x1B..0x1F].copy_from_slice(&(0x1000u32 + 3).to_be_bytes());
        assert_eq!(decode_nsmp_stk_payload(&stk).unwrap().fast_start, Some(6));

        let load = |sty: &[u8]| {
            let mut bytes = build_synthetic_nsmp4();
            let cut = bytes.windows(4).rposition(|w| w == b"\0stk").unwrap();
            bytes.truncate(cut);
            for (tag, payload) in [(b"\0sty", sty), (b"\0stk", stk.as_slice())] {
                bytes.extend_from_slice(tag);
                bytes.extend_from_slice(&11u32.to_be_bytes());
                bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
                bytes.extend_from_slice(payload);
            }
            let sound = crate::synth::SynthSampleSound::from_nsmp4_bytes(&bytes).unwrap();
            sound.zones[0].fast_start
        };
        assert_eq!(load(&[0, 0, 0, 2]), Some(6));
        assert_eq!(load(&[0, 1, 1, 2]), Some(0));
    }

    #[test]
    fn a_stroke_with_a_decay_field_keeps_its_loop_apart_from_the_sustain_loop() {
        let frames: Vec<_> = (0..3)
            .map(|_| (0u8, 8u32, vec![1, 2, 3, 4, 5, 6], Vec::new()))
            .collect();
        let stk = build_stk_with_frames(1, 60, 35_002, 1, 0.0, false, &frames, Some(2));
        let decoded = decode_nsmp_stk_payload(&stk).unwrap();
        assert_eq!((decoded.loop_start, decoded.loop_end), (None, None));
        assert_eq!(decoded.decay_loop, Some((12, 0x1118)));
        let held = build_stk_with_frames(1, 60, 35_002, 1, 0.0, true, &frames, Some(2));
        let decoded = decode_nsmp_stk_payload(&held).unwrap();
        assert_eq!((decoded.loop_start, decoded.decay_loop), (Some(12), None));
    }

    #[test]
    fn test_decode_nsmp_stereo_oneshot_roundtrip() {
        let l0 = vec![12, 24, 36, 48, 60, 72, 84, 96];
        let r0 = vec![-12, -24, -36, -48, -60, -72, -84, -96];
        let l1 = vec![108, 120, 132, 144, 156, 168];
        let r1 = vec![-108, -120, -132, -144, -156, -168];
        let frames = vec![
            (1u8, 8u32, l0.clone(), r0.clone()),
            (2, 6, l1.clone(), r1.clone()),
        ];

        let stk = build_stk_with_frames(9, 64, 34_800, 2, -2.5, false, &frames, Some(1));
        let decoded = decode_nsmp_stk_payload(&stk).expect("decode stereo nsmp4");
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.sample_rate, 34_800);
        assert_eq!(decoded.loop_start, None);
        assert_eq!(decoded.loop_end, None);

        let exp_l: Vec<i32> = [l0, l1].concat();
        let exp_r: Vec<i32> = [r0, r1].concat();
        let got_r = decoded.right.as_ref().expect("stereo right channel");
        assert_eq!(decoded.left.len(), exp_l.len());
        assert_eq!(got_r.len(), exp_r.len());
        for ((gl, gr), (el, er)) in decoded
            .left
            .iter()
            .zip(got_r.iter())
            .zip(exp_l.iter().zip(exp_r.iter()))
        {
            assert!((*gl - (*el as f32) / 8192.0).abs() < 1e-6);
            assert!((*gr - (*er as f32) / 8192.0).abs() < 1e-6);
        }
    }

    #[test]
    fn test_decode_nsmp_rejects_short_or_corrupt_chunks() {
        assert!(decode_nsmp_stk_payload(&[0u8; 32]).is_err());

        let mut bad_ch = vec![0u8; 0x48];
        bad_ch[0x08] = 3;
        assert!(decode_nsmp_stk_payload(&bad_ch).is_err());
    }

    #[test]
    fn test_parse_cat_chunk_reads_category_and_subcategory() {
        let mut bytes = build_synthetic_nsmp4();
        let payload = [0x0Cu8, 0x02, 0, 0, 0, 0, 0, 0];
        bytes.extend_from_slice(b"\0cat");
        bytes.extend_from_slice(&7u32.to_be_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&payload);

        let inst = Nsmp4Instrument::parse(&bytes).expect("valid synthetic nsmp4 with cat");
        assert_eq!(
            inst.category,
            Some(Nsmp4Category {
                category: 12,
                subcategory: 2,
            })
        );
        assert_eq!(Nsmp4Category::parse(&[1]), None);
    }

    #[test]
    fn test_cat_tag_scan_v166() {
        let path = std::env::var_os("NS4_ARM_CODE_166")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/fw_unpacked/bank0_CODE.bin")
            });
        let Ok(code) = std::fs::read(&path) else {
            nord_testskip::skip(format_args!("no {}", path.display()));
            return;
        };
        if code.len() != 5_499_504 {
            nord_testskip::skip(format_args!(
                "{} is not OS v1.66 bank0_CODE",
                path.display()
            ));
            return;
        }
        let needle = b"tac\0";
        let hits: Vec<usize> = code
            .windows(needle.len())
            .enumerate()
            .filter_map(|(i, w)| (w == needle).then_some(0xC000_0000 + i))
            .collect();
        assert_eq!(hits.len(), 235);
        assert_eq!(hits.first().copied(), Some(0xC001_64C8));
        assert_eq!(hits.last().copied(), Some(0xC004_8224));
        assert_eq!(hits.iter().filter(|&&a| a >= 0xC00A_0000).count(), 0);
    }

    #[test]
    fn test_cat_chunk_factory_bank_bijection() {
        const BACKUP_NAME: &str = "Nord Stage 4 Factory Restore RevK v1.66.ns4b";
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference")
                    .join(BACKUP_NAME)
            });
        if !path.is_file() {
            nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).expect("open backup");
        let mut file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let entries = archive.entries_with_ext(".nsmp4");
        assert_eq!(entries.len(), 195);
        let mut pair_to_folder: std::collections::BTreeMap<(u8, u8), String> =
            std::collections::BTreeMap::new();
        let mut folder_to_pair: std::collections::BTreeMap<String, (u8, u8)> =
            std::collections::BTreeMap::new();
        for entry in entries {
            let bytes = archive
                .read_entry(&mut file, &entry.name)
                .expect("read nsmp4 entry");
            let chunks = parse_nsmp_chunks(&bytes).expect("parse nsmp chunks");
            let cat_chunks: Vec<_> = chunks.iter().filter(|c| &c.tag == b"\0cat").collect();
            assert_eq!(cat_chunks.len(), 1, "{}", entry.name);
            let cat = cat_chunks[0];
            assert_eq!(cat.chunk_id, 7, "{}", entry.name);
            assert_eq!(cat.payload.len(), 8, "{}", entry.name);
            assert_eq!(&cat.payload[2..8], &[0u8; 6], "{}", entry.name);
            let pair = (cat.payload[0], cat.payload[1]);
            let folder = entry
                .name
                .rsplit_once('/')
                .map(|(dir, _)| dir.to_string())
                .unwrap_or_default();
            if let Some(prev) = pair_to_folder.insert(pair, folder.clone()) {
                assert_eq!(prev, folder, "pair {pair:?} shared by two folders");
            }
            if let Some(prev) = folder_to_pair.insert(folder.clone(), pair) {
                assert_eq!(prev, pair, "folder {folder} has two cat pairs");
            }
        }
        assert_eq!(pair_to_folder.len(), 15);
        assert_eq!(folder_to_pair.len(), 15);
    }

    #[test]
    fn test_parse_map_gains_reads_key_values_and_section_fields() {
        let mut payload = vec![0u8; 0x524];
        // Header 24-bit word at 0..3
        payload[0..3].copy_from_slice(&[0x14, 0x24, 0x8F]);
        // Key 0: unity 0x100000; Key 60: 0x080000; Key 61: negative signed 24-bit (-1)
        payload[6..9].copy_from_slice(&[0x10, 0x00, 0x00]);
        payload[6 + 60 * 10..6 + 60 * 10 + 3].copy_from_slice(&[0x08, 0x00, 0x00]);
        payload[6 + 61 * 10..6 + 61 * 10 + 3].copy_from_slice(&[0xFF, 0xFF, 0xFF]);
        // Bytes 3..5 of key 60 are non-zero (skipped by ARM loader)
        payload[6 + 60 * 10 + 3..6 + 60 * 10 + 6].copy_from_slice(&[0x12, 0x34, 0x56]);
        // Section bytes 0x506..0x523
        payload[0x506] = 2; // clamped to 1
        payload[0x507] = 108; // unsigned threshold key (ldrb at 0xC01E55CC)
        payload[0x508..0x510].copy_from_slice(&[0, 1, 0, 2, 0, 3, 0, 4]);
        payload[0x513..0x516].copy_from_slice(&[2, 3, (-1i8) as u8]);
        payload[0x516] = 5;
        payload[0x517..0x51A].copy_from_slice(&[0x08, 0x04, 0xDD]);
        payload[0x51A..0x51D].copy_from_slice(&[0x07, 0x00, 0x00]);
        payload[0x51D..0x520].copy_from_slice(&[0x06, 0x00, 0x00]);
        payload[0x520..0x523].copy_from_slice(&[0x10, 0x00, 0x00]);
        payload[0x523] = 2;

        let gains = SampleMapGains::parse(&payload).expect("valid map payload");
        assert_eq!(gains.header_q20, 0x14_24_8F);
        assert_eq!(gains.key_gains_q20[0], 0x10_00_00);
        assert_eq!(gains.key_gains_q20[60], 0x08_00_00);
        assert_eq!(gains.key_gains_q20[61], -1);
        assert_eq!(gains.section_flag_506, 1);
        assert_eq!(gains.section_507, 108);
        assert_eq!(gains.section_508, [1, 2, 3, 4]);
        assert_eq!(gains.section_513, [2, 3, -1]);
        assert_eq!(gains.section_516, 5);
        assert_eq!(
            gains.section_gains_q20,
            [0x08_04_DD, 0x07_00_00, 0x06_00_00, 0x10_00_00]
        );
        assert_eq!(gains.section_523, 2);
        assert!(SampleMapGains::parse(&payload[..0x523]).is_none());
    }

    #[test]
    fn test_map_gains_version_gate_and_wiring() {
        let make = |version: u32| {
            let mut data = vec![0u8; 0x3C];
            data[0..4].copy_from_slice(b"CBIN");
            data[4..8].copy_from_slice(&1u32.to_le_bytes());
            data[8..12].copy_from_slice(b"nsmp");
            data[0x2C..0x30].copy_from_slice(b"NSMP");
            let mut payload = vec![0u8; 0x524];
            payload[0x507] = 96;
            payload[0x517..0x51A].copy_from_slice(&[0x08, 0x04, 0xDD]);
            data.extend_from_slice(b"\0map");
            data.extend_from_slice(&version.to_be_bytes());
            data.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            data.extend_from_slice(&payload);
            data
        };
        let v21 = Nsmp4Instrument::parse(&make(21)).expect("valid v21 nsmp4");
        let gains = v21.map_gains.expect("v21 populates map_gains");
        assert_eq!(gains.section_507, 96);
        assert_eq!(gains.section_gains_q20[0], 0x08_04_DD);

        let v22 = Nsmp4Instrument::parse(&make(22)).expect("valid v22 nsmp4");
        assert_eq!(v22.map_gains, None);
    }

    #[test]
    fn test_map_gains_arm_offsets_v166() {
        let path = std::env::var_os("NS4_ARM_CODE_166")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/fw_unpacked/bank0_CODE.bin")
            });
        let Ok(code) = std::fs::read(&path) else {
            nord_testskip::skip(format_args!("no {}", path.display()));
            return;
        };
        if code.len() != 5_499_504 {
            nord_testskip::skip(format_args!(
                "{} is not OS v1.66 bank0_CODE",
                path.display()
            ));
            return;
        }
        let word = |addr: usize| -> u32 {
            let off = addr - 0xC000_0000;
            u32::from_le_bytes(code[off..off + 4].try_into().unwrap())
        };
        // Helper predicates for ARM data/mem encodings (no firmware bytes embedded).
        let is_add_imm = |w: u32, rn: u32, rd: u32, expected: u32| -> bool {
            let is_add = (w >> 21) & 0xF == 4 && (w >> 25) & 7 == 1;
            let rot = ((w >> 8) & 0xF) * 2;
            let imm = (w & 0xFF).rotate_right(rot);
            is_add && ((w >> 16) & 0xF) == rn && ((w >> 12) & 0xF) == rd && imm == expected
        };
        let is_imm12_mem = |w: u32, is_load: bool, is_byte: bool, rn: u32, off: i32| -> bool {
            let kind_ok = (w >> 26) & 3 == 1 && (w >> 25) & 1 == 0;
            let load_ok = ((w >> 20) & 1 == 1) == is_load;
            let byte_ok = ((w >> 22) & 1 == 1) == is_byte;
            let up = (w >> 23) & 1 == 1;
            let mag = (w & 0xFFF) as i32;
            let signed = if up { mag } else { -mag };
            kind_ok && load_ok && byte_ok && ((w >> 16) & 0xF) == rn && signed == off
        };
        let is_misc_mem = |w: u32, rn: u32, op_bits: u32, off: i32| -> bool {
            let imm_mode = (w >> 25) & 7 == 0
                && (w >> 22) & 1 == 1
                && ((w >> 4) & 1 == 1)
                && ((w >> 7) & 1 == 1);
            let up = (w >> 23) & 1 == 1;
            let mag = ((((w >> 8) & 0xF) << 4) | (w & 0xF)) as i32;
            let signed = if up { mag } else { -mag };
            let op = (w >> 5) & 3;
            let lbit = (w >> 20) & 1;
            imm_mode && ((w >> 16) & 0xF) == rn && ((lbit << 2) | op) == op_bits && signed == off
        };

        // Loader: 0x506 clamped -> [r9, #0x27C]; 0x507 -> strb [r5, #0x2A0]! (sets r5 = obj+0x2A0)
        assert!(is_imm12_mem(word(0xC01D_85C8), true, true, 3, -0x108));
        assert!(is_imm12_mem(word(0xC01D_85DC), false, false, 9, 0x27C));
        assert!(is_misc_mem(word(0xC01D_8604), 2, 0b110, 0)); // ldrsb r3, [r2]
        assert!(is_imm12_mem(word(0xC01D_8610), false, true, 5, 0x2A0));
        assert_eq!((word(0xC01D_8610) >> 21) & 1, 1, "strb writeback sets r5");
        // Loader: 0x508..0x50F -> strh at +0x2A2, +0x2A4, +0x2A6, +0x28E
        assert!(is_misc_mem(word(0xC01D_8620), 5, 0b001, 2)); // strh [r5, #2] -> +0x2A2
        assert!(is_add_imm(word(0xC01D_861C), 9, 4, 0x2A4));
        assert!(is_misc_mem(word(0xC01D_862C), 4, 0b001, 0)); // strh [r4] -> +0x2A4
        assert!(is_misc_mem(word(0xC01D_8638), 4, 0b001, 2)); // strh [r4, #2] -> +0x2A6
        assert!(is_add_imm(word(0xC01D_8644), 9, 3, 0x28C));
        assert!(is_misc_mem(word(0xC01D_8648), 3, 0b001, 2)); // strh [r3, #2] -> +0x28E
                                                              // Loader: 0x513..0x516 -> strb at +0x2C0, +0x2C1, +0x2C2, +0x290
        assert!(is_imm12_mem(word(0xC01D_8800), false, true, 9, 0x2C0));
        assert!(is_imm12_mem(word(0xC01D_882C), false, true, 9, 0x2C1));
        assert!(is_imm12_mem(word(0xC01D_8858), false, true, 9, 0x2C2));
        assert!(is_imm12_mem(word(0xC01D_8888), false, true, 9, 0x290));
        // Loader: 0x517/0x51A/0x51D/0x520 -> strd at +0x2C8, +0x2D0, +0x2D8, +0x298
        assert!(is_add_imm(word(0xC01D_8894), 9, 4, 0x2D0));
        assert!(is_misc_mem(word(0xC01D_88DC), 4, 0b011, -8)); // +0x2C8
        assert!(is_misc_mem(word(0xC01D_892C), 4, 0b011, 0)); // +0x2D0
        assert!(is_add_imm(word(0xC01D_897C), 9, 3, 0x2E0));
        assert!(is_misc_mem(word(0xC01D_8980), 3, 0b011, -8)); // +0x2D8
        assert!(is_misc_mem(word(0xC01D_89D0), 5, 0b011, -8)); // r5 = obj+0x2A0 -> +0x298!
                                                               // Loader: 0x523 -> str at +0x288
        assert!(is_imm12_mem(word(0xC01D_8A00), false, false, 9, 0x288));

        // Unison builder reads: +0x288, +0x27C, +0x2A0 (unsigned ldrb), +0x2C8/+0x2D0/+0x2D8
        assert!(is_imm12_mem(word(0xC01E_54BC), true, false, 5, 0x288));
        assert!(is_imm12_mem(word(0xC01E_54E8), true, false, 5, 0x27C));
        assert!(is_imm12_mem(word(0xC01E_55CC), true, true, 5, 0x2A0));
        assert!(is_add_imm(word(0xC01E_5524), 5, 3, 0x2D0));
        assert!(is_misc_mem(word(0xC01E_5528), 3, 0b010, -8)); // ldrd +0x2C8
        assert!(is_add_imm(word(0xC01E_5924), 5, 3, 0x2D0));
        assert!(is_misc_mem(word(0xC01E_5928), 3, 0b010, 0)); // ldrd +0x2D0
        assert!(is_add_imm(word(0xC01E_58CC), 5, 3, 0x2E0));
        assert!(is_misc_mem(word(0xC01E_58D0), 3, 0b010, -8)); // ldrd +0x2D8
                                                               // Unison builder detunes: +0x2A2, +0x28E, +0x2A6, +0x2A4
        assert!(is_misc_mem(word(0xC01E_5534), 3, 0b101, 2)); // ldrh +0x2A2
        assert!(is_misc_mem(word(0xC01E_5554), 5, 0b101, 2)); // ldrh +0x28E
        assert!(is_misc_mem(word(0xC01E_58DC), 3, 0b101, 2)); // ldrh +0x2A6
        assert!(is_misc_mem(word(0xC01E_5934), 3, 0b101, 0)); // ldrh +0x2A4

        // +0x7D0 scan in 0xC01C0000..0xC01F5000: only init, load, clear (and no literal 0x7D0).
        let mut refs_7d0 = Vec::new();
        let mut lit_7d0 = 0usize;
        for addr in (0xC01C_0000..0xC01F_5000).step_by(4) {
            let w = word(addr);
            if w == 0x7D0 {
                lit_7d0 += 1;
            }
            let is_add = (w >> 21) & 0xF == 4 && (w >> 25) & 7 == 1;
            let rot = ((w >> 8) & 0xF) * 2;
            let imm = (w & 0xFF).rotate_right(rot);
            if is_add && imm == 0x7D0 {
                refs_7d0.push(addr);
            }
        }
        assert_eq!(lit_7d0, 0);
        assert_eq!(refs_7d0, vec![0xC01D_7078, 0xC01D_7DD8, 0xC01D_B034]);
    }
}
