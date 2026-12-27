//! SY1SY2 and SMP (ADSP-2148x): SPORT registers, the DMA transfer control blocks in internal
//! memory and the DAI routing decoded with the SRU table.

use super::{half_name, Regs};
use nord_sharc::core::periph::sru::{decode, reg_at, route_text};

/// EMPIRICAL (the addresses the start-up writes, named in `docs/research/sharc-sru-model.md` s6 and
/// `sy-pitch-sport3.md`): chain pointer of SPORT0A, 0B, 1A, 1B, 2A, 2B, 3A, 3B.
const CPSP: [u32; 8] = [0xC43, 0xC47, 0xC4B, 0xC4F, 0x443, 0x447, 0x44B, 0x44F];
/// EMPIRICAL (same): `SPCTL0..3`.
const SPCTL: [u32; 4] = [0xC00, 0xC01, 0x400, 0x401];
/// VERIFIED (`docs/research/sharc-sru-model.md` s6): `SPCTL` bit 25 is `SPTRAN`; the booted SY image
/// transmits on SPORT0..2 and receives on SPORT3 with it
/// (`the_booted_images_set_up_the_sport_rings_at_these_addresses`).
const SPTRAN: u32 = 1 << 25;
/// Longest chain followed before it is reported as open.
const MAX_CHAIN: usize = 16;

/// One block: internal index and word count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub index: u32,
    pub count: u32,
}

/// Follows a TCB chain. A chain pointer `p` names the four words `[p-3] = next, [p-2] = count,
/// [p-1] = modify, [p] = index`; only the low 19 bits address memory, offset `0x80000` (EMPIRICAL:
/// the chains of both images close under this reading).
pub fn chain(dm: &mut dyn FnMut(u32) -> u32, first: u32) -> Option<Vec<Block>> {
    let at = |p: u32| (p & 0x7_FFFF) | 0x8_0000;
    let (start, mut p, mut out) = (at(first), at(first), Vec::new());
    while out.len() < MAX_CHAIN {
        out.push(Block {
            index: at(dm(p)),
            count: dm(p - 2),
        });
        p = at(dm(p - 3));
        if p == start {
            return Some(out);
        }
    }
    None
}

pub fn report(regs: &Regs, dm: &mut dyn FnMut(u32) -> u32) -> String {
    let mut out = String::from(
        "| Half | SPCTL | Direction | Units | Buffers (words) |\n|---|---|---|---|---|\n",
    );
    for (n, reg) in CPSP.iter().enumerate() {
        let Some(&first) = regs.get(reg) else {
            continue;
        };
        let ctl = regs.get(&SPCTL[n / 2]).copied().unwrap_or(0);
        let dir = if ctl & SPTRAN != 0 {
            "transmit"
        } else {
            "receive"
        };
        let blocks = chain(dm, first).map_or_else(
            || (0, format!("chain at {first:#x} does not close")),
            |c| {
                let list: Vec<String> = c
                    .iter()
                    .map(|b| format!("DM({:#07x}) {}", b.index, b.count))
                    .collect();
                (c.len(), list.join("; "))
            },
        );
        out += &format!(
            "| {} | {ctl:#x} | {dir} | {} | {} |\n",
            half_name(n as u32),
            blocks.0,
            blocks.1
        );
    }
    out += "\nDAI and DPI routing (fields that name a pin):\n\n";
    for (&addr, &value) in regs {
        let Some(reg) = reg_at(addr) else { continue };
        let routes: Vec<String> = decode(reg, value)
            .iter()
            .map(route_text)
            .filter(|t| t.contains("PB") && (t.contains("SPORT") || t.contains("SPIB")))
            .collect();
        if !routes.is_empty() {
            out += &format!("- `{}`: {}\n", reg.name, routes.join(", "));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn a_tcb_chain_is_followed_until_it_closes() {
        // two blocks at 0x90003 and 0x90007 that point at each other
        let m = BTreeMap::from([
            (0x9_0000, 0x9_0007),
            (0x9_0001, 40),
            (0x9_0003, 0x1_3000),
            (0x9_0004, 0x9_0003),
            (0x9_0005, 40),
            (0x9_0007, 0x1_3028),
        ]);
        let mut dm = |a| m.get(&a).copied().unwrap_or(0);
        let c = chain(&mut dm, 0x9_0003).unwrap();
        assert_eq!(
            c,
            [(0x9_3000, 40), (0x9_3028, 40)].map(|(index, count)| Block { index, count })
        );
        assert_eq!(chain(&mut |_| 0, 0x9_0003), None);
        let regs = Regs::from([(CPSP[6], 0x9_0003), (SPCTL[3], 0)]);
        let t = report(&regs, &mut dm);
        assert!(
            t.contains("| SPORT3A | 0x0 | receive | 2 | DM(0x93000) 40; DM(0x93028) 40 |"),
            "{t}"
        );
    }
}
