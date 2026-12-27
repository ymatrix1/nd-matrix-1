//! Inter-chip audio bus of the LLE system (bean `ns4-lle4`): stereo frames produced by the tone
//! chips (ORG, PNO, SY1SY2, SMP) travel into the FX cores and out to a host stereo buffer, with no
//! WAV hand-over in between.
//!
//! The real path is SPORT/DAI audio DMA between the chips (`dsp-peripherals-audio.md`: the transmit
//! side never appears as a DSP access, so the transfer is modelled by its effect, like the ARM
//! messages of [`super::msg`]). Model, everything ASSUMED until a bus capture exists:
//!
//! - one **tick** = one base period of the system (the pass period of the fastest chip); a node
//!   with `every() = k` runs a pass on every k-th tick;
//! - every node reads `in_frames()` stereo frames per pass from its input FIFO (zero padded and
//!   counted in [`AudioBus::underruns`] when the FIFO is short) and returns the frames its pass
//!   produced;
//! - frames produced in tick `t` reach their destination at the end of tick `t`, so a consumer
//!   sees them from tick `t + 1` on: one pass of latency per hop, whatever the node order, which
//!   keeps the result independent of how the nodes are scheduled (sequential here, threads later).
//!   ASSUMED simplification: the firmware's two half rings give a chip to chip hop two periods
//!   (`docs/research/dsp-pass-phase.md` s2), a constant delay this bus does not model;
//! - several routes into one destination add sample by sample, each times its `gain`;
//! - [`Dest::Host`] appends to the host stereo buffer, which is the system output.
//!
//! A warmed-up tick does not allocate: the per-tick buffers live in [`scratch`] and are reused, the
//! nodes write their frames with [`BusNode::run_pass_into`], and [`AudioBus::reserve_host`] sizes
//! the host buffer (test `crates/nord-lle/tests/engine_no_alloc.rs`). The system is still slower
//! than real time (`docs/research/sharc-lle-realtime.md`).
//!
//! [`AudioBus::set_threads`] (opt-in, offline oracle only) runs the passes of one tick on worker
//! threads with the same result: a pass reads only frames of earlier ticks, so passes of one tick
//! are independent except through a [`PassHook`], which names the nodes each of its calls reaches.
use std::collections::VecDeque;

#[cfg(test)]
mod hook_data_tests;
mod pool;
mod scratch;
mod tick;
use pool::Pool;
use scratch::Scratch;

/// One stereo frame `[left, right]`.
pub type Frame = [f32; 2];

/// Observer of the node passes (opt-in, offline oracle only): the LLE core aliases use it to move
/// memory words between chips at pass boundaries instead of tick boundaries.
pub trait PassHook {
    /// Called right before node `node` runs a pass.
    fn before(&mut self, _node: usize, _nodes: &mut [Box<dyn BusNode>]) {}
    /// Called right after node `node` ran a pass.
    fn after(&mut self, _node: usize, _nodes: &mut [Box<dyn BusNode>]) {}
    /// The nodes other than `node` that `before` of `node` reads or writes, one bit per node
    /// index. A node whose `after` leaves hook state that this `before` uses counts too. The
    /// default (all nodes) keeps the single-thread order.
    fn before_touches(&self, _node: usize) -> u64 {
        u64::MAX
    }
    /// The nodes other than `node` that `after` of `node` reads or writes (same bits and
    /// default). A read counts: beside `node`, a later node has already run its pass.
    fn after_writes(&self, _node: usize) -> u64 {
        u64::MAX
    }
}

/// A chip (or any test double) the bus can run.
pub trait BusNode: Send {
    /// Hands an FX core 2 pass hand-over to a device hook (`false`) or back to the built-in
    /// stand-in (`true`, the default); `false` returned when the node has no such drive.
    fn set_fx_peer(&mut self, _on: bool) -> bool {
        false
    }

