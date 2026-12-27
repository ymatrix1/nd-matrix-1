//! ARM addresses of the FFS tests, per OS version. The tests name the v1.66 address (the one the
//! notes cite) and [`at`] translates it for the image in use.
#![allow(dead_code)]

use nord_arm::machine::Machine;

/// `(v1.66, v1.68)`. VERIFIED: the two `bank0_CODE.bin` files hold the same instruction window at
/// both addresses of a code row and each sample manager pointer as a literal
/// (`ffs_library_list.rs`, `the_v1_68_address_table_matches_the_two_images`).
pub const V168: [(u32, u32); 13] = [
    (0xC009_6264, 0xC009_62B8), // file lookup
    (0xC009_6D84, 0xC009_6DD8), // return into the check after the re-class
    (0xC005_07A4, 0xC005_07EC), // record search
    (0xC005_0524, 0xC005_056C), // block re-class
    (0xC00B_90F8, 0xC00B_914C), // list add
    (0xC00A_AA58, 0xC00A_AAAC), // core select
    (0xC00A_3988, 0xC00A_39DC), // activation
    (0xC00C_0444, 0xC00C_0498), // load op
    (0xC00C_CFB8, 0xC00C_D00C), // event router call site
    (0xC00C_CFD8, 0xC00C_D02C), // event router call site
    (0xC011_FDFC, 0xC011_FEFC), // program layer loop return
    (0xC01D_710C, 0xC01D_7048), // sample loader
    (0xC055_D9B0, 0xC055_DD50), // sample manager pointer
];

/// The address of the v1.66 `addr` in OS `version` (`Layout::version`).
pub fn at_version(version: u32, addr: u32) -> u32 {
    match version {
        166 => addr,
        168 => match V168.iter().find(|r| r.0 == addr) {
            Some(r) => r.1,
            None => panic!("{addr:#x} has no v1.68 row in tests/ffs_addr"),
        },
        v => panic!("FFS tests have no address table for OS version {v}"),
    }
}

/// [`at_version`] for the booted image.
pub fn at(m: &Machine, addr: u32) -> u32 {
    at_version(m.layout.version, addr)
}
