//! The SY chip's sample flash for its external-port DMA chain: the user's `.nsmp4` files laid out
//! as the ARM's directory places them ([`crate::sample_bind`]), so the SY's own unpacker reads the
//! strokes the ARM names, with no decoded PCM feed (`docs/research/sy-chain-sample-file.md`).

use crate::engine::ChipNode;
use crate::sample_bind::{block_bases, LayerSamples};
use crate::sample_pcm::flash_words;
use nord_sharc::core::periph::epchain::PAGE_DATA;
use nord_sharc::runner::audio_bus::BusNode;

/// Loads the files of `samples` into one SY node, each at its first flash block. `false` when
/// there is no file or the node takes no flash image.
pub fn load_node(node: &mut dyn BusNode, samples: &LayerSamples) -> bool {
    let files = samples.files();
    let mut loaded = false;
    for (file, base) in files.iter().zip(block_bases(&files)) {
        let words = flash_words(file);
        loaded |= match base {
            // the first file starts at block 0 and replaces whatever was there
            0 => node.set_chain_stream(0, &words),
            _ => node.add_chain_stream(base * PAGE_DATA, &words),
        };
    }
    loaded
}

/// [`load_node`] on every chip named `sy`; `false` when none took a file.
pub fn load(chips: &mut [ChipNode], samples: &LayerSamples) -> bool {
    let mut loaded = false;
    for c in chips.iter_mut().filter(|c| c.name == "sy") {
        loaded |= load_node(c.node.as_mut(), samples);
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_bind::{NSMP_OFFSET, SAMPLE_HEADER};
    use nord_sharc::core::Core;
    use nord_sharc::runner::audio_bus_sy::SyNode;
    use nord_sharc::runner::live_sy::SyModel;

    fn file(mark: u8, bytes: usize) -> Vec<u8> {
        let mut d = vec![mark; bytes];
        d[NSMP_OFFSET..NSMP_OFFSET + 4].copy_from_slice(b"NSMP");
        d
    }

    #[test]
    fn each_file_lands_at_its_own_blocks() {
        let node = SyNode::new("sy", Core::new(&[0; 64]), SyModel::new(1), vec![], 1);
        let mut chips = vec![ChipNode {
            name: "sy".into(),
            comm: 3,
            core: 0,
            node: Box::new(node),
        }];
        let (one, two) = (file(1, 4 * PAGE_DATA as usize), file(2, 0x60));
        let mut samples = LayerSamples {
            default: Some(&one),
            ..LayerSamples::default()
        };
        samples.layers[1] = Some(&two);
        assert!(load(&mut chips, &samples));
        let core = chips[0].node.core_mut().expect("a core");
        let ep = core.epchain().expect("chain on");
        // the `NSMP` word of each file, behind the flash and device heads
        let at = (crate::ffs_image::SY.head_bytes + SAMPLE_HEADER) as u32 / 4;
        let nsmp = u32::from_be_bytes(*b"NSMP");
        // the first file takes two blocks, so the second starts at block 2
        assert_eq!(ep.read_ext(0x0C00_0000 + 0x20 + at), Some(nsmp));
        assert_eq!(
            ep.read_ext(0x0C00_0000 + 2 * 0x4000 + 0x20 + at),
            Some(nsmp)
        );
        assert!(!load(&mut [], &samples));
        assert!(!load(&mut chips, &LayerSamples::default()));
    }
}