    /// Stereo frames the node consumes per pass (0 for a pure source).
    fn in_frames(&self) -> usize;
    /// Frames a pass takes from each auxiliary input port; differs from `in_frames` only after
    /// `detach_input`.
    fn port_frames(&self) -> usize {
        self.in_frames()
    }
    /// Runs a pass on every `every()`-th tick (at least 1).
    fn every(&self) -> u32 {
        1
    }
    /// The core behind the node, for inspection (None for a test double).
    fn core_mut(&mut self) -> Option<&mut crate::core::Core> {
        None
    }
    /// Gives an SY node decoded PCM feeds for its source rings (`pcm_feed.rs`); `false` when the
    /// node is not an SY.
    fn set_pcm_feeds(&mut self, _feeds: Vec<crate::runner::pcm_feed::PcmFeed>) -> bool {
        false
    }
    /// Gives an SY node an external memory image behind its external-port DMA chain: `words` as the
    /// logical sample flash words from `logical_start` on, in pages behind an identity page table
    /// (`periph::epchain::load_pages`, ASSUMED table) and no PCM feed (the chain delivers the
    /// packed stream to the unpacker). It replaces what was loaded before. `false` when the node
    /// is not an SY.
    fn set_chain_stream(&mut self, _logical_start: u32, _words: &[u32]) -> bool {
        false
    }
    /// [`BusNode::set_chain_stream`] that keeps what is loaded, for a further file.
    fn add_chain_stream(&mut self, _logical_start: u32, _words: &[u32]) -> bool {
        false
    }
    /// Loads `words` into the external-port memory of an SY node at word address `base` (the bank 3
    /// window, `0x0C00_0000`, plus a physical page offset), leaving its page table to the ARM, and
    /// switches the PCM feeds off (the chain delivers the data). `false` when
    /// the node is not an SY.
    fn load_ext(&mut self, _base: u32, _words: &[u32]) -> bool {
        false
    }
    /// Makes an SY or SMP node read its output frame from a bus word pair instead of the ring
    /// (`live_bus::BusTap`); `false` when the node is neither.
    fn set_bus_tap(&mut self, _tap: crate::runner::live_bus::BusTap) -> bool {
        false
    }
    /// Paces an SY or SMP node's ARM pairs after its `calls`-th FIFO feed (`SyModel::with_pace_after`);
    /// `false` when the node is neither.
    fn set_pace_after(&mut self, _calls: u64, _pace: usize) -> bool {
        false
    }
    /// Lets an SY node keep receiving queued ARM pairs while its interrupt waits in the flash
    /// service loop (`sy_service_feed.rs`); `false` when the node is neither SY nor SMP.
    fn set_service_feed(&mut self, _on: bool) -> bool {
        false
    }
    /// Checksum jobs the service feed dropped (0 for a node without one).
    fn checksum_skipped(&self) -> u64 {
        0
    }
    /// Runs one pass with `input` (exactly `in_frames()` frames) and returns the frames produced.
    fn run_pass(&mut self, input: &[Frame]) -> Result<Vec<Frame>, String>;
    /// Runs a pass with additional, separately routed frame ports. The default node ignores ports.
    fn run_pass_with_ports(
        &mut self,
        input: &[Frame],
        _ports: &[(u32, &[Frame])],
    ) -> Result<Vec<Frame>, String> {
        self.run_pass(input)
    }
    /// [`BusNode::run_pass_with_ports`] into a buffer the caller keeps: `out` is replaced by the
    /// frames of the pass. A node on a path that must not allocate overrides this.
    fn run_pass_into(
        &mut self,
        input: &[Frame],
        ports: &[(u32, &[Frame])],
        out: &mut Vec<Frame>,
    ) -> Result<(), String> {
        *out = self.run_pass_with_ports(input, ports)?;
        Ok(())
    }
    /// Queues one ARM message (`word1` = DM word or FIFO address, `word2` = value) for delivery
    /// before the node's next pass (the live path of `ns4-lle5`). `false` when the node takes none.
    fn post(&mut self, _word1: u32, _word2: u32) -> bool {
        false
    }
    /// Frames produced on auxiliary output port `port` during the last pass (empty by default).
    fn port_output(&self, _port: u32) -> &[Frame] {
        &[]
    }
    /// Opts an SMP node in or out of recording its whole transmit units on
    /// `audio_bus_sy::SMP_UNIT_PORT`.
    fn set_unit_port(&mut self, _on: bool) -> bool {
        false
    }
    /// Opts an FX core node into the firmware pass rate (D1520): a pass on every tick, and its 4
    /// output frames, which are at twice the frame rate, reduced to the 2 of the tick. `false` when
    /// the node is not an FX core node.
    fn set_fx_fw_rate(&mut self, _on: bool) -> bool {
        false
    }
    /// Leaves the half-selector word of a core node (the FX ping selector, PNO core 1's ping-pong
    /// pointer) to the caller, who moves the rings over the SPORT DMA model; `false` when the node
    /// has no core.
    fn set_dma_select(&mut self, _on: bool) -> bool {
        false
    }
    /// Writes `words` into the node's `DM` from word `at` on, as a serial receive DMA of another
    /// chip would ([`AudioBus::set_link_hook`]); `false` when the node has no core.
    fn write_dm(&mut self, at: u32, words: &[u32]) -> bool {
        let Some(core) = self.core_mut() else {
            return false;
        };
        for (addr, &word) in (at..).zip(words) {
            let _ = core.dm_write(addr, word);
        }
        true
    }
    /// Opts an SY node in or out of recording per-layer output ports (words 2..3 and 4..5).
    fn set_layer_ports(&mut self, _on: bool) -> bool {
        false
    }
    /// Stops the node writing bus frames into its input block, so a caller can fill that memory
    /// itself (the LLE firmware routing); `false` when the node is not a core node.
    fn detach_input(&mut self) -> bool {
        false
    }
    /// Opts a tone-chip core node in or out of adding its synth voice channel records to its
    /// output frames (`audio_bus_voice::VoiceTap`); `false` when the node is not a core node.
    fn set_voice_tap(&mut self, _on: bool) -> bool {
        false
    }
}

