//! Pixel-exact copies of the baked plate and sprites (`baked.rs`).
//!
//! The GPU scales the baked pictures with a filter that softens small print. Once the plate has
//! kept its size for a moment, a worker resamples the 4x pictures to exactly the pixels on the
//! screen, and these copies are drawn one to one instead.

use egui::{ColorImage, Context, Id, Rect, TextureHandle, TextureOptions};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// ASSUMED: how long the size must stay before the copies are made, so a window drag stays smooth.
const SETTLE_S: f64 = 0.12;
/// ASSUMED: how long the decoded pictures (about 110 MB) are kept for the next size.
const KEEP_S: f64 = 15.0;
/// Largest side of a copy. ASSUMED: larger than any window, below every GPU's limit.
const MAX_SIDE: u32 = 8192;

/// Width of the 4x plate and size of the 4x sprite atlas. VERIFIED: the pictures in `assets/baked`,
/// checked by `the_sizes_are_those_of_the_pictures`.
const PLATE_4X_WIDTH: u32 = 10528;
const SPRITES_4X: (u32, u32) = (1012, 1052);

/// What a copy shows, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    /// Size of the whole plate.
    pub plate: (u32, u32),
    /// Visible part of it: x, y, width, height.
    pub part: (u32, u32, u32, u32),
}

impl Want {
    /// `plate` and `view` in screen points at `ppp` pixels per point. `None` if nothing shows, or
    /// if a copy would be larger than the `max_side` of a texture (the 2x tiles are drawn then).
    pub fn new(plate: Rect, view: Rect, ppp: f32, max_side: usize) -> Option<Self> {
        let px = |v: f32| (v * ppp).round();
        let (left, top) = (px(plate.left()), px(plate.top()));
        let size = (px(plate.width()), px(plate.height()));
        let x0 = (px(view.left()) - left).clamp(0.0, size.0);
        let y0 = (px(view.top()) - top).clamp(0.0, size.1);
        let x1 = (px(view.right()) - left).clamp(0.0, size.0);
        let y1 = (px(view.bottom()) - top).clamp(0.0, size.1);
        let part = (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32);
        let want = Self {
            plate: (size.0 as u32, size.1 as u32),
            part,
        };
        let atlas = want.atlas(SPRITES_4X);
        let side = part.2.max(part.3).max(atlas.0).max(atlas.1);
        let fits = side <= MAX_SIDE && side as usize <= max_side;
        (part.2 > 0 && part.3 > 0 && fits).then_some(want)
    }

    /// Size of the sprite atlas at the scale of the plate; `full` is its 4x size.
    fn atlas(&self, full: (u32, u32)) -> (u32, u32) {
        let scale = self.plate.0 as f32 / PLATE_4X_WIDTH as f32;
        let px = |v: u32| ((v as f32 * scale).round() as u32).max(1);
        (px(full.0), px(full.1))
    }

    /// The part as a fraction of the plate.
    pub fn uv(&self) -> Rect {
        let (w, h) = (self.plate.0 as f32, self.plate.1 as f32);
        let (x, y, pw, ph) = self.part;
        Rect::from_min_max(
            egui::pos2(x as f32 / w, y as f32 / h),
            egui::pos2((x + pw) as f32 / w, (y + ph) as f32 / h),
        )
    }
}

/// `rect` moved and resized to whole screen pixels.
pub fn snap(rect: Rect, ppp: f32) -> Rect {
    let px = |v: f32| (v * ppp).round() / ppp;
    Rect::from_min_size(
        egui::pos2(px(rect.left()), px(rect.top())),
        egui::vec2(px(rect.width()), px(rect.height())),
    )
}

/// The finished copies.
#[derive(Clone)]
pub struct Sharp {
    pub want: Want,
    pub plate: TextureHandle,
    pub sprites: TextureHandle,
}

/// The 4x plate and sprite atlas.
type Sources = Arc<[Picture; 2]>;

