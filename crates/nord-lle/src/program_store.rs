//! Puts one program of the user's `.ns4b` backup into the ARM0 program store (the 256 KB image of
//! the four I2C EEPROMs, `Arm0::boot`'s `eeprom`). Bean `ns4-pyqg`, `docs/specs/lle-io.md`.
//!
//! The store record holds the bytes `0x2C..` of the `.ns4p` file under the same CRC-32, so no
//! program field is decoded. The image is built from a **template** the user made locally with
//! `tools/arm_store.py store` (one stored program). No location is written anywhere in it: the
//! boot places the records in file id order, so [`with_programs`] fills the slots from the first
//! one (`A:11`, `A:12`, ...). A slot with a gap in front of it cannot be built. Template and
//! result are firmware-derived: keep them under `target/`, never in git.

use nord_core::cbin::crc32::crc32;
use nord_core::cbin::{CbinFile, CbinKind, Ns4BackupArchive, SlotIndex, CHECKSUM_START};
use std::path::Path;

/// VERIFIED (`tools/arm_store.py`, `docs/research/arm-oled-render.md` s13): four 64 KB devices.
/// Checked by `tests/panel_display_fw.rs`.
pub const IMAGE_BYTES: usize = 0x4_0000;
/// VERIFIED (same source): volume magic, first record cluster, cluster size, cluster header
/// `01 00 <index> 00`.
/// Checked by
/// `several_stored_programs_are_found_in_record_order`.
const VOLUME_MAGIC: u32 = 0x99F8_B879;
const FIRST: usize = 0x40;
const CLUSTER: usize = 0x80;
const HEADER: usize = 4;
const PAYLOAD: usize = CLUSTER - HEADER;
/// VERIFIED (same source): record stream `size u32`, `crc u32`, name (24), tag `p4sn`, 4 bytes,
/// 4 bytes, body (824); `size` counts from the name to the end of the body.
/// Checked by
/// `several_stored_programs_are_found_in_record_order`.
const NAME: usize = 8;
const NAME_BYTES: usize = TAG - NAME;
const TAG: usize = 32;
/// ASSUMED: the word at stream `+40` is the program category (`0x11` in the stored default
/// program, the header field `0x10` of a `.ns4p`). A Store of a program with another category
/// would confirm it.
const CATEGORY: usize = 40;
const BODY: usize = 44;
const BODY_BYTES: usize = 824;
const STREAM: usize = BODY + BODY_BYTES;
/// Clusters of one record.
const RECORD_CLUSTERS: usize = STREAM.div_ceil(PAYLOAD);
/// Records that fit the first device. VERIFIED: the arithmetic of the sizes above; the firmware
/// shows the last one
/// (`several_stored_programs_are_found_in_record_order`; the count itself is pinned by
/// `several_programs_are_records_with_ids_from_one_back_to_back`). Records on the other devices are
/// not tried.
pub const MAX_PROGRAMS: usize = (0x1_0000 - FIRST) / (RECORD_CLUSTERS * CLUSTER);

/// Image offset of stream byte `at` of record `record`.
fn cluster_of(record: usize, at: usize) -> usize {
    FIRST + (record * RECORD_CLUSTERS + at / PAYLOAD) * CLUSTER + HEADER + at % PAYLOAD
}

fn read_record(image: &[u8]) -> Result<[u8; STREAM], String> {
    if image.len() != IMAGE_BYTES {
        return Err(format!(
            "store template: {} bytes, expected {IMAGE_BYTES}",
            image.len()
        ));
    }
    if image[..4] != VOLUME_MAGIC.to_le_bytes() {
        return Err("store template: no program volume".into());
    }
    for index in 0..RECORD_CLUSTERS {
        let at = FIRST + index * CLUSTER;
        if image[at..at + HEADER] != [1, 0, index as u8, 0] {
            return Err(format!(
                "store template: cluster {index} is not in the record"
            ));
        }
    }
    let mut stream = [0; STREAM];
    for (i, b) in stream.iter_mut().enumerate() {
        *b = image[cluster_of(0, i)];
    }
    let word = |at: usize| u32::from_le_bytes(stream[at..at + 4].try_into().unwrap());
    if word(0) as usize != STREAM - NAME
        || &stream[TAG..TAG + 4] != b"p4sn"
        || word(4) != crc32(&stream[BODY..])
    {
        return Err("store template: the first record is not a program".into());
    }
    Ok(stream)
}

