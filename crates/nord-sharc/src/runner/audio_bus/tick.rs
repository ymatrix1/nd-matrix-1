//! One tick of the [`AudioBus`]: the due nodes run their passes, then the produced frames are
//! routed. The passes run in waves of nodes no hook ties together; without worker threads every
//! wave is one node and the order is the plain node loop.
use super::scratch::{self, Scratch};
use super::{AudioBus, BusNode, Dest, Frame};
use std::collections::BTreeMap;

impl AudioBus {
    /// One tick: the due nodes run their passes, then the produced frames are routed.
    pub fn run_tick(&mut self) -> Result<(), String> {
        // taken out so that the nodes and FIFOs can be borrowed beside it
        let mut scratch = std::mem::take(&mut self.scratch);
        let r = self.tick_with(&mut scratch);
        self.scratch = scratch;
        r
    }

    fn due(&self, i: usize) -> bool {
        self.tick
            .is_multiple_of(u64::from(self.nodes[i].every().max(1)))
    }

    /// The nodes the `before` hooks of node `i` touch.
    fn before_mask(&self, i: usize) -> u64 {
        [&self.link, &self.device, &self.hook]
            .into_iter()
            .flatten()
            .fold(0, |mask, h| mask | h.before_touches(i))
    }

    /// The nodes the `after` hooks of node `i` write (the link has no `after`).
    fn after_mask(&self, i: usize) -> u64 {
        [&self.device, &self.hook]
            .into_iter()
            .flatten()
            .fold(0, |mask, h| mask | h.after_writes(i))
    }

    /// Fills `wave` with the next due nodes from `from` that may run side by side; returns the
    /// index to go on from.
    fn next_wave(&self, from: usize, wave: &mut Vec<usize>) -> usize {
        wave.clear();
        let mut taken = 0;
        let mut written = 0;
        for i in from..self.nodes.len() {
            if !self.due(i) {
                continue;
            }
            if !wave.is_empty()
                && (self.pool.is_none() || tied(taken, written, i, self.before_mask(i)))
            {
                return i;
            }
            wave.push(i);
            taken |= bit(i);
            written |= self.after_mask(i);
        }
        self.nodes.len()
    }

    fn tick_with(&mut self, s: &mut Scratch) -> Result<(), String> {
        s.begin_tick();
        let mut wave = std::mem::take(&mut s.wave);
        let mut next = 0;
        let mut result = Ok(());
        while result.is_ok() && next < self.nodes.len() {
            next = self.next_wave(next, &mut wave);
            result = self.run_wave(s, &wave);
        }
        s.wave = wave;
        result?;
        self.route(s);
        self.tick += 1;
        Ok(())
    }

    /// Hooks and inputs of every node of `wave` in order, then the passes, then the `after` hooks
    /// and levels in order. The first failing node in order is the error.
    fn run_wave(&mut self, s: &mut Scratch, wave: &[usize]) -> Result<(), String> {
        for &i in wave {
            for h in [self.link.as_mut(), self.device.as_mut(), self.hook.as_mut()]
                .into_iter()
                .flatten()
            {
                h.before(i, &mut self.nodes);
            }
            let node = &self.nodes[i];
            self.underruns[i] +=
                scratch::take(&mut self.fifos[i], node.in_frames(), &mut s.input[i]);
            let ported = node.port_frames();
            let used = self.port_fifos[i].len();
            let ports = &mut s.ports[i];
            ports.resize_with(used, Default::default);
            for ((&port, fifo), slot) in self.port_fifos[i].iter_mut().zip(ports.iter_mut()) {
                slot.0 = port;
                self.underruns[i] += scratch::take(fifo, ported, &mut slot.1);
            }
        }
        let failed = match &mut self.pool {
            Some(pool) if wave.len() > 1 => pool.run(&mut self.nodes, s, wave),
            _ => run_here(&mut self.nodes, s, wave),
        };
        for &i in wave {
            if let Some((_, e)) = failed.as_ref().filter(|f| f.0 == i) {
                return Err(format!("tick {} node {i}: {e}", self.tick));
            }
            self.node_ns[i] += s.last_ns[i];
            for h in [self.device.as_mut(), self.hook.as_mut()]
                .into_iter()
                .flatten()
            {
                h.after(i, &mut self.nodes);
            }
            self.node_levels[i].input.add(&s.input[i], self.tick);
            for (_, frames) in s.ports[i].iter() {
                self.node_levels[i].input.add(frames, self.tick);
            }
            self.node_levels[i].output.add(&s.out[i], self.tick);
            s.ran[i] = true;
        }
        Ok(())
    }