/// The finished pictures, and the sources for the next size.
type Made = ([ColorImage; 2], Sources);

#[derive(Default)]
struct State {
    /// The decoded pictures and when they were last used.
    sources: Option<(Sources, f64)>,
    done: Option<Sharp>,
    /// The size last asked for and since when.
    seen: Option<(Want, f64)>,
    job: Option<(Want, Receiver<Made>)>,
}

type Shared = Arc<egui::mutex::Mutex<State>>;

/// The copies for `want`, or `None` while they are being made.
pub fn get(ctx: &Context, want: Want) -> Option<Sharp> {
    let shared: Shared = ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(id()).clone());
    let mut state = shared.lock();
    let now = ctx.input(|i| i.time);
    if let Some((made, images)) = &state.job {
        match images.try_recv() {
            Ok(([plate, sprites], sources)) => {
                let made = *made;
                state.sources = Some((sources, now));
                state.done = Some(Sharp {
                    want: made,
                    plate: ctx.load_texture("ndm1_sharp_plate", plate, TextureOptions::NEAREST),
                    sprites: ctx.load_texture(
                        "ndm1_sharp_sprites",
                        sprites,
                        TextureOptions::LINEAR,
                    ),
                });
                state.job = None;
            }
            Err(TryRecvError::Disconnected) => state.job = None,
            Err(TryRecvError::Empty) => {}
        }
    }
    if let Some(done) = state.done.as_ref().filter(|d| d.want == want) {
        let done = done.clone();
        if state.sources.as_ref().is_some_and(|s| now - s.1 > KEEP_S) {
            state.sources = None;
        }
        return Some(done);
    }
    match state.seen {
        Some((seen, since)) if seen == want => {
            if state.job.is_none() && now - since >= SETTLE_S {
                let (tx, rx) = channel();
                let sources = state.sources.take().map(|s| s.0);
                let work = move || {
                    let sources = sources.unwrap_or_else(decode);
                    let _ = tx.send((make(&sources, want), sources));
                };
                if std::thread::Builder::new()
                    .name("ndm1-panel".into())
                    .spawn(work)
                    .is_ok()
                {
                    state.job = Some((want, rx));
                }
            }
        }
        _ => state.seen = Some((want, now)),
    }
    ctx.request_repaint_after(Duration::from_millis(40));
    None
}

/// Frees the pictures and the copies (up to about 200 MB) while the stage panel is not shown.
pub fn release(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Shared>(id()));
}

fn id() -> Id {
    Id::new("ndm1_sharp")
}

fn decode() -> Sources {
    Arc::new([
        Picture::decode(crate::baked::BAKED_PLATE_4X_PNG),
        Picture::decode(crate::baked::BAKED_SPRITES_4X_PNG),
    ])
}

fn make(sources: &Sources, want: Want) -> [ColorImage; 2] {
    let [plate, sprites] = &**sources;
    let atlas = want.atlas((sprites.width as u32, sprites.height as u32));
    [
        plate.resample(want.plate, want.part),
        sprites.resample(atlas, (0, 0, atlas.0, atlas.1)),
    ]
}