/// Name of the program stored at the first record of `image`.
pub fn stored_name(image: &[u8]) -> Result<String, String> {
    let s = read_record(image)?;
    let name = &s[NAME..NAME + NAME_BYTES];
    let end = name.iter().position(|&b| b == 0).unwrap_or(NAME_BYTES);
    Ok(name[..end].iter().map(|&b| b as char).collect())
}

/// The record stream of the `.ns4p` in `ns4p`, shown as `name`, on the header of `base`.
fn record(mut base: [u8; STREAM], name: &str, ns4p: &[u8]) -> Result<[u8; STREAM], String> {
    let file = CbinFile::parse(ns4p).map_err(|e| e.to_string())?;
    if file.header.kind != CbinKind::Program || ns4p.len() != CHECKSUM_START + BODY_BYTES {
        return Err("not a .ns4p program".into());
    }
    if !file.checksum_ok() {
        return Err("the .ns4p checksum does not match its content".into());
    }
    base[4..8].copy_from_slice(&file.header.checksum.to_le_bytes());
    base[NAME..NAME + NAME_BYTES].fill(0);
    for (b, c) in base[NAME..NAME + NAME_BYTES - 1]
        .iter_mut()
        .zip(name.chars())
    {
        *b = u8::try_from(u32::from(c)).unwrap_or(b'?');
    }
    base[CATEGORY..CATEGORY + 4].copy_from_slice(&file.header.category_id.to_le_bytes());
    base[BODY..].copy_from_slice(&ns4p[CHECKSUM_START..]);
    Ok(base)
}

/// `template` holding `programs` (`(name, .ns4p bytes)`) as records with file ids `1..`, which the
/// boot shows from slot `A:11` on. A name is Latin-1, cut to 23 bytes, other characters become
/// `?`. At most [`MAX_PROGRAMS`].
pub fn with_programs(template: &[u8], programs: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let base = read_record(template)?;
    if programs.is_empty() || programs.len() > MAX_PROGRAMS {
        return Err(format!(
            "1 to {MAX_PROGRAMS} programs, got {}",
            programs.len()
        ));
    }
    let mut out = template.to_vec();
    for (k, (name, ns4p)) in programs.iter().enumerate() {
        let stream = record(base, name, ns4p)?;
        for index in 0..RECORD_CLUSTERS {
            let at = FIRST + (k * RECORD_CLUSTERS + index) * CLUSTER;
            out[at..at + HEADER].copy_from_slice(&[(k + 1) as u8, 0, index as u8, 0]);
        }
        for (i, b) in stream.iter().enumerate() {
            out[cluster_of(k, i)] = *b;
        }
    }
    Ok(out)
}

/// [`with_programs`] with one program.
pub fn with_program(template: &[u8], name: &str, ns4p: &[u8]) -> Result<Vec<u8>, String> {
    with_programs(template, &[(name, ns4p)])
}

/// [`with_program`] with the program at `(bank, location)` (zero based) of the backup `ns4b`,
/// named after its entry. Reads the file only.
pub fn from_backup(
    template: &[u8],
    ns4b: &Path,
    bank: u16,
    location: u16,
) -> Result<Vec<u8>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", ns4b.display());
    let archive = Ns4BackupArchive::open(ns4b).map_err(|e| fail(&e))?;
    let slots = SlotIndex::read_file(ns4b).map_err(|e| fail(&e))?;
    let entry = slots
        .program_at(bank, location)
        .ok_or_else(|| fail(&format!("no program at bank {bank} location {location}")))?;
    let bytes = archive
        .read_entry_from_file(ns4b, entry)
        .map_err(|e| fail(&e))?;
    let stem = Path::new(entry)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    with_program(template, &stem, &bytes)
}

#[cfg(test)]
mod tests {
    //! Synthetic template and programs only.

    use super::*;
    use nord_core::cbin::{stored_archive, CbinHeader};

    fn program(fill: u8, bank: u16, location: u16) -> Vec<u8> {
        let mut f = CbinFile {
            header: CbinHeader {
                format_version: 1,
                kind: CbinKind::Program,
                bank_index: bank,
                location_index: location,
                category_id: 7,
                schema_id: 0x0139,
                schema_le: 0x0139,
                checksum: 0,
                reserved: [0; 18],
            },
            payload: vec![fill; 820],
        };
        f.refresh_checksum();
        f.to_bytes()
    }