/// Where a route delivers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// Input FIFO of node `n`.
    Node(usize),
    /// Auxiliary frame port `port` of node `node`, kept separate from its main input.
    NodePort { node: usize, port: u32 },
    /// The host stereo buffer.
    Host,
}

/// One connection of the bus: the output of node `from` times `gain` into `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    pub from: usize,
    pub to: Dest,
    pub gain: f32,
}

/// Auxiliary port-to-destination connection: output port `from_port` of node `from` times `gain`
/// into `to` (opt-in per-layer routing, bean `ns4-n14d`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortRoute {
    pub from: usize,
    pub from_port: u32,
    pub to: Dest,
    pub gain: f32,
}

/// The host stereo output.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stereo {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

/// Nodes, routes, FIFOs and the host buffer.
pub struct AudioBus {
    nodes: Vec<Box<dyn BusNode>>,
    /// Pass observer, `None` = off ([`AudioBus::set_pass_hook`]).
    hook: Option<Box<dyn PassHook>>,
    /// Shared device model, `None` = none ([`AudioBus::set_device_hook`]).
    device: Option<Box<dyn PassHook>>,
    /// Standing chip to chip link, `None` = none ([`AudioBus::set_link_hook`]).
    link: Option<Box<dyn PassHook>>,
    routes: Vec<Route>,
    port_routes: Vec<PortRoute>,
    fifos: Vec<VecDeque<Frame>>,
    port_fifos: Vec<std::collections::BTreeMap<u32, VecDeque<Frame>>>,
    /// The system output so far.
    pub host: Stereo,
    /// Ticks run so far.
    pub tick: u64,
    /// Frames each node was short of at its passes (zero padded).
    pub underruns: Vec<u64>,
    /// Host wall time spent in each node's passes, nanoseconds (a measurement, not part of the
    /// deterministic output).
    pub node_ns: Vec<u64>,
    /// What each node took in and put out so far (input side, output side).
    pub node_levels: Vec<NodeLevels>,
    scratch: Scratch,
    /// Worker threads of the passes, `None` = the calling thread runs them all.
    pool: Option<Pool>,
}

/// Level statistics of one signal point: peak, RMS and first non-zero tick over the finite samples;
/// `non_finite` counts the NaN and infinite ones, which are left out of the other fields, so a node
/// that outputs NaN does not read as a clean 0.0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub peak: f32,
    sumsq: f64,
    pub samples: u64,
    /// NaN or infinite samples seen (not in `peak`, RMS or `samples`).
    pub non_finite: u64,
    /// First tick with a non-zero sample.
    pub first_nonzero_tick: Option<u64>,
}

impl Level {
    /// Folds `frames` seen at `tick`.
    pub fn add(&mut self, frames: &[Frame], tick: u64) {
        for x in frames.iter().flatten() {
            if !x.is_finite() {
                self.non_finite += 1;
                continue;
            }
            self.peak = self.peak.max(x.abs());
            self.sumsq += f64::from(*x).powi(2);
            self.samples += 1;
            if *x != 0.0 && self.first_nonzero_tick.is_none() {
                self.first_nonzero_tick = Some(tick);
            }
        }
    }

    /// RMS over all samples folded so far.
    pub fn rms(&self) -> f64 {
        (self.sumsq / self.samples.max(1) as f64).sqrt()
    }
}

/// Input and output [`Level`] of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NodeLevels {
    pub input: Level,
    pub output: Level,
}