    fn route(&mut self, s: &mut Scratch) {
        for r in &self.routes {
            if s.ran[r.from] {
                accumulate_route(
                    &s.out[r.from],
                    r.to,
                    r.gain,
                    &mut s.to_node,
                    &mut s.to_ports,
                    &mut s.to_host,
                );
            }
        }
        for r in &self.port_routes {
            if !s.ran[r.from] {
                continue;
            }
            let out = self.nodes[r.from].port_output(r.from_port);
            if !out.is_empty() {
                accumulate_route(
                    out,
                    r.to,
                    r.gain,
                    &mut s.to_node,
                    &mut s.to_ports,
                    &mut s.to_host,
                );
            }
        }
        for (fifo, frames) in self.fifos.iter_mut().zip(&s.to_node) {
            fifo.extend(frames);
        }
        for (ports, arrived) in self.port_fifos.iter_mut().zip(&s.to_ports) {
            for (&port, frames) in arrived {
                ports.entry(port).or_default().extend(frames);
            }
        }
        for f in &s.to_host {
            self.host.left.push(f[0]);
            self.host.right.push(f[1]);
        }
    }
}

/// The bit of node `i` in a hook mask; nodes past bit 63 have none and are never grouped.
fn bit(i: usize) -> u64 {
    u32::try_from(i)
        .ok()
        .and_then(|i| 1u64.checked_shl(i))
        .unwrap_or(0)
}

/// Whether node `i`, whose `before` touches `reads`, must wait for the nodes `taken` whose
/// `after` reaches `written`. Running them side by side moves the `before` of `i` ahead of their
/// passes and `after` hooks, and the pass of `i` ahead of their `after` hooks: nothing else
/// changes order. So an `after` that only reads a later node must declare it too.
fn tied(taken: u64, written: u64, i: usize, reads: u64) -> bool {
    bit(i) == 0 || written & bit(i) != 0 || reads & (taken | written) != 0
}

/// Runs the passes of `wave` on the calling thread, stopping at the first failure.
fn run_here(
    nodes: &mut [Box<dyn BusNode>],
    s: &mut Scratch,
    wave: &[usize],
) -> Option<(usize, String)> {
    for &i in wave {
        let t0 = std::time::Instant::now();
        let r = scratch::with_slices(&s.ports[i], |slices| {
            nodes[i].run_pass_into(&s.input[i], slices, &mut s.out[i])
        });
        s.last_ns[i] = t0.elapsed().as_nanos() as u64;
        if let Err(e) = r {
            return Some((i, e));
        }
    }
    None
}