/// Premultiplied RGBA pixels.
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Picture {
    fn decode(png: &[u8]) -> Self {
        let img = image::load_from_memory(png).expect("Embedded baked PNG must be valid");
        let img = img.into_rgba8();
        let (width, height) = (img.width() as usize, img.height() as usize);
        let mut pixels = img.into_raw();
        for p in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .filter(|p| p[3] != 255)
        {
            let a = u16::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The `part` (x, y, width, height) of this picture resized to `full`.
    fn resample(&self, full: (u32, u32), part: (u32, u32, u32, u32)) -> ColorImage {
        let columns = weights(self.width, full.0, part.0, part.2);
        let lines = weights(self.height, full.1, part.1, part.3);
        let (w, h) = (columns.len(), lines.len());
        let mut bytes = vec![0u8; w * h * 4];
        // Bands of lines keep the intermediate rows small; a few threads share them.
        let next = std::sync::Mutex::new(lines.chunks(BAND).zip(bytes.chunks_mut(BAND * w * 4)));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 4));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| loop {
                    let band = next.lock().ok().and_then(|mut n| n.next());
                    let Some((lines, out)) = band else { break };
                    self.resample_band(&columns, lines, out);
                });
            }
        });
        ColorImage::from_rgba_premultiplied([w, h], &bytes)
    }

    fn resample_band(&self, columns: &[Taps], lines: &[Taps], bytes: &mut [u8]) {
        let w = columns.len();
        let first = lines.iter().map(|l| l.0).min().unwrap_or(0);
        let last = lines.iter().map(|l| l.0 + l.1.len()).max().unwrap_or(0);
        let mut wide = vec![0f32; w * (last - first) * 4];
        for (y, out) in (first..last).zip(wide.chunks_exact_mut(w * 4)) {
            let row = &self.pixels[y * self.width * 4..][..self.width * 4];
            for ((start, taps), px) in columns.iter().zip(out.as_chunks_mut::<4>().0) {
                for (src, k) in row[start * 4..].as_chunks::<4>().0.iter().zip(taps) {
                    for c in 0..4 {
                        px[c] += f32::from(src[c]) * k;
                    }
                }
            }
        }
        let mut sum = vec![0f32; w * 4];
        for ((start, taps), out) in lines.iter().zip(bytes.chunks_exact_mut(w * 4)) {
            sum.fill(0.0);
            for (i, k) in taps.iter().enumerate() {
                let row = &wide[(start - first + i) * w * 4..][..w * 4];
                for (s, v) in sum.iter_mut().zip(row) {
                    *s += v * k;
                }
            }
            for (o, s) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(sum.as_chunks::<4>().0)
            {
                let a = s[3].round().clamp(0.0, 255.0);
                for c in 0..3 {
                    o[c] = s[c].round().clamp(0.0, a) as u8;
                }
                o[3] = a as u8;
            }
        }
    }
}

/// Output lines of one band of [`Picture::resample`].
const BAND: usize = 32;

/// First source pixel of an output pixel and the weights from there.
type Taps = (usize, Vec<f32>);

