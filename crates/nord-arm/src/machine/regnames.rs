//! Names of the device words the ARM0 firmware reads (audit row A03, bean `ns4-lla3`, OQ51): the
//! 90 words `arm-poll-census` saw over the boot and its phases, the same set on OS v1.66 and v1.68.
//!
//! VERIFIED: address and register name of every entry = AM1705 data sheet SPRS657F (the
//! `Range` entries name the block that holds the word), checked by `python tools/check_am17x.py`.
//! The one exception is GPIO `DIR8`, which only the AM17x family TRM SPRUH94D lists. What sits
//! behind the two external EMIFA windows is board wiring: the block is verified, the use is not.

/// Who drives the word, and so how far "a read returns what memory holds" is from hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The firmware writes it and reads it back: plain memory is the register.
    Config,
    /// Hardware drives it. ASSUMED: memory, or a model of `regs.rs` / `poll.rs` / a board model,
    /// stands in.
    Status,
    /// Behind an external memory window: a board device.
    Board,
}

use Kind::{Board, Config, Status};

/// `(word address, block and register, kind)`, in address order.
pub const DEVICE_WORDS: [(u32, &str, Kind); 90] = [
    (0x01C0_0240, "EDMA3CC DMAQNUM0", Config),
    (0x01C1_0120, "PSC0 PTCMD", Config),
    (0x01C1_0128, "PSC0 PTSTAT", Status),
    (0x01C1_0834, "PSC0 MDSTAT13", Status),
    (0x01C1_0A34, "PSC0 MDCTL13", Config),
    (0x01C1_10E4, "PLL0 RSTYPE", Status),
    (0x01C1_4114, "SYSCFG0 MSTPRI1", Config),
    (0x01C1_4180, "SYSCFG0 CFGCHIP1", Config),
    (0x01C1_4184, "SYSCFG0 CFGCHIP2", Status),
    (0x01C2_0010, "Timer64P0 TIM12", Status),
    (0x01C2_0014, "Timer64P0 TIM34", Status),
    (0x01C2_0018, "Timer64P0 PRD12", Config),
    (0x01C2_001C, "Timer64P0 PRD34", Config),
    (0x01C2_0020, "Timer64P0 TCR", Config),
    (0x01C2_0024, "Timer64P0 TGCR", Config),
    (0x01C2_2008, "I2C0 ICSTR", Status),
    (0x01C2_200C, "I2C0 ICCLKL", Config),
    (0x01C2_2010, "I2C0 ICCLKH", Config),
    (0x01C2_2018, "I2C0 ICDRR", Status),
    (0x01C2_2024, "I2C0 ICMDR", Config),
    (0x01C2_2028, "I2C0 ICIVR", Status),
    (0x01C2_2030, "I2C0 ICPSC", Config),
    (0x01C2_2050, "I2C0 ICPDIN", Status),
    (0x01C3_2010, "PRUSS Data RAM1 +0x10", Status),
    (0x01C3_2074, "PRUSS Data RAM1 +0x74", Status),
    (0x01C3_2078, "PRUSS Data RAM1 +0x78", Status),
    (0x01C3_207C, "PRUSS Data RAM1 +0x7C", Status),
    (0x01C3_2080, "PRUSS Data RAM1 +0x80", Status),
    (0x01C3_2084, "PRUSS Data RAM1 +0x84", Status),
    (0x01C3_2088, "PRUSS Data RAM1 +0x88", Status),
    (0x01C3_208C, "PRUSS Data RAM1 +0x8C", Status),
    (0x01C3_2090, "PRUSS Data RAM1 +0x90", Status),
    (0x01C3_20A8, "PRUSS Data RAM1 +0xA8", Status),
    (0x01C3_4010, "PRUSS GLBLEN", Config),
    (0x01C3_4034, "PRUSS HSTINTENIDXSET", Config),
    (0x01C3_7000, "PRUSS PRU0 CONTROL", Status),
    (0x01C3_7800, "PRUSS PRU1 CONTROL", Status),
    (0x01C4_1000, "SPI0 SPIGCR0", Config),
    (0x01C4_1004, "SPI0 SPIGCR1", Config),
    (0x01C4_1008, "SPI0 SPIINT0", Config),
    (0x01C4_100C, "SPI0 SPILVL", Config),
    (0x01C4_1014, "SPI0 SPIPC0", Config),
    (0x01C4_1040, "SPI0 SPIBUF", Status),
    (0x01C4_1048, "SPI0 SPIDELAY", Config),
    (0x01C4_104C, "SPI0 SPIDEF", Config),
    (0x01C4_1054, "SPI0 SPIFMT1", Config),
    (0x01D0_4010, "McASP1 PFUNC", Config),
    (0x01D0_4014, "McASP1 PDIR", Config),
    (0x01D0_401C, "McASP1 PDIN", Status),
    (0x01D0_4044, "McASP1 GBLCTL", Config),
    (0x01D0_4060, "McASP1 RGBLCTL", Config),
    (0x01D0_407C, "McASP1 RINTCTL", Config),
    (0x01D0_40A0, "McASP1 XGBLCTL", Config),
    (0x01D0_40B8, "McASP1 XTDM", Config),
    (0x01D0_40BC, "McASP1 XINTCTL", Config),
    (0x01D0_40C0, "McASP1 XSTAT", Status),
    (0x01D0_5010, "McASP1 WFIFOCTL", Config),
    (0x01D0_5018, "McASP1 RFIFOCTL", Config),
    (0x01D0_D000, "UART2 RBR", Status),
    (0x01D0_D004, "UART2 IER", Config),
    (0x01D0_D014, "UART2 LSR", Status),
    (0x01E0_0004, "USB0 CTRLR", Status),
    (0x01E0_0020, "USB0 INTSRCR", Status),
    (0x01E0_002C, "USB0 INTMSKR", Config),
    (0x01E0_0400, "USB0 FADDR", Config),
    (0x01E0_0510, "USB0 TXMAXP", Config),
    (0x01E0_0520, "USB0 TXMAXP", Config),
    (0x01E0_0534, "USB0 RXMAXP", Config),
    (0x01E0_0540, "USB0 TXMAXP", Config),
    (0x01E0_0544, "USB0 RXMAXP", Config),
    (0x01E1_2000, "SPI1 SPIGCR0", Config),
    (0x01E1_2004, "SPI1 SPIGCR1", Config),
    (0x01E1_2014, "SPI1 SPIPC0", Config),
    (0x01E1_2040, "SPI1 SPIBUF", Status),
    (0x01E1_2048, "SPI1 SPIDELAY", Config),
    (0x01E1_204C, "SPI1 SPIDEF", Config),
    (0x01E1_2054, "SPI1 SPIFMT1", Config),
    (0x01E1_2058, "SPI1 SPIFMT2", Config),
    (0x01E2_6010, "GPIO DIR01", Config),
    (0x01E2_6020, "GPIO IN_DATA01", Status),
    (0x01E2_6038, "GPIO DIR23", Config),
    (0x01E2_6048, "GPIO IN_DATA23", Status),
    (0x01E2_6060, "GPIO DIR45", Config),
    (0x01E2_6070, "GPIO IN_DATA45", Status),
    (0x01E2_60B0, "GPIO DIR8", Config),
    (0x6000_0010, "EMIFA CS2 +0x10", Board),
    (0x6000_0020, "EMIFA CS2 +0x20", Board),
    (0x6200_000C, "EMIFA CS3 +0x0C", Board),
    (0x6200_0010, "EMIFA CS3 +0x10", Board),
    (0x6200_4004, "EMIFA CS3 +0x4004", Board),
];

/// Block, register and kind of the device word that holds `addr`.
pub fn lookup(addr: u32) -> Option<(&'static str, Kind)> {
    let word = addr & !3;
    DEVICE_WORDS
        .binary_search_by_key(&word, |e| e.0)
        .ok()
        .map(|i| (DEVICE_WORDS[i].1, DEVICE_WORDS[i].2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{regs, sysbus};

    #[test]
    fn the_table_is_sorted_unique_and_inside_the_device_windows() {
        assert!(DEVICE_WORDS.windows(2).all(|w| w[0].0 < w[1].0));
        for (a, name, _) in DEVICE_WORDS {
            assert!(
                sysbus::DEVICE_WINDOWS
                    .iter()
                    .any(|(lo, hi)| (*lo..*hi).contains(&a)),
                "{name}"
            );
        }
    }

    #[test]
    fn the_modelled_registers_carry_their_names() {
        assert_eq!(
            lookup(regs::CFGCHIP2 + 1),
            Some(("SYSCFG0 CFGCHIP2", Status))
        );
        assert_eq!(
            lookup(sysbus::GPIO_BASE + 0x48).map(|e| e.0),
            Some("GPIO IN_DATA23")
        );
        assert_eq!(lookup(0x01C0_0000), None);
    }
}
