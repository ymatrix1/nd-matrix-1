//! The SY's samples in `lle_engine_run`: the `.nsmp4` files of the recalled program's SAMPLE
//! layers (A, B, C), bound on the ARM side and laid out as the SY's flash, which its own
//! external-port chain reads (`nord_lle::sy_flash`, `docs/research/sy-chain-sample-file.md`).
//!
//! The files come from `--sample` / `--sample-layer`, else from the user's sound library
//! (`NS4_LIBRARY` or `ns4 library set`), matched by the sample ids the booted ARM holds
//! (`nord_lle::sample_resolve`). `--sy-pcm-feed` puts back the older stand-in, the decoded PCM
//! feed of each voice's ring (`docs/research/sample-pitch-census.md` s11).
//!
//! The ARM has no storage model, so the firmware never loads the sample itself: the bind is the
//! stand-in of `BindAtArm`. The files are read at run time and never committed (D20).

use nord_arm::machine::Machine;
use nord_core::cbin::{Nsmp4Instrument, SampleStroke, SampleZone};
use nord_core::sinc::pitch_law::zone_word;
use nord_lle::golden::fw::{NOTE, SAMPLE_BIND_TICK};
use nord_lle::sample_bind::{block_bases, LayerSamples};
use nord_lle::sample_pcm::{ring_pcm, stroke_extent, stroke_tail};
use nord_lle::sample_resolve::{from_library, program_sample_ids};
use nord_sharc::runner::live_sy::VOICES;
use nord_sharc::runner::pcm_feed::{PcmFeed, Stroke, Zones, BLOCK_WORDS};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The files bound in a run.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Bound {
    /// The file of every SAMPLE layer without its own (`--sample`).
    pub default: Option<Vec<u8>>,
    /// `(layer, file)`.
    pub layers: Vec<(usize, Vec<u8>)>,
}

impl Bound {
    pub fn samples(&self) -> LayerSamples<'_> {
        let mut samples = LayerSamples {
            default: self.default.as_deref(),
            ..LayerSamples::default()
        };
        for (layer, file) in &self.layers {
            if let Some(slot) = samples.layers.get_mut(*layer) {
                *slot = Some(file);
            }
        }
        samples
    }
}

#[derive(Default)]
pub struct SampleOpts {
    /// `--sample FILE`: the stand-in `.nsmp4`.
    pub file: Option<PathBuf>,
    /// `--sample-bind-after TICK`: ARM tick of the bind (default [`SAMPLE_BIND_TICK`]).
    pub bind_after: Option<u64>,
    /// `--sample-sty`: also send the sample's `sty` DSP tables (`nord_lle::sample_sty`).
    pub sty: bool,
    /// `--sy-pcm-feed`: the decoded PCM feed of each voice's ring instead of the SY reading the
    /// files from its flash through its own external-port chain.
    pub pcm_feed: bool,
    /// `--sample-layer a|b|c=FILE`, repeatable: the `.nsmp4` of one synth layer; the other
    /// layers keep `--sample`.
    pub layers: Vec<(usize, PathBuf)>,
}