    /// A one-program store as `tools/arm_store.py` lays it out.
    fn template() -> Vec<u8> {
        let body = [0x5A; BODY_BYTES];
        let mut stream = [0; STREAM];
        stream[..4].copy_from_slice(&860u32.to_le_bytes());
        stream[4..8].copy_from_slice(&crc32(&body).to_le_bytes());
        stream[NAME..NAME + 7].copy_from_slice(b"Unnamed");
        stream[TAG..TAG + 4].copy_from_slice(b"p4sn");
        stream[BODY..].copy_from_slice(&body);
        let mut image = vec![0xFF; IMAGE_BYTES];
        image[..4].copy_from_slice(&VOLUME_MAGIC.to_le_bytes());
        for index in 0..7 {
            let at = FIRST + index * CLUSTER;
            image[at..at + HEADER].copy_from_slice(&[1, 0, index as u8, 0]);
        }
        for (i, b) in stream.iter().enumerate() {
            image[cluster_of(0, i)] = *b;
        }
        image[0x3_FE98] = 0x42; // stands for the directory entry
        image
    }

    #[test]
    fn the_record_takes_the_program_and_the_rest_of_the_image_stays() {
        let t = template();
        assert_eq!(stored_name(&t).unwrap(), "Unnamed");
        let p = program(0x33, 0, 0);
        let out = with_program(&t, "A long program name, cut \u{e9}", &p).unwrap();
        assert_eq!(stored_name(&out).unwrap(), "A long program name, cu");
        let s = read_record(&out).unwrap();
        assert_eq!(s[BODY..], p[0x2C..]);
        assert_eq!(s[4..8], p[0x18..0x1C], "the store CRC is the file checksum");
        assert_eq!(s[CATEGORY..CATEGORY + 4], 7u32.to_le_bytes());
        let end = FIRST + 7 * CLUSTER;
        assert_eq!(out[..FIRST], t[..FIRST]);
        assert_eq!(out[end..], t[end..]);
        let short = with_program(&t, "B\u{e9}\u{2603}", &p).unwrap();
        assert_eq!(stored_name(&short).unwrap(), "B\u{e9}?");
    }

    #[test]
    fn several_programs_are_records_with_ids_from_one_back_to_back() {
        let t = template();
        let (a, b) = (program(0x11, 0, 0), program(0x22, 0, 1));
        let out = with_programs(&t, &[("First", &a), ("Second", &b)]).unwrap();
        assert_eq!(stored_name(&out).unwrap(), "First");
        for (k, p) in [(0, &a), (1, &b)] {
            let at = FIRST + k * 7 * CLUSTER;
            assert_eq!(out[at..at + HEADER], [k as u8 + 1, 0, 0, 0]);
            let body: Vec<u8> = (BODY..STREAM).map(|i| out[cluster_of(k, i)]).collect();
            assert_eq!(body, p[0x2C..]);
        }
        let end = FIRST + 14 * CLUSTER;
        assert_eq!(out[end..], t[end..]);
        assert_eq!(MAX_PROGRAMS, 73);
        let many = vec![("x", a.as_slice()); MAX_PROGRAMS + 1];
        assert!(with_programs(&t, &many).is_err());
        assert!(with_programs(&t, &[]).is_err());
        assert!(with_programs(&t, &many[..MAX_PROGRAMS]).is_ok());
    }

    #[test]
    fn bad_templates_and_programs_are_refused() {
        let p = program(1, 0, 0);
        assert!(with_program(&[0; 16], "x", &p).is_err());
        assert!(with_program(&vec![0xFF; IMAGE_BYTES], "x", &p).is_err());
        let mut t = template();
        t[cluster_of(0, BODY)] ^= 1;
        assert!(with_program(&t, "x", &p).is_err(), "template CRC");
        let mut bad = p.clone();
        bad[100] ^= 1;
        assert!(with_program(&template(), "x", &bad).is_err(), "file CRC");
        assert!(with_program(&template(), "x", &p[..100]).is_err());
    }

    #[test]
    fn a_program_is_taken_from_a_backup_by_location() {
        let (a, b) = (program(1, 0, 0), program(2, 1, 3));
        let zip = stored_archive(&[
            ("Program/Bank A/First.ns4p", &a),
            ("Program/Bank B/Second.ns4p", &b),
        ]);
        let zip = zip.unwrap();
        let path = std::env::temp_dir().join(format!("nord-lle-store-{}.ns4b", std::process::id()));
        std::fs::write(&path, zip).unwrap();
        let out = from_backup(&template(), &path, 1, 3);
        let missing = from_backup(&template(), &path, 2, 0);
        std::fs::remove_file(&path).unwrap();
        let out = out.unwrap();
        assert_eq!(stored_name(&out).unwrap(), "Second");
        assert_eq!(read_record(&out).unwrap()[BODY..], b[0x2C..]);
        assert!(missing.unwrap_err().contains("no program at bank 2"));
    }
}
