//! The buffers a bus tick works in, kept between ticks so that a warmed-up tick does not allocate.
use super::Frame;
use std::collections::{BTreeMap, VecDeque};

/// Ports of one node whose slice list fits on the stack. Three port numbers exist
/// (`audio_bus_node::{SMP_FX_PORT, LAYER_B_FX_PORT, LAYER_C_FX_PORT}`); a node with more ports
/// than this still runs, through a `Vec`.
///
/// ASSUMED: twice the three ports and more, so the stack path covers every wiring in the tree.
/// A node with more than 8 ports on a path that must not allocate would show it is too small.
const STACK_PORTS: usize = 8;

/// Per-tick buffers, one slot per node.
#[derive(Debug, Default)]
pub(super) struct Scratch {
    /// Frames each node produced; valid where `ran` is set.
    pub out: Vec<Vec<Frame>>,
    pub ran: Vec<bool>,
    /// Main input of the node that runs now.
    pub input: Vec<Frame>,
    /// `(port, frames)` of each node's auxiliary inputs.
    pub ports: Vec<Vec<(u32, Vec<Frame>)>>,
    pub to_node: Vec<Vec<Frame>>,
    pub to_ports: Vec<BTreeMap<u32, Vec<Frame>>>,
    pub to_host: Vec<Frame>,
}

impl Scratch {
    pub fn new(nodes: usize) -> Self {
        Self {
            out: vec![Vec::new(); nodes],
            ran: vec![false; nodes],
            input: Vec::new(),
            ports: vec![Vec::new(); nodes],
            to_node: vec![Vec::new(); nodes],
            to_ports: vec![BTreeMap::new(); nodes],
            to_host: Vec::new(),
        }
    }

    /// Empties what the last tick left, keeping the capacity (and the port keys).
    pub fn begin_tick(&mut self) {
        self.ran.fill(false);
        self.to_node.iter_mut().for_each(Vec::clear);
        for ports in &mut self.to_ports {
            ports.values_mut().for_each(Vec::clear);
        }
        self.to_host.clear();
    }
}

/// Replaces `into` with the next `need` frames of `fifo`, zero padded; returns the padding.
pub(super) fn take(fifo: &mut VecDeque<Frame>, need: usize, into: &mut Vec<Frame>) -> u64 {
    into.clear();
    let have = need.min(fifo.len());
    into.extend(fifo.drain(..have));
    into.resize(need, [0.0; 2]);
    (need - have) as u64
}

/// Calls `f` with `ports` as the slice list [`super::BusNode::run_pass_into`] takes.
pub(super) fn with_slices<R>(
    ports: &[(u32, Vec<Frame>)],
    f: impl FnOnce(&[(u32, &[Frame])]) -> R,
) -> R {
    if ports.len() > STACK_PORTS {
        let all: Vec<_> = ports.iter().map(|(p, v)| (*p, v.as_slice())).collect();
        return f(&all);
    }
    let mut stack: [(u32, &[Frame]); STACK_PORTS] = [(0, &[]); STACK_PORTS];
    for (slot, (port, frames)) in stack.iter_mut().zip(ports) {
        *slot = (*port, frames.as_slice());
    }
    f(&stack[..ports.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_pads_a_short_fifo_and_counts_the_padding() {
        let mut fifo = VecDeque::from([[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]);
        let mut into = vec![[9.0; 2]; 5];
        assert_eq!(take(&mut fifo, 2, &mut into), 0);
        assert_eq!(into, [[1.0, 1.0], [2.0, 2.0]]);
        assert_eq!(take(&mut fifo, 3, &mut into), 2);
        assert_eq!(into, [[3.0, 3.0], [0.0, 0.0], [0.0, 0.0]]);
    }

    #[test]
    fn the_slice_list_holds_every_port_in_order_on_both_paths() {
        for n in [0, 2, STACK_PORTS, STACK_PORTS + 1] {
            let ports: Vec<(u32, Vec<Frame>)> =
                (0..n as u32).map(|p| (p, vec![[p as f32; 2]])).collect();
            let seen = with_slices(&ports, |s| {
                s.iter().map(|(p, f)| (*p, f.to_vec())).collect::<Vec<_>>()
            });
            assert_eq!(seen, ports, "{n} ports");
        }
    }

    #[test]
    fn a_new_tick_keeps_the_port_keys_and_drops_the_frames() {
        let mut s = Scratch::new(2);
        s.ran[1] = true;
        s.to_node[0].push([1.0; 2]);
        s.to_ports[1].insert(3, vec![[1.0; 2]]);
        s.to_host.push([1.0; 2]);
        s.begin_tick();
        assert_eq!(s.ran, [false, false]);
        assert!(s.to_node[0].is_empty() && s.to_host.is_empty());
        assert_eq!(s.to_ports[1].get(&3).map(Vec::len), Some(0));
    }
}
