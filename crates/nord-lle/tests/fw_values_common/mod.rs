//! Image loading shared by the `fw_values_*` tests (`NS4_LLE_DIR`, OS v1.66).

use nord_lle::arm::Arm0;

/// Built by `python tools/make_program_eeprom.py - - "$NS4_LLE_DIR/arm/eeprom-blank.bin"`.
const BLANK_EEPROM: &str = "arm/eeprom-blank.bin";

#[track_caller]
pub fn read(file: &str) -> Option<Vec<u8>> {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return None;
    };
    let path = std::path::Path::new(&dir).join(file);
    let hint = if file == BLANK_EEPROM {
        " (build it: python tools/make_program_eeprom.py - - <path>)"
    } else {
        ""
    };
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}{hint}", path.display())))
}

pub fn boot() -> Option<Arm0> {
    let (code, sram) = (read("arm/bank0_CODE.bin")?, read("arm/bank0_SRAM.bin")?);
    // the pinned values depend on the stored program, so only the blank image will do
    let ee = read(BLANK_EEPROM)?;
    Some(Arm0::boot(&code, &sram, Some(&ee)).expect("boot"))
}