fn accumulate_route(
    out: &[Frame],
    to: Dest,
    gain: f32,
    to_node: &mut [Vec<Frame>],
    to_ports: &mut [BTreeMap<u32, Vec<Frame>>],
    to_host: &mut Vec<Frame>,
) {
    let acc = match to {
        Dest::Node(t) => &mut to_node[t],
        Dest::NodePort { node, port } => to_ports[node].entry(port).or_default(),
        Dest::Host => to_host,
    };
    if acc.len() < out.len() {
        acc.resize(out.len(), [0.0; 2]);
    }
    for (a, f) in acc.iter_mut().zip(out) {
        a[0] += gain * f[0];
        a[1] += gain * f[1];
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::runner::audio_bus::{PassHook, PortRoute, Route};
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<String>>>;

    /// A feedback node: its output depends on its whole history, so a lost or reordered frame shows.
    struct Mix {
        id: usize,
        state: f32,
        every: u32,
        /// The last pass's state, read by a hook through port [`SEEN`].
        out: Vec<Frame>,
    }

    /// Port and `DM` word through which the test hook moves data between nodes.
    pub(crate) const SEEN: u32 = 9;

    impl BusNode for Mix {
        fn in_frames(&self) -> usize {
            2
        }
        fn every(&self) -> u32 {
            self.every
        }
        fn run_pass(&mut self, input: &[Frame]) -> Result<Vec<Frame>, String> {
            for f in input {
                self.state = self.state * 0.5 + f[0] + 0.1 * f[1] + self.id as f32 + 1.0;
            }
            self.out = vec![[self.state, -self.state]; 2];
            Ok(self.out.clone())
        }
        fn port_output(&self, port: u32) -> &[Frame] {
            if port == SEEN {
                &self.out
            } else {
                &[]
            }
        }
        fn write_dm(&mut self, _: u32, words: &[u32]) -> bool {
            self.state += words.iter().map(|&w| f32::from_bits(w)).sum::<f32>();
            true
        }
    }

    pub(crate) fn bus(threads: usize) -> AudioBus {
        let nodes: Vec<Box<dyn BusNode>> = (0..6)
            .map(|id| {
                let every = if id == 5 { 2 } else { 1 };
                Box::new(Mix {
                    id,
                    state: 0.0,
                    every,
                    out: Vec::new(),
                }) as Box<dyn BusNode>
            })
            .collect();
        let to = |from, to| Route {
            from,
            to,
            gain: 0.25,
        };
        let routes = vec![
            to(0, Dest::Node(4)),
            to(1, Dest::Node(4)),
            to(2, Dest::Node(5)),
            to(3, Dest::Node(0)),
            to(4, Dest::Host),
            to(5, Dest::Host),
            to(5, Dest::Node(1)),
        ];
        let mut b = AudioBus::new(nodes, routes).unwrap();
        b.add_port_route(PortRoute {
            from: 0,
            from_port: 1,
            to: Dest::Node(2),
            gain: 1.0,
        })
        .unwrap();
        b.set_threads(threads);
        b
    }

    /// Records the hook calls; `before_touches` is what the test says.
    struct Note(Log, fn(usize) -> u64);

    impl PassHook for Note {
        fn before(&mut self, node: usize, _: &mut [Box<dyn BusNode>]) {
            self.0.lock().unwrap().push(format!("b{node}"));
        }
        fn after(&mut self, node: usize, _: &mut [Box<dyn BusNode>]) {
            self.0.lock().unwrap().push(format!("a{node}"));
        }
        fn before_touches(&self, node: usize) -> u64 {
            (self.1)(node)
        }
        fn after_writes(&self, _: usize) -> u64 {
            0
        }
    }

    fn waves(b: &AudioBus) -> Vec<Vec<usize>> {
        let mut all = Vec::new();
        let mut wave = Vec::new();
        let mut next = 0;
        while next < b.nodes.len() {
            next = b.next_wave(next, &mut wave);
            all.push(wave.clone());
        }
        all
    }

    #[test]
    fn any_thread_count_gives_the_single_thread_output() {
        let mut one = bus(1);
        one.run(500).unwrap();
        assert!(one.host.left.iter().any(|&x| x != 0.0));
        for threads in [2, 3, 6, 40] {
            let mut many = bus(threads);
            assert_eq!(many.threads(), threads.min(6));
            many.run(500).unwrap();
            assert_eq!(many.host, one.host, "{threads} threads");
            assert_eq!(many.node_levels, one.node_levels);
            assert_eq!(many.underruns, one.underruns);
        }
    }

    #[test]
    fn a_hook_without_a_footprint_keeps_the_single_thread_order() {
        struct Plain(Log);
        impl PassHook for Plain {
            fn before(&mut self, node: usize, _: &mut [Box<dyn BusNode>]) {
                self.0.lock().unwrap().push(format!("b{node}"));
            }
            fn after(&mut self, node: usize, _: &mut [Box<dyn BusNode>]) {
                self.0.lock().unwrap().push(format!("a{node}"));
            }
        }
        let log = |threads| {
            let seen = Log::default();
            let mut b = bus(threads);
            b.set_pass_hook(Some(Box::new(Plain(seen.clone()))));
            b.run(3).unwrap();
            let v = seen.lock().unwrap().clone();
            v
        };
        assert_eq!(log(4), log(1));
        assert_eq!(&log(4)[..4], ["b0", "a0", "b1", "a1"]);
    }

    #[test]
    fn a_footprint_splits_the_tick_where_the_hook_reaches() {
        // the hook of node 4 reads nodes 1 and 2, the SY pitch link shape
        let mut b = bus(4);
        b.set_link_hook(Some(Box::new(Note(Log::default(), |n| {
            if n == 4 {
                1 << 1 | 1 << 2
            } else {
                0
            }
        }))));
        assert_eq!(waves(&b), [vec![0, 1, 2, 3], vec![4, 5]]);
        b.tick = 1; // node 5 is not due
        assert_eq!(waves(&b), [vec![0, 1, 2, 3], vec![4]]);
        // without worker threads every node is its own wave
        b.set_threads(1);
        b.tick = 0;
        assert_eq!(waves(&b).len(), 6);
    }

    #[test]
    fn a_node_waits_for_what_its_before_hook_reads_and_for_a_write_into_it() {
        assert!(tied(1, 0, 1, 1), "its before reads node 0");
        assert!(tied(1, 1 << 1, 1, 0), "node 0's after writes it");
        assert!(tied(1, 1 << 7, 1, 1 << 7), "it reads what node 0 writes");
        assert!(!tied(1, 1 << 7, 1, 1 << 8));
        assert!(!tied(1, 0, 1, 1 << 7), "both only read node 7");
        assert!(tied(1, 0, 64, 0), "no bit for node 64");
        assert_eq!((bit(3), bit(64)), (8, 0));
    }

    #[test]
    fn a_failing_pass_names_the_same_tick_and_node_on_any_thread_count() {
        struct Fails(u32);
        impl BusNode for Fails {
            fn in_frames(&self) -> usize {
                0
            }
            fn run_pass(&mut self, _: &[Frame]) -> Result<Vec<Frame>, String> {
                self.0 = self.0.checked_sub(1).ok_or("done")?;
                Ok(vec![])
            }
        }
        let run = |threads| {
            let nodes: Vec<Box<dyn BusNode>> = vec![Box::new(Fails(9)), Box::new(Fails(3))];
            let mut b = AudioBus::new(nodes, vec![]).unwrap();
            b.set_threads(threads);
            (b.run(20), b.tick)
        };
        assert_eq!(run(1), (Err("tick 3 node 1: done".into()), 3));
        assert_eq!(run(2), run(1));
    }
}