impl AudioBus {
    /// A bus over `nodes` (indexed in order) and `routes`; a route that names a missing node is
    /// an error.
    pub fn new(nodes: Vec<Box<dyn BusNode>>, routes: Vec<Route>) -> Result<Self, String> {
        let n = nodes.len();
        for r in &routes {
            let bad = |i: usize| format!("route {r:?}: node {i} does not exist ({n} nodes)");
            if r.from >= n {
                return Err(bad(r.from));
            }
            if let Some(t) = r.to.node() {
                if t >= n {
                    return Err(bad(t));
                }
            }
        }
        let mut port_fifos = vec![std::collections::BTreeMap::new(); n];
        for route in &routes {
            if let Dest::NodePort { node, port } = route.to {
                port_fifos[node].entry(port).or_default();
            }
        }
        Ok(Self {
            hook: None,
            device: None,
            link: None,
            fifos: vec![VecDeque::new(); n],
            port_fifos,
            underruns: vec![0; n],
            node_ns: vec![0; n],
            node_levels: vec![NodeLevels::default(); n],
            nodes,
            routes,
            port_routes: Vec::new(),
            host: Stereo::default(),
            tick: 0,
            scratch: Scratch::new(n),
            pool: None,
        })
    }

    /// Adds an opt-in [`PortRoute`] (validates node indices and ensures any target port FIFO).
    pub fn add_port_route(&mut self, route: PortRoute) -> Result<(), String> {
        let n = self.nodes.len();
        let bad = |i: usize| format!("port route {route:?}: node {i} does not exist ({n} nodes)");
        if route.from >= n {
            return Err(bad(route.from));
        }
        if let Some(t) = route.to.node() {
            if t >= n {
                return Err(bad(t));
            }
        }
        if let Dest::NodePort { node, port } = route.to {
            self.port_fifos[node].entry(port).or_default();
        }
        self.port_routes.push(route);
        Ok(())
    }

    /// Makes room for `frames` more host frames, so that ticks up to there do not grow the buffer.
    pub fn reserve_host(&mut self, frames: usize) {
        self.host.left.reserve(frames);
        self.host.right.reserve(frames);
    }

    /// Frames waiting in the input FIFO of node `n`.
    pub fn queued(&self, n: usize) -> usize {
        self.fifos[n].len()
    }

    /// The `every()` of node `n` (1 for a missing node).
    pub fn every(&self, n: usize) -> u32 {
        self.nodes.get(n).map_or(1, |x| x.every())
    }

    /// Hands an ARM message to node `n` (see [`BusNode::post`]); `false` when it takes none.
    pub fn post(&mut self, n: usize, word1: u32, word2: u32) -> bool {
        self.nodes.get_mut(n).is_some_and(|x| x.post(word1, word2))
    }

    /// Puts `frames` in front of node `n`'s FIFO contents (start-up fill, host input).
    pub fn push_input(&mut self, n: usize, frames: &[Frame]) {
        self.fifos[n].extend(frames.iter().copied());
    }

    /// Runs the passes on `threads` threads, the calling one included (0 and 1 = that one only,
    /// the default). The output does not depend on the count.
    pub fn set_threads(&mut self, threads: usize) {
        let workers = threads.min(self.nodes.len()).saturating_sub(1);
        self.pool = (workers > 0).then(|| Pool::new(workers, self.nodes.len()));
    }

    /// Threads the passes run on.
    pub fn threads(&self) -> usize {
        self.pool.as_ref().map_or(1, |p| p.workers() + 1)
    }

    /// Runs `ticks` ticks.
    pub fn run(&mut self, ticks: u32) -> Result<(), String> {
        (0..ticks).try_for_each(|_| self.run_tick())
    }

    /// Installs (or removes) the standing chip to chip link. It runs before the observer and
    /// replacing the observer leaves it in place.
    pub fn set_link_hook(&mut self, link: Option<Box<dyn PassHook>>) {
        self.link = link;
    }

    /// Installs (or removes) a shared device model: a peripheral two chips both drive, run around
    /// their passes. Its own slot, so that it does not replace the standing link.
    pub fn set_device_hook(&mut self, device: Option<Box<dyn PassHook>>) {
        self.device = device;
    }

    /// Installs (or removes) the pass observer.
    pub fn set_pass_hook(&mut self, hook: Option<Box<dyn PassHook>>) {
        self.hook = hook;
    }

    /// The nodes, for inspection after a run.
    pub fn nodes_mut(&mut self) -> &mut [Box<dyn BusNode>] {
        &mut self.nodes
    }
}

impl Dest {
    /// Node index when this destination feeds a bus node.
    pub fn node(self) -> Option<usize> {
        match self {
            Self::Node(node) | Self::NodePort { node, .. } => Some(node),
            Self::Host => None,
        }
    }
}

#[cfg(test)]
#[path = "audio_bus/tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
mod api_tests {
    use super::Dest;

    #[test]
    fn destination_node_identifies_main_and_auxiliary_routes() {
        assert_eq!(Dest::Node(2).node(), Some(2));
        assert_eq!(Dest::NodePort { node: 3, port: 1 }.node(), Some(3));
        assert_eq!(Dest::Host.node(), None);
    }
}