/// First source pixel and Lanczos-3 weights of each output pixel `at..at + n` when `source` pixels
/// become `full`.
fn weights(source: usize, full: u32, at: u32, n: u32) -> Vec<Taps> {
    let ratio = source as f32 / full as f32;
    let stretch = ratio.max(1.0);
    let lanczos = |x: f32| {
        if x.abs() < 1e-4 {
            return 1.0;
        }
        if x.abs() >= 3.0 {
            return 0.0;
        }
        let p = std::f32::consts::PI * x;
        3.0 * p.sin() * (p / 3.0).sin() / (p * p)
    };
    (at..at + n)
        .map(|i| {
            let center = (i as f32 + 0.5) * ratio - 0.5;
            let lo = (center - 3.0 * stretch).ceil().max(0.0) as usize;
            let hi = ((center + 3.0 * stretch).floor() as usize).min(source - 1);
            let lo = lo.min(hi);
            let mut taps: Vec<f32> = (lo..=hi)
                .map(|s| lanczos((s as f32 - center) / stretch))
                .collect();
            let sum: f32 = taps.iter().sum();
            taps.iter_mut().for_each(|t| *t /= sum);
            (lo, taps)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    fn picture(width: usize, height: usize, at: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| at(x, y))
            .collect();
        Picture {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn the_same_size_is_an_exact_copy_and_a_part_is_cut_from_the_whole() {
        let p = picture(16, 8, |x, y| [(x * 15) as u8, (y * 30) as u8, 7, 255]);
        let whole = p.resample((16, 8), (0, 0, 16, 8));
        assert_eq!(whole.pixels[3 * 16 + 5].to_array(), [75, 90, 7, 255]);
        let half = p.resample((8, 4), (0, 0, 8, 4));
        let part = p.resample((8, 4), (3, 1, 4, 2));
        assert_eq!(part.size, [4, 2]);
        assert_eq!(part.pixels[0], half.pixels[8 + 3]);
    }

    #[test]
    fn a_flat_colour_stays_flat_and_never_exceeds_its_alpha() {
        let flat = picture(40, 40, |_, _| [10, 200, 30, 255]).resample((13, 13), (0, 0, 13, 13));
        assert!(flat
            .pixels
            .iter()
            .all(|c| c.to_array() == [10, 200, 30, 255]));
        let edge = picture(40, 40, |x, _| if x < 20 { [0; 4] } else { [255; 4] })
            .resample((13, 13), (0, 0, 13, 13));
        assert!(edge.pixels.iter().all(|c| c.r() <= c.a()));
    }

    #[test]
    fn a_plate_partly_outside_the_view_asks_for_the_visible_pixels() {
        let plate = Rect::from_min_size(pos2(-100.0, 20.0), vec2(400.0, 100.0));
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 80.0));
        let want = Want::new(plate, view, 2.0, 8192).expect("visible");
        assert_eq!(want.plate, (800, 200));
        assert_eq!(want.part, (200, 0, 400, 120));
        assert_eq!(want.uv().left(), 0.25);
        assert_eq!(
            Want::new(plate, view.translate(vec2(900.0, 0.0)), 2.0, 8192),
            None
        );
    }

    #[test]
    fn a_snapped_rectangle_lies_on_whole_pixels() {
        let r = snap(
            Rect::from_min_size(pos2(1.23, 4.56), vec2(100.3, 50.7)),
            3.24,
        );
        for v in [r.left(), r.top(), r.right(), r.bottom()] {
            let px = v * 3.24;
            assert!((px - px.round()).abs() < 1e-3, "{px}");
        }
    }

    /// A GPU that takes 2048 pixels keeps the tiles instead of failing on a wider copy.
    #[test]
    fn a_copy_never_exceeds_the_largest_texture() {
        let plate = Rect::from_min_size(pos2(0.0, 0.0), vec2(2632.0, 650.0));
        assert!(Want::new(plate, plate, 1.0, 8192).is_some());
        assert_eq!(Want::new(plate, plate, 1.0, 2048), None);
        // Zoomed in: the visible part is small, the sprites are not.
        let zoomed = Rect::from_min_size(pos2(0.0, 0.0), vec2(26_320.0, 6500.0));
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 300.0));
        assert_eq!(Want::new(zoomed, view, 1.0, 2048), None);
    }

    #[test]
    fn the_sizes_are_those_of_the_pictures() {
        let size = |png| {
            let reader = image::ImageReader::new(std::io::Cursor::new(png));
            let reader = reader.with_guessed_format().expect("in memory");
            reader.into_dimensions().expect("a picture")
        };
        assert_eq!(size(crate::baked::BAKED_PLATE_4X_PNG).0, PLATE_4X_WIDTH);
        assert_eq!(size(crate::baked::BAKED_SPRITES_4X_PNG), SPRITES_4X);
    }

    /// The copies arrive once the size is settled, with the size asked for.
    #[test]
    fn the_worker_delivers_the_copies_after_the_size_settles() {
        let ctx = Context::default();
        let plate = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 98.0));
        let want = Want::new(plate, plate, 1.0, 8192).expect("visible");
        let start = std::time::Instant::now();
        let mut got = None;
        while got.is_none() && start.elapsed().as_secs() < 60 {
            let raw = egui::RawInput {
                time: Some(start.elapsed().as_secs_f64()),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| got = get(ctx, want));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got.expect("in time").plate.size(), [400, 98]);

        let kept = || ctx.data(|d| d.get_temp::<Shared>(id())).is_some();
        assert!(kept());
        release(&ctx);
        assert!(!kept(), "nothing is held for a view that is not shown");
    }
}
