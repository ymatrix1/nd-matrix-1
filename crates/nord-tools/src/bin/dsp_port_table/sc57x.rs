//! FX, PNO and ORG (ADSP-2157x): SPORT and DMA registers, the descriptor ring of every SPORT DMA
//! channel in L2, the SEC sources the core enables and the raw DAI and PORT registers.

use super::{half_name, Regs};
use nord_lle::fw_route::desc::{core_dm, L2_BASE};

/// VERIFIED (`docs/research/periph-header-check.md`): DMA0..7 = SPORT0A..3B at `0x3102_2000 + 0x80 n`;
/// the booted images set the channels up there (`the_booted_images_set_up_the_sport_rings_at_these_addresses`).
const DMA: u32 = 0x3102_2000;
/// EMPIRICAL (the census of the firmware's own writes; one block per half, `0x80` apart):
/// `CTL +0x00`, `MCTL +0x08`, `CS0 +0x0C` of SPORT half `n` at `SPORT + 0x80 n`.
const SPORT: u32 = 0x3100_2000;
/// VERIFIED (`nord_sharc::core::periph::sec`): `SCTLn` of SEC0 at `BASE + 0x800 + 8 n`; checked
/// against the booted images by `the_booted_images_set_up_the_sport_rings_at_these_addresses`.
const SCTL: std::ops::Range<u32> = 0x3108_9800..0x3108_A000;
/// VERIFIED (`docs/research/sharc-chip-identity.md` section 2): DAI0 and PORTA..D windows,
/// written by the booted images (`the_booted_images_set_up_the_sport_rings_at_these_addresses`).
const PINS: [std::ops::Range<u32>; 2] = [0x3100_4000..0x3100_4200, 0x310C_90C0..0x310C_9318];
/// VERIFIED (`nord_sharc::core::periph::dma`, `BITP_DMA_CFG_*`); direction, shape and interrupt of
/// the image rings read with them (`the_booted_images_set_up_the_sport_rings_at_these_addresses`).
const WNR: u32 = 1 << 1;
const INT: u32 = 3 << 20;
const TWOD: u32 = 1 << 26;
/// Longest ring followed before it is reported as open.
const MAX_RING: usize = 16;

/// One work unit of a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    pub addr: u32,
    pub cfg: u32,
    pub xcnt: u32,
    pub ycnt: u32,
}

/// Follows the descriptor list from `first` until it comes back. A descriptor is
/// `[next, ADDRSTART, CFG, XCNT, XMOD (, YCNT, YMOD)]`, `1 + NDSIZE` words (`dma.rs`).
/// `None` when a pointer leaves the image or the list does not close.
pub fn ring(l2: &[u8], first: u32) -> Option<Vec<Unit>> {
    let word = |a: u32| {
        let i = a.checked_sub(L2_BASE)? as usize;
        let b = l2.get(i..i + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut at, mut out) = (first, Vec::new());
    while out.len() < MAX_RING {
        let cfg = word(at + 8)?;
        out.push(Unit {
            addr: word(at + 4)?,
            cfg,
            xcnt: word(at + 12)?,
            ycnt: if cfg & TWOD != 0 { word(at + 20)? } else { 1 },
        });
        at = word(at)?;
        if at == first {
            return Some(out);
        }
    }
    None
}

/// `core N DM(w)` of a byte address in L1.
fn place(addr: u32) -> String {
    core_dm(addr).map_or_else(
        || format!("{addr:#010x}"),
        |(c, w)| format!("core {} DM({w:#07x})", c + 1),
    )
}

pub fn report(regs: &Regs, l2: &[u8]) -> String {
    let hex = |a: u32| {
        regs.get(&a)
            .map_or_else(|| "-".to_string(), |v| format!("{v:#x}"))
    };
    let mut rows = String::new();
    for n in 0..8 {
        let Some(&first) = regs.get(&(DMA + 0x80 * n)) else {
            continue;
        };
        let at = SPORT + 0x80 * n;
        let head = format!(
            "| {} | {} | {} | {} |",
            half_name(n),
            hex(at),
            hex(at + 8),
            hex(at + 12)
        );
        let Some(units) = ring(l2, first) else {
            rows += &format!("{head} ? | ring at {first:#010x} does not close | | |\n");
            continue;
        };
        let dir = if units[0].cfg & WNR != 0 {
            "receive"
        } else {
            "transmit"
        };
        let list: Vec<String> = units
            .iter()
            .map(|u| {
                let shape = if u.ycnt > 1 {
                    format!("{}x{}", u.xcnt, u.ycnt)
                } else {
                    u.xcnt.to_string()
                };
                let int = if u.cfg & INT != 0 { " int" } else { "" };
                format!("{} {shape}{int}", place(u.addr))
            })
            .collect();
        rows += &format!("{head} {dir} | {} | {} |\n", units.len(), list.join("; "));
    }
    let mut out = if rows.is_empty() {
        "No SPORT DMA channel is set up by this core.\n".to_string()
    } else {
        format!(
            "| Half | SPCTL | MCTL | CS0 | Direction | Units | Buffers (words) |\n\
             |---|---|---|---|---|---|---|\n{rows}"
        )
    };
    let sec: Vec<String> = regs
        .range(SCTL)
        .map(|(a, v)| format!("{} ({v:#x})", (a - SCTL.start) / 8))
        .collect();
    if !sec.is_empty() {
        out += &format!("\nSEC sources written: {}\n", sec.join(", "));
    }
    let pins: Vec<String> = PINS
        .iter()
        .flat_map(|r| regs.range(r.clone()))
        .map(|(a, v)| format!("`{a:#010x}` {v:#x}"))
        .collect();
    if !pins.is_empty() {
        out += &format!("\nPORT and DAI registers: {}\n", pins.join(", "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn a_ring_is_followed_until_it_closes() {
        // two 1D units of 5 words, then a 2D unit that points back
        let l2 = image(&[
            L2_BASE + 20,
            0x2830_0000,
            0x4_4223,
            8,
            4,
            L2_BASE + 40,
            0x28B0_0000,
            0x4_4223,
            9,
            4,
            L2_BASE,
            0x2830_0100,
            0x6_4223 | TWOD,
            2,
            4,
            40,
            4,
        ]);
        let r = ring(&l2, L2_BASE).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!((r[1].xcnt, r[1].ycnt, r[2].ycnt), (9, 1, 40));
        assert_eq!(ring(&l2, L2_BASE + 0x1000), None);
        assert_eq!(ring(&image(&[L2_BASE + 4, 0, 0, 0]), L2_BASE), None);
    }

    #[test]
    fn the_report_names_direction_buffers_and_sec_sources() {
        let l2 = image(&[L2_BASE, 0x2880_0010, 0x4_4223, 4, 4]);
        let regs = Regs::from([
            (DMA + 0x80, L2_BASE),
            (SPORT + 0x80, 0x1f1),
            (SCTL.start + 8 * 94, 0x0100_0005),
            (0x310C_90C0, 7),
        ]);
        let t = report(&regs, &l2);
        assert!(
            t.contains("| SPORT0B | 0x1f1 | - | - | receive | 1 | core 2 DM(0x00004) 4 |"),
            "{t}"
        );
        assert!(t.contains("SEC sources written: 94 (0x1000005)"), "{t}");
        assert!(t.contains("`0x310c90c0` 0x7"), "{t}");
        assert!(report(&Regs::new(), &l2).starts_with("No SPORT DMA"));
    }
}