impl SampleOpts {
    /// Takes `flag` if it is a sample option: `Ok(false)` for any other.
    pub fn flag(
        &mut self,
        flag: &str,
        value: &mut dyn FnMut() -> Result<String, String>,
    ) -> Result<bool, String> {
        if flag == "--sample-sty" {
            self.sty = true;
            return Ok(true);
        }
        if flag == "--sy-pcm-feed" {
            self.pcm_feed = true;
            return Ok(true);
        }
        match flag {
            "--sample" => self.file = Some(value()?.into()),
            "--sample-layer" => self.layers.push(layer_file(&value()?)?),
            "--sample-bind-after" => {
                self.bind_after = Some(
                    value()?
                        .parse()
                        .map_err(|e| format!("--sample-bind-after: {e}"))?,
                )
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn is_set(&self) -> bool {
        self.file.is_some()
            || self.bind_after.is_some()
            || self.sty
            || self.pcm_feed
            || !self.layers.is_empty()
    }

    /// The bind tick: the option, else the golden scenario's tick.
    pub fn tick(&self) -> u64 {
        self.bind_after.unwrap_or(SAMPLE_BIND_TICK)
    }

    /// The files named on the command line, read now (`None` without `--sample`).
    pub fn read(&self) -> Result<Option<Bound>, String> {
        if self.file.is_none() && self.bind_after.is_some() {
            return Err("--sample-bind-after needs --sample".into());
        }
        if self.file.is_none() && self.sty {
            return Err("--sample-sty needs --sample".into());
        }
        if self.file.is_none() && !self.layers.is_empty() {
            return Err("--sample-layer needs --sample".into());
        }
        let Some(file) = self.file.as_deref() else {
            return Ok(None);
        };
        Ok(Some(Bound {
            default: Some(read_file(file)?),
            layers: self
                .layers
                .iter()
                .map(|(l, p)| Ok((*l, read_file(p)?)))
                .collect::<Result<_, String>>()?,
        }))
    }

    /// Without `--sample`: the files the recalled program's SAMPLE layers ask for, from the
    /// user's library at `library`, and the lines to report. `None` when no layer gets one (no
    /// SAMPLE layer, no SY chip, no library, or no such sample in it); nothing is an error then,
    /// the layers stay silent as on a keyboard without the sound.
    pub fn for_program(
        &self,
        machine: &mut Machine,
        library: Option<&Path>,
        has_sy: bool,
    ) -> Result<(Option<Bound>, Vec<String>), String> {
        if !has_sy {
            return Ok((None, Vec::new()));
        }
        let ids = program_sample_ids(machine);
        if ids.is_empty() {
            return Ok((None, Vec::new()));
        }
        let Some(library) = library else {
            let note = "the program has SAMPLE layers and no sound library is set (NS4_LIBRARY, \
                        `ns4 library set`): they stay silent";
            return Ok((None, vec![note.to_string()]));
        };
        let found = from_library(library, &ids)?;
        let any = !found.files.is_empty();
        let bound = any.then_some(Bound {
            default: None,
            layers: found.files,
        });
        Ok((bound, found.notes))
    }

    /// Gives the `sy` chip the bound files: as its flash, or as decoded PCM feeds with
    /// `--sy-pcm-feed`.
    pub fn attach(
        &self,
        chips: &mut [nord_lle::engine::ChipNode],
        bound: &Bound,
    ) -> Result<(), String> {
        let samples = bound.samples();
        if self.pcm_feed {
            return feed_sy(chips, &samples);
        }
        for file in samples.files() {
            let inst = Nsmp4Instrument::parse(file).map_err(|e| format!("--sample: {e:?}"))?;
            if inst.strokes.is_empty() {
                return Err("--sample: the sample has no stroke".into());
            }
        }
        if nord_lle::sy_flash::load(chips, &samples) {
            Ok(())
        } else {
            Err("--sample needs an SY chip (SY/core1_sram.bin in the image directory)".into())
        }
    }
}

/// The user's sound library (`NS4_LIBRARY`, else the saved setting).
pub fn user_library() -> Option<PathBuf> {
    let env = std::env::var(nord_core::library_setting::LIBRARY_ENV).ok();
    let config = nord_core::user_config::default_config_path();
    nord_core::library_setting::effective_path(env.as_deref(), config.as_deref())
}

fn read_file(p: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// `a=FILE`, `b=FILE` or `c=FILE` of `--sample-layer`.
fn layer_file(v: &str) -> Result<(usize, PathBuf), String> {
    let parsed = v.split_once('=').and_then(|(l, file)| {
        let layer = ["a", "b", "c"].iter().position(|n| *n == l)?;
        Some((layer, PathBuf::from(file)))
    });
    parsed.ok_or_else(|| format!("--sample-layer wants a|b|c=FILE, got {v}"))
}

/// Velocity whose zones come first, for the fallback by zone word.
const VELOCITY: u8 = 100;

/// `(zone pitch word, a key, a velocity)` of every zone with its own stroke, the zones of
/// [`VELOCITY`] first.
fn zone_keys(zones: &[SampleZone], strokes: &[SampleStroke]) -> Vec<(f32, u8, u8)> {
    let mut seen: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    let first = zones.iter().filter(|z| z.matches(z.key_low, VELOCITY));
    let rest = zones.iter().filter(|z| !z.matches(z.key_low, VELOCITY));
    for z in first.chain(rest) {
        let Some(s) = strokes.iter().find(|s| s.stroke_id == z.stroke_id) else {
            continue;
        };
        if seen.contains(&z.stroke_id) {
            continue;
        }
        seen.push(z.stroke_id);
        // the rate floor of the native loader, so the words match the census
        let word = zone_word(i32::from(z.root_key), f64::from(s.sample_rate.max(8000)));
        out.push((word, z.key_low, z.vel_high));
    }
    out
}

/// The ring frames of the stroke that serves `key` at `velocity`.
fn ring_of(sample: &[u8], key: u8, velocity: u8) -> Result<Vec<f32>, String> {
    // the tail the ARM would send for this stroke (not one sample's words for every sample)
    let (c0, c1) = stroke_tail(sample, key, velocity)?;
    ring_pcm(sample, key, velocity, c0, c1)
}

/// The strokes of the file whose flash blocks start at `base` ([`block_bases`]).
fn strokes_of(sample: &[u8], base: u32) -> Result<Vec<Stroke>, String> {
    let inst = Nsmp4Instrument::parse(sample).map_err(|e| format!("{e:?}"))?;
    zone_keys(&inst.zones, &inst.strokes)
        .into_iter()
        .map(|(word, key, velocity)| {
            let (start, words) = stroke_extent(sample, key, velocity)?;
            Ok(Stroke {
                word,
                start: start + base * BLOCK_WORDS,
                words,
                frames: ring_of(sample, key, velocity)?,
            })
        })
        .collect()
}

/// One feed per SY voice (each has its own ring, and a layer B or C sounds on a voice above 0).
/// Voice 0 alone plays `fallback` before the ARM's words, as the single feed did.
fn voice_feeds(fallback: Vec<f32>, zones: Zones) -> Vec<PcmFeed> {
    let mut fallback = Some(fallback);
    (0..VOICES)
        .map(|v| {
            PcmFeed::new(v, fallback.take().unwrap_or_default()).with_zones(Arc::clone(&zones))
        })
        .collect()
}

/// Gives the `sy` chip the decoded strokes of the bound files as the rings of its voices: each
/// ring follows the stream address and zone word the ARM writes, so every layer plays its own
/// sample's zone (the stroke of note 60 of the first file stands in on voice 0 until there is
/// one). `Err` when a file does not decode or no chip is named `sy`.
pub fn feed_sy(
    chips: &mut [nord_lle::engine::ChipNode],
    samples: &LayerSamples,
) -> Result<(), String> {
    let files = samples.files();
    let mut strokes = Vec::new();
    for (file, base) in files.iter().zip(block_bases(&files)) {
        strokes.extend(strokes_of(file, base)?);
    }
    let zones: Zones = strokes.into();
    if zones.is_empty() {
        return Err("--sample: no zone with a stroke".into());
    }
    // a sample with no zone for note 60 is silent until the ARM's word
    let first = files.first().copied().unwrap_or_default();
    let pcm = ring_of(first, NOTE, VELOCITY).unwrap_or_default();
    let mut fed = false;
    for c in chips.iter_mut().filter(|c| c.name == "sy") {
        let feeds = voice_feeds(pcm.clone(), Arc::clone(&zones));
        fed |= c.node.set_pcm_feeds(feeds);
    }
    if fed {
        Ok(())
    } else {
        Err("--sample needs an SY chip (SY/core1_sram.bin in the image directory)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(o: &mut SampleOpts, f: &str, v: &str) -> Result<bool, String> {
        o.flag(f, &mut || Ok(v.to_string()))
    }

    #[test]
    fn flags_are_parsed_and_foreign_flags_left_alone() {
        let mut o = SampleOpts::default();
        assert!(!o.is_set());
        assert_eq!(take(&mut o, "--sample", "s.nsmp4"), Ok(true));
        assert_eq!(take(&mut o, "--sample-bind-after", "300"), Ok(true));
        assert_eq!(take(&mut o, "--ticks", "5"), Ok(false));
        assert!(take(&mut o, "--sample-bind-after", "x").is_err());
        assert!(o.is_set());
        assert_eq!(o.tick(), 300);
        assert_eq!(SampleOpts::default().tick(), SAMPLE_BIND_TICK);
    }

    #[test]
    fn the_flash_chain_is_the_default_and_the_pcm_feed_an_opt_out() {
        let bad = Bound {
            default: Some(b"nope".to_vec()),
            layers: Vec::new(),
        };
        let mut o = SampleOpts::default();
        assert!(!o.pcm_feed);
        let chain = o.attach(&mut [], &bad).unwrap_err();
        assert!(chain.starts_with("--sample: "), "{chain}");
        assert_eq!(take(&mut o, "--sy-pcm-feed", "unused"), Ok(true));
        assert!(o.is_set() && o.pcm_feed);
        assert!(o.attach(&mut [], &bad).is_err());
    }

    #[test]
    fn bound_files_fill_their_layers() {
        let bound = Bound {
            default: Some(vec![1]),
            layers: vec![(1, vec![2]), (7, vec![3])],
        };
        let s = bound.samples();
        assert_eq!(s.default, Some(&[1u8][..]));
        assert_eq!(s.layers, [None, Some(&[2u8][..]), None]);
    }

    #[test]
    fn a_program_without_sample_layers_asks_for_no_file() {
        let mut m = Machine::new();
        m.bus.mem.map(0xC000_0000, 0x0100_0000);
        let o = SampleOpts::default();
        assert_eq!(o.for_program(&mut m, None, true), Ok((None, vec![])));
        assert_eq!(o.for_program(&mut m, None, false), Ok((None, vec![])));
    }

    #[test]
    fn a_bind_tick_without_a_file_is_refused_and_a_missing_file_names_itself() {
        let mut o = SampleOpts::default();
        assert_eq!(o.read(), Ok(None));
        o.bind_after = Some(1);
        assert!(o.read().is_err());
        let mut s = SampleOpts::default();
        assert_eq!(take(&mut s, "--sample-sty", "unused"), Ok(true));
        assert!(s.is_set() && s.read().unwrap_err().contains("--sample-sty"));
        o.file = Some("no/such.nsmp4".into());
        assert!(o.read().unwrap_err().contains("no/such.nsmp4"));
    }

    #[test]
    fn every_stroke_is_fed_once_and_the_velocity_100_zones_come_first() {
        let zone = |root_key, key_low, stroke_id, vel_low| SampleZone {
            zone_index: 0,
            root_key,
            key_low,
            key_high: key_low + 11,
            vel_low,
            vel_high: 127,
            stroke_id,
        };
        let stroke = |stroke_id| SampleStroke {
            stroke_id,
            chunk_id: 11,
            payload_bytes: 0,
            root_key: 0,
            sample_rate: 35_000,
            channels: 1,
        };
        let zones = [
            zone(72, 78, 2, 101),
            zone(48, 42, 0, 1),
            zone(60, 54, 1, 1),
            // the same stroke again, and a zone without its stroke
            zone(60, 66, 1, 1),
            zone(84, 90, 9, 1),
        ];
        let got = zone_keys(&zones, &[stroke(0), stroke(1), stroke(2)]);
        let word = |root| zone_word(root, 35_000.0).to_bits();
        let got: Vec<(u32, u8, u8)> = got.iter().map(|(w, k, v)| (w.to_bits(), *k, *v)).collect();
        assert_eq!(
            got,
            [
                (word(48), 42, 127),
                (word(60), 54, 127),
                (word(72), 78, 127)
            ]
        );
    }

    #[test]
    fn layer_files_are_parsed_and_need_a_common_sample() {
        assert_eq!(layer_file("a=x.nsmp4"), Ok((0, "x.nsmp4".into())));
        assert_eq!(layer_file("c=y=z"), Ok((2, "y=z".into())));
        for bad in ["d=x", "x.nsmp4"] {
            assert!(layer_file(bad).unwrap_err().contains(bad));
        }
        let mut o = SampleOpts::default();
        assert_eq!(take(&mut o, "--sample-layer", "b=no/such"), Ok(true));
        assert!(o.is_set() && o.read().unwrap_err().contains("needs --sample"));
        o.file = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").into());
        let e = o.read().unwrap_err();
        assert!(e.contains("no/such"), "{e}");
    }

    /// Needs the local images (`NS4_LLE_DIR`) with `arm/eeprom-octave.bin`, a program whose only
    /// sounding layer is a SAMPLE layer A an octave down, and `arm/sample-octave.nsmp4`, its
    /// sample with a zone rooted near key 48 that is tuned to its key. Prints `SKIPPED` without
    /// them (D20: none of it is committed). How to make them, with a factory program that
    /// qualifies: `docs/research/sample-pitch-census.md` s10.
    #[test]
    fn a_layer_an_octave_down_sounds_an_octave_below_the_key() {
        let Some((dir, eeprom, sample)) = std::env::var_os("NS4_LLE_DIR").and_then(|d| {
            let dir = PathBuf::from(d);
            let eeprom = std::fs::read(dir.join("arm/eeprom-octave.bin")).ok()?;
            let sample = dir.join("arm/sample-octave.nsmp4");
            sample.is_file().then_some((dir, eeprom, sample))
        }) else {
            nord_testskip::skip(
                "NS4_LLE_DIR without arm/eeprom-octave.bin and sample-octave.nsmp4",
            );
            return;
        };
        let left = render(&dir, &eeprom, &sample);
        let (mag_48, best) = levels(&left);
        assert!(
            mag_48 > 0.5 * best,
            "key 60 on a layer at octave -1: the fundamental of note 48 (130.8 Hz) is not a main \
             component ({mag_48:.2} of {best:.2})"
        );
    }

    /// `(level at note 48, level of the strongest component)` from 40 to 1500 Hz, over 200 ms
    /// from 30 ms after the sound starts.
    fn levels(left: &[f64]) -> (f64, f64) {
        let rate = nord_sharc::audio_clock::FRAME_RATE_HZ;
        let on = left.iter().position(|x| x.abs() > 1e-4).expect("a sound");
        let seg = &left[on + (0.03 * rate) as usize..on + (0.23 * rate) as usize];
        // a Hann window, so a component does not leak into its neighbours
        let mag = |hz: f64| {
            let (mut re, mut im) = (0f64, 0f64);
            for (k, x) in seg.iter().enumerate() {
                let turn = std::f64::consts::TAU * k as f64;
                let y = x * (0.5 - 0.5 * (turn / seg.len() as f64).cos());
                let a = turn * hz / rate;
                re += y * a.cos();
                im += y * a.sin();
            }
            re.hypot(im)
        };
        let best = (40..=1500).map(|hz| mag(f64::from(hz))).fold(0.0, f64::max);
        let mag_48 = (129..=133).map(|hz| mag(f64::from(hz))).fold(0.0, f64::max);
        (mag_48, best)
    }

    /// The left channel of key 60: a run of the whole harness on a copy of `dir` whose EEPROM is
    /// `eeprom`.
    fn render(dir: &std::path::Path, eeprom: &[u8], sample: &std::path::Path) -> Vec<f64> {
        let tmp = std::env::temp_dir().join(format!("lle_sample_octave_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        for sub in ["arm", "FX", "PNO", "ORG", "SY"] {
            std::fs::create_dir_all(tmp.join(sub)).unwrap();
            for f in std::fs::read_dir(dir.join(sub)).unwrap() {
                let f = f.unwrap();
                if f.file_name() != "eeprom.bin" {
                    std::fs::copy(f.path(), tmp.join(sub).join(f.file_name())).unwrap();
                }
            }
        }
        std::fs::write(tmp.join("arm/eeprom.bin"), eeprom).unwrap();
        let wav = tmp.join("out.wav");
        let args = [
            "--dir",
            tmp.to_str().unwrap(),
            "--sample",
            sample.to_str().unwrap(),
            "--wav",
            wav.to_str().unwrap(),
            "--note-on",
            "2000:60:100",
            "--ticks",
            "8000",
            "--runs",
            "1",
            "--keep-boot-ports",
            "--volume",
            "127",
            "--fx-routing",
            "firmware",
        ];
        crate::run(&args.map(String::from)).unwrap();
        // float stereo after a 44 byte header: the left channel
        let bytes = std::fs::read(&wav).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
        bytes[44..]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| f64::from(f32::from_le_bytes([c[0], c[1], c[2], c[3]])))
            .collect()
    }

    #[test]
    fn every_voice_is_fed_and_only_voice_zero_has_a_fallback() {
        let zones: Zones = Arc::new([Stroke {
            word: 0.02,
            start: 0,
            words: 1,
            frames: vec![1.0; 2],
        }]);
        let feeds = voice_feeds(vec![9.0; 2], zones);
        assert_eq!(feeds.len(), VOICES as usize);
        for (v, f) in (0..).zip(&feeds) {
            assert_eq!((f.voice, f.zones.len()), (v, 1));
            assert_eq!(f.samples.is_empty(), v > 0, "voice {v}");
        }
    }

    #[test]
    fn feeding_without_an_sy_chip_is_an_error() {
        let bytes = [0u8; 4];
        let samples = LayerSamples {
            default: Some(&bytes),
            ..LayerSamples::default()
        };
        assert!(feed_sy(&mut [], &samples).is_err());
    }
}
