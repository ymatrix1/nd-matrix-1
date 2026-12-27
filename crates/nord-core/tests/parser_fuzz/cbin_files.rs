//! `.ns4p` / `.ns4l` / preset containers and their section bitstreams.

use crate::mutate::{fuzz, Rng};
use nord_core::cbin::{
    program_fingerprint, BackupManifest, CbinFile, CbinKind, OrganPresetDecoded,
    PianoPresetDecoded, ProgramDecoded, SectionPreset, SynthPresetDecoded, CBIN_HEADER_SIZE,
};

fn container(kind: CbinKind, payload_len: usize, fill: u64) -> Vec<u8> {
    let len = kind
        .expected_file_size()
        .unwrap_or(CBIN_HEADER_SIZE + payload_len);
    let mut b = vec![0u8; len];
    b[0..4].copy_from_slice(b"CBIN");
    b[4..8].copy_from_slice(&1u32.to_le_bytes());
    b[8..12].copy_from_slice(&kind.tag());
    let schema = kind.expected_schema_id().unwrap_or(0);
    b[20..24].copy_from_slice(&u32::from(schema).to_le_bytes());
    b[46..48].copy_from_slice(&schema.to_be_bytes());
    let mut rng = Rng::new(fill);
    if fill != 0 {
        b[CBIN_HEADER_SIZE..].fill_with(|| rng.next() as u8);
    }
    b
}

const KINDS: [CbinKind; 5] = [
    CbinKind::Program,
    CbinKind::Live,
    CbinKind::OrganPreset,
    CbinKind::PianoPreset,
    CbinKind::SynthPreset,
];

/// Zero and random payloads of every preset kind.
fn fixtures() -> Vec<Vec<u8>> {
    KINDS
        .iter()
        .flat_map(|&k| [container(k, 0, 0), container(k, 0, 1)])
        .collect()
}

fn decode_all(bytes: &[u8]) {
    let Ok(file) = CbinFile::parse(bytes) else {
        return;
    };
    assert_eq!(file.to_bytes(), bytes, "lossless round trip");
    let _ = file.checksum_ok();
    let _ = program_fingerprint(&file);
    if let Ok(p) = file.decode_program() {
        let _ = p.to_cbin_file_like(&file);
        let _ = p.to_json();
    }
    let _ = file.decode_organ_preset().map(|p| p.pack());
    let _ = file.decode_piano_preset().map(|p| p.pack());
    let _ = file.decode_synth_preset().map(|p| p.pack());
    if let Ok(s) = SectionPreset::from_file(&file) {
        let _ = s.to_file_like(&file);
    }
}

#[test]
fn cbin_containers_never_panic() {
    fuzz("cbin", &fixtures(), 1_500, decode_all);
}

#[test]
fn section_bitstreams_never_panic() {
    let mut slices = vec![
        vec![0u8; 135],
        vec![0u8; 147],
        vec![0u8; 493],
        vec![0u8; 820],
    ];
    let mut rng = Rng::new(9);
    for s in slices.clone() {
        slices.push(s.iter().map(|_| rng.next() as u8).collect());
    }
    fuzz("sections", &slices, 1_500, |b| {
        let _ = OrganPresetDecoded::unpack(b).map(|p| p.pack());
        let _ = PianoPresetDecoded::unpack(b).map(|p| p.pack());
        let _ = SynthPresetDecoded::unpack(b).map(|p| p.pack());
    });
}

#[test]
fn text_inputs_never_panic() {
    let xml = br#"<backup file_version="1" backup_format_version="1" product_id="46"
 product_version="166" product_build="2934" manager_version="918" manager_build="1444"/>"#;
    fuzz("meta.xml", &[xml.to_vec()], 1_500, |b| {
        let _ = BackupManifest::parse_xml(&String::from_utf8_lossy(b));
    });
    let json = ProgramDecoded::from_cbin_file(
        &CbinFile::parse(&container(CbinKind::Program, 0, 0)).unwrap(),
    )
    .unwrap()
    .to_json()
    .unwrap();
    fuzz("program json", &[json.into_bytes()], 300, |b| {
        if let Ok(p) = ProgramDecoded::from_json(&String::from_utf8_lossy(b)) {
            let _ = p.to_cbin_file(0, 0);
        }
    });
}
