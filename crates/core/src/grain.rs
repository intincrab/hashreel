//! Source grain: each rendered frame carries a slice of the reel's own link
//! as faint film grain. A downloaded, re-encoded, resized or re-timed copy of
//! the video still contains the code that made it.
//!
//! Layout. The frame is divided into a grid of cells, 96 along the short
//! side, so the grid scales with the picture. Each cell's value is spread
//! into a smooth, continuous field (linear interpolation between cell
//! centres, so there is no visible lattice or plateau) that nudges brightness up or
//! down, harder where the picture is busy
//! (texture hides it) and gently on flat areas. A frame carries one 192-bit
//! packet: [index u8][count u8][total length u16][16 data bytes][CRC-32],
//! protected by a rate-½ convolutional code that the reader decodes with
//! soft-decision Viterbi.
//! Which bit a cell carries, and its sign, come from a keyed hash of
//! (packet index, cell), so a reader can tell which packet a frame holds
//! without knowing the frame number. Packets repeat with a prime period
//! (at least 7, so it shares no factor with common frame-rate conversions
//! like 30→24 fps, which drops every 5th frame): frame f carries packet
//! (f mod period) mod count.
//!
//! Reading. Cell responses are matched-filtered. The temporal mean is
//! subtracted (removing everything that doesn't change, which in motion
//! graphics is most of the picture) and a spatial high-pass is applied.
//! Every candidate packet pattern is scored, and the soft bits of each
//! frame are added to the best one. Many frames → many repetitions → enough
//! signal to read the packets, even when each frame alone is too noisy.

use tiny_skia::Pixmap;

pub const GRID_SHORT: u32 = 96;
pub const DATA_BYTES: usize = 16;
/// Bits of one packet before error correction.
pub const INFO_BITS: usize = 8 + 8 + 16 + DATA_BYTES * 8 + 32;
const TAIL: usize = 6;
/// Bits woven into a frame: rate-½ convolutional code (K = 7) plus tail.
pub const PACKET_BITS: usize = 2 * (INFO_BITS + TAIL);
pub const MAX_PACKETS: usize = 128;
/// Default grain amplitude, in 8-bit levels at the centre of a cell.
pub const DEFAULT_STRENGTH: f32 = 3.0;

const KEY: u64 = 0x6861_7368_7265_656c; // "hashreel"

/// Repeat period for `count` packets: the smallest prime ≥ max(count, 7).
pub fn cycle(count: usize) -> usize {
    let is_prime = |n: usize| {
        n >= 2
            && (2..)
                .take_while(|d| d * d <= n)
                .all(|d| !n.is_multiple_of(d))
    };
    (count.max(7)..).find(|&n| is_prime(n)).unwrap()
}

/// Packet carried by frame slot `slot` (frame number plus phase).
fn packet_for(slot: i64, count: usize) -> usize {
    (slot.rem_euclid(cycle(count) as i64) as usize) % count
}

fn mix64(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Grid size (columns, rows) for a frame of this size.
pub fn grid(width: u32, height: u32) -> (u32, u32) {
    if width >= height {
        (
            (GRID_SHORT as f64 * width as f64 / height as f64).round() as u32,
            GRID_SHORT,
        )
    } else {
        (
            GRID_SHORT,
            (GRID_SHORT as f64 * height as f64 / width as f64).round() as u32,
        )
    }
}

/// For each cell of packet `index`: which bit it carries and with what sign.
fn pattern(index: usize, cells: usize) -> Vec<(u16, f32)> {
    (0..cells)
        .map(|c| {
            let h = mix64(KEY ^ mix64(((index as u64) << 32) | c as u64));
            (
                (h % PACKET_BITS as u64) as u16,
                if (h >> 63) == 1 { 1.0 } else { -1.0 },
            )
        })
        .collect()
}

/// For every pixel along one axis: the two nearest cell centres and their
/// linear weights.
fn blend(pixels: u32, cells: u32) -> Vec<(u32, f32, u32, f32)> {
    (0..pixels)
        .map(|p| {
            let u = (p as f64 + 0.5) * cells as f64 / pixels as f64 - 0.5;
            if u <= 0.0 {
                return (0, 1.0, 0, 0.0);
            }
            let i0 = (u.floor() as u32).min(cells - 1);
            let i1 = (i0 + 1).min(cells - 1);
            let f = (u - u.floor()) as f32;
            (i0, 1.0 - f, i1, f)
        })
        .collect()
}

/// Per-axis cell index and bump weight for every pixel along one axis.
fn axis(pixels: u32, cells: u32) -> (Vec<u32>, Vec<f32>) {
    let mut index = Vec::with_capacity(pixels as usize);
    let mut weight = Vec::with_capacity(pixels as usize);
    for p in 0..pixels {
        let c = ((p as u64 * cells as u64) / pixels as u64) as u32;
        let start = (c as f64 * pixels as f64 / cells as f64).ceil();
        let end = ((c + 1) as f64 * pixels as f64 / cells as f64).ceil();
        let size = (end - start).max(1.0);
        let u = (p as f64 - start + 0.5) / size;
        index.push(c);
        weight.push((std::f64::consts::PI * u.clamp(0.0, 1.0)).sin() as f32);
    }
    (index, weight)
}

const GENERATORS: [u32; 2] = [0o171, 0o133];

/// Rate-½, K = 7 convolutional code over ±1 bits, with a zero tail.
fn conv_encode(bits: &[bool]) -> Vec<f32> {
    let mut state = 0u32;
    let mut out = Vec::with_capacity(2 * (bits.len() + TAIL));
    for &b in bits.iter().chain(std::iter::repeat_n(&false, TAIL)) {
        let reg = ((state << 1) | b as u32) & 0x7f;
        for g in GENERATORS {
            out.push(if (reg & g).count_ones() & 1 == 1 {
                1.0
            } else {
                -1.0
            });
        }
        state = reg & 0x3f;
    }
    out
}

/// Soft-decision Viterbi for `conv_encode`. `soft` > 0 leans towards 1.
fn viterbi(soft: &[f32]) -> Vec<bool> {
    let steps = soft.len() / 2;
    let mut metric = [f32::NEG_INFINITY; 64];
    metric[0] = 0.0;
    let mut from = vec![[0u8; 64]; steps];
    for (t, pair) in soft.as_chunks::<2>().0.iter().enumerate() {
        let mut next = [f32::NEG_INFINITY; 64];
        for (state, &m) in metric.iter().enumerate() {
            if m == f32::NEG_INFINITY {
                continue;
            }
            for b in 0..2u32 {
                let reg = ((state as u32) << 1 | b) & 0x7f;
                let mut gain = 0.0;
                for (j, g) in GENERATORS.iter().enumerate() {
                    let e = if (reg & g).count_ones() & 1 == 1 {
                        1.0
                    } else {
                        -1.0
                    };
                    gain += pair[j] * e;
                }
                let ns = (reg & 0x3f) as usize;
                if m + gain > next[ns] {
                    next[ns] = m + gain;
                    from[t][ns] = state as u8;
                }
            }
        }
        metric = next;
    }
    // The tail drives the encoder back to state 0.
    let mut state = 0usize;
    let mut bits = vec![false; steps];
    for t in (0..steps).rev() {
        bits[t] = state & 1 == 1;
        state = from[t][state] as usize;
    }
    bits.truncate(steps.saturating_sub(TAIL));
    bits
}

fn packet_bits(index: usize, count: usize, total: usize, chunk: &[u8]) -> Vec<f32> {
    let mut bytes = Vec::with_capacity(PACKET_BITS / 8);
    bytes.push(index as u8);
    bytes.push(count as u8);
    bytes.extend_from_slice(&(total as u16).to_be_bytes());
    let mut data = [0u8; DATA_BYTES];
    data[..chunk.len()].copy_from_slice(chunk);
    bytes.extend_from_slice(&data);
    let crc = crc32(&bytes);
    bytes.extend_from_slice(&crc.to_be_bytes());
    let bits: Vec<bool> = bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1 == 1))
        .collect();
    conv_encode(&bits)
}

/// Writes a payload into frames as grain.
pub struct Grain {
    packets: Vec<Vec<f32>>,
    strength: f32,
    cache: Option<GrainLayout>,
}

struct GrainLayout {
    width: u32,
    height: u32,
    gx: u32,
    xs: (Vec<u32>, Vec<f32>),
    ys: (Vec<u32>, Vec<f32>),
    bx: Vec<(u32, f32, u32, f32)>,
    by: Vec<(u32, f32, u32, f32)>,
    patterns: Vec<Vec<(u16, f32)>>,
}

impl Grain {
    /// `None` when the payload is empty or too long to carry.
    pub fn new(payload: &[u8], strength: f32) -> Option<Grain> {
        if payload.is_empty()
            || payload.len() > MAX_PACKETS * DATA_BYTES
            || payload.len() > u16::MAX as usize
        {
            return None;
        }
        let count = payload.len().div_ceil(DATA_BYTES);
        let packets = payload
            .chunks(DATA_BYTES)
            .enumerate()
            .map(|(i, chunk)| packet_bits(i, count, payload.len(), chunk))
            .collect();
        Some(Grain {
            packets,
            strength,
            cache: None,
        })
    }

    pub fn packet_count(&self) -> usize {
        self.packets.len()
    }

    fn layout(&mut self, width: u32, height: u32) -> &GrainLayout {
        let stale = self
            .cache
            .as_ref()
            .is_none_or(|l| l.width != width || l.height != height);
        if stale {
            let (gx, gy) = grid(width, height);
            let cells = (gx * gy) as usize;
            self.cache = Some(GrainLayout {
                width,
                height,
                gx,
                xs: axis(width, gx),
                ys: axis(height, gy),
                bx: blend(width, gx),
                by: blend(height, gy),
                patterns: (0..self.packets.len()).map(|i| pattern(i, cells)).collect(),
            });
        }
        self.cache.as_ref().unwrap()
    }

    /// Adds the grain for frame `frame` to an opaque pixmap.
    pub fn apply(&mut self, pixmap: &mut Pixmap, frame: u32) {
        let (width, height) = (pixmap.width(), pixmap.height());
        let index = packet_for(frame as i64, self.packets.len());
        let strength = self.strength;
        let bits = self.packets[index].clone();
        let activity = activity(pixmap, self.layout(width, height));
        let layout = self.layout(width, height);
        let amp: Vec<f32> = layout.patterns[index]
            .iter()
            .zip(&activity)
            .map(|(&(bit, sign), a)| {
                strength * (1.0 + a / 8.0).min(2.5) * sign * bits[bit as usize]
            })
            .collect();
        let data = pixmap.data_mut();
        let gx = layout.gx as usize;
        for y in 0..height as usize {
            let (y0, wy0, y1, wy1) = layout.by[y];
            let (r0, r1) = (y0 as usize * gx, y1 as usize * gx);
            for x in 0..width as usize {
                let (x0, wx0, x1, wx1) = layout.bx[x];
                let (x0, x1) = (x0 as usize, x1 as usize);
                let delta = wy0 * (wx0 * amp[r0 + x0] + wx1 * amp[r0 + x1])
                    + wy1 * (wx0 * amp[r1 + x0] + wx1 * amp[r1 + x1]);
                let px = &mut data[(y * width as usize + x) * 4..][..3];
                for ch in px {
                    *ch = (*ch as f32 + delta).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Mean absolute luma gradient per cell: how much texture can hide grain.
fn activity(pixmap: &Pixmap, layout: &GrainLayout) -> Vec<f32> {
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    let data = pixmap.data();
    let luma = |x: usize, y: usize| {
        let p = &data[(y * w + x) * 4..];
        p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722
    };
    let cells = layout.patterns.first().map_or(0, |p| p.len());
    let mut sum = vec![0f32; cells];
    let mut count = vec![0f32; cells];
    for y in (0..h.saturating_sub(1)).step_by(2) {
        let row = layout.ys.0[y] as usize * layout.gx as usize;
        for x in (0..w.saturating_sub(1)).step_by(2) {
            let here = luma(x, y);
            let c = row + layout.xs.0[x] as usize;
            sum[c] += (luma(x + 1, y) - here).abs() + (luma(x, y + 1) - here).abs();
            count[c] += 1.0;
        }
    }
    sum.iter()
        .zip(&count)
        .map(|(s, n)| s / n.max(1.0))
        .collect()
}

/// What the reader found.
#[derive(Debug, Clone)]
pub struct Reading {
    pub payload: Vec<u8>,
    pub frames: usize,
    /// Frames whose packet could be identified.
    pub matched: usize,
    pub packets: usize,
    /// Signal-to-noise of the weakest packet's coded bits (mean / spread).
    pub weakest_margin: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    NoFrames,
    NotFound {
        frames: usize,
    },
    Incomplete {
        found: usize,
        needed: usize,
        frames: usize,
    },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NoFrames => write!(f, "The video has no frames."),
            ReadError::NotFound { frames } => {
                write!(f, "No source grain found in {frames} frames. This video wasn't made by hashreel, or it was cropped, rotated or squeezed too hard.")
            }
            ReadError::Incomplete { found, needed, frames } => write!(
                f,
                "Found {found} of {needed} pieces of the source in {frames} frames. The copy is too short or too degraded to rebuild it."
            ),
        }
    }
}

/// Collects frames (as luma) and recovers the payload.
pub struct GrainReader {
    gx: u32,
    gy: u32,
    width: u32,
    height: u32,
    bx: Vec<(u32, f32, u32, f32)>,
    by: Vec<(u32, f32, u32, f32)>,
    frames: Vec<Vec<f32>>,
    times: Vec<f64>,
}

/// Frame rates a reel may have been rendered at, tried when lining up packets.
const SOURCE_RATES: [f64; 6] = [30.0, 24.0, 25.0, 60.0, 50.0, 15.0];

impl GrainReader {
    pub fn new(width: u32, height: u32) -> GrainReader {
        let (gx, gy) = grid(width, height);
        GrainReader {
            gx,
            gy,
            width,
            height,
            bx: blend(width, gx),
            by: blend(height, gy),
            frames: Vec::new(),
            times: Vec::new(),
        }
    }

    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    /// Adds one frame of 8-bit luma (row-major, `width × height`) shown at
    /// `time` seconds in the copy.
    pub fn push_luma(&mut self, luma: &[u8], time: f64) {
        self.times.push(time);
        let cells = (self.gx * self.gy) as usize;
        let mut acc = vec![0f32; cells];
        let mut norm = vec![0f32; cells];
        let w = self.width as usize;
        let gx = self.gx as usize;
        for y in 0..self.height as usize {
            let (y0, wy0, y1, wy1) = self.by[y];
            for x in 0..w {
                let (x0, wx0, x1, wx1) = self.bx[x];
                let v = luma[y * w + x] as f32;
                for (c, k) in [
                    (y0 as usize * gx + x0 as usize, wy0 * wx0),
                    (y0 as usize * gx + x1 as usize, wy0 * wx1),
                    (y1 as usize * gx + x0 as usize, wy1 * wx0),
                    (y1 as usize * gx + x1 as usize, wy1 * wx1),
                ] {
                    acc[c] += k * v;
                    norm[c] += k;
                }
            }
        }
        // Matched filter: field-weighted mean. The flat level of each cell
        // (the picture itself) is removed later by the temporal mean and the
        // spatial high-pass.
        let response = acc
            .iter()
            .zip(&norm)
            .map(|(a, n)| if *n > 0.0 { a / n } else { 0.0 })
            .collect();
        self.frames.push(response);
    }

    fn clean(&self) -> Vec<Vec<f32>> {
        let cells = (self.gx * self.gy) as usize;
        let n = self.frames.len() as f32;
        let mut mean = vec![0f32; cells];
        for f in &self.frames {
            for (m, v) in mean.iter_mut().zip(f) {
                *m += v / n;
            }
        }
        let (gx, gy) = (self.gx as i64, self.gy as i64);
        let high: Vec<Vec<f32>> = self
            .frames
            .iter()
            .map(|f| {
                let t: Vec<f32> = f.iter().zip(&mean).map(|(v, m)| v - m).collect();
                // Spatial high-pass: subtract the mean of the 8 neighbours.
                let mut out = vec![0f32; cells];
                for cy in 0..gy {
                    for cx in 0..gx {
                        let mut sum = 0.0;
                        let mut k = 0.0;
                        for dy in -1..=1i64 {
                            for dx in -1..=1i64 {
                                if dx == 0 && dy == 0 {
                                    continue;
                                }
                                let (nx, ny) = (cx + dx, cy + dy);
                                if nx >= 0 && ny >= 0 && nx < gx && ny < gy {
                                    sum += t[(ny * gx + nx) as usize];
                                    k += 1.0;
                                }
                            }
                        }
                        let c = (cy * gx + cx) as usize;
                        out[c] = t[c] - if k > 0.0 { sum / k } else { 0.0 };
                    }
                }
                out
            })
            .collect();
        // Weight each cell by how quiet it is over time: grain alone wobbles
        // a cell by a few levels, moving content by far more. Dividing by
        // each cell's own spread is the matched filter for unequal noise;
        // the floor stops crushed, near-silent cells from being amplified.
        let mut spread = vec![0f32; cells];
        for f in &high {
            for (s, v) in spread.iter_mut().zip(f) {
                *s += v * v / n;
            }
        }
        spread.iter_mut().for_each(|s| *s = s.sqrt());
        let mut sorted = spread.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let floor = sorted[cells / 2].max(1e-3);
        let weight: Vec<f32> = spread.iter().map(|s| 1.0 / s.max(floor)).collect();
        high.into_iter()
            .map(|out| {
                let out: Vec<f32> = out.iter().zip(&weight).map(|(v, w)| v * w).collect();
                // Normalise by a robust spread and clip outliers (edges of
                // moving shapes), so no single cell dominates.
                let mut abs: Vec<f32> = out.iter().map(|v| v.abs()).collect();
                let mid = abs.len() / 2;
                abs.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
                let scale = (abs[mid] * 1.4826).max(1e-3);
                out.iter().map(|v| (v / scale).clamp(-3.0, 3.0)).collect()
            })
            .collect()
    }

    pub fn read(&self) -> Result<Reading, ReadError> {
        if self.frames.is_empty() {
            return Err(ReadError::NoFrames);
        }
        let frames = self.clean();
        let cells = (self.gx * self.gy) as usize;
        let patterns: Vec<Vec<(u16, f32)>> = (0..MAX_PACKETS).map(|i| pattern(i, cells)).collect();
        let correlate = |frame: &[f32], i: usize, out: &mut [f32]| {
            out.iter_mut().for_each(|v| *v = 0.0);
            for (v, &(bit, sign)) in frame.iter().zip(&patterns[i]) {
                out[bit as usize] += v * sign;
            }
        };

        // Pass 1: how well every frame matches every packet pattern, as a
        // z-score against that frame's own spread of scores.
        let mut corr = vec![0f32; PACKET_BITS];
        let z: Vec<Vec<f32>> = frames
            .iter()
            .map(|frame| {
                let scores: Vec<f32> = (0..MAX_PACKETS)
                    .map(|i| {
                        correlate(frame, i, &mut corr);
                        corr.iter().map(|v| v * v).sum()
                    })
                    .collect();
                let mut sorted = scores.clone();
                sorted.sort_by(|a, b| a.total_cmp(b));
                let median = sorted[MAX_PACKETS / 2];
                let mad = (sorted.iter().map(|v| (v - median).abs()).sum::<f32>()
                    / MAX_PACKETS as f32)
                    .max(1e-6);
                scores.iter().map(|v| (v - median) / mad).collect()
            })
            .collect();

        // Pass 2: frames play in order, so frame f carries packet
        // ((round(t·rate) + phase) mod period) mod count. Find the rate, count and phase
        // that all frames agree on best; no single frame has to be readable.
        let t0 = self.times.first().copied().unwrap_or(0.0);
        let mut best: Option<(f32, f64, usize, usize)> = None;
        for &rate in &SOURCE_RATES {
            let slots: Vec<i64> = self
                .times
                .iter()
                .map(|t| ((t - t0) * rate).round() as i64)
                .collect();
            for count in 1..=MAX_PACKETS {
                let period = cycle(count) as i64;
                for phase in 0..period as usize {
                    let score: f32 = slots
                        .iter()
                        .zip(&z)
                        .map(|(s, zf)| zf[((s + phase as i64).rem_euclid(period) as usize) % count])
                        .sum::<f32>();
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, rate, count, phase));
                    }
                }
            }
        }
        let mut acc = vec![vec![0f32; PACKET_BITS]; MAX_PACKETS];
        let mut hits = vec![0usize; MAX_PACKETS];
        let mut matched = 0;
        if let Some((score, rate, count, phase)) = best {
            // Accept the alignment only if it clearly beats chance.
            if score / (frames.len() as f32).sqrt() > 4.0 {
                for ((frame, t), zf) in frames.iter().zip(&self.times).zip(&z) {
                    let i = packet_for(((t - t0) * rate).round() as i64 + phase as i64, count);
                    correlate(frame, i, &mut corr);
                    for (a, c) in acc[i].iter_mut().zip(&corr) {
                        *a += c;
                    }
                    hits[i] += 1;
                    matched += (zf[i] > 2.0) as usize;
                }
            }
        }
        if let Ok(reading) = self.decode(&acc, &hits, frames.len(), matched) {
            return Ok(reading);
        }

        // Fallback for shuffled or heavily re-timed copies: give each frame
        // to the packet it matches best, when it matches clearly.
        let mut acc = vec![vec![0f32; PACKET_BITS]; MAX_PACKETS];
        let mut hits = vec![0usize; MAX_PACKETS];
        let mut matched = 0;
        for (frame, zf) in frames.iter().zip(&z) {
            let (i, &score) = zf
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            if score > 6.0 {
                correlate(frame, i, &mut corr);
                for (a, c) in acc[i].iter_mut().zip(&corr) {
                    *a += c;
                }
                hits[i] += 1;
                matched += 1;
            }
        }
        if matched == 0 {
            return Err(ReadError::NotFound {
                frames: frames.len(),
            });
        }
        self.decode(&acc, &hits, frames.len(), matched)
    }

    fn decode(
        &self,
        acc: &[Vec<f32>],
        hits: &[usize],
        frames: usize,
        matched: usize,
    ) -> Result<Reading, ReadError> {
        let mut found: Vec<Option<(usize, usize, Vec<u8>)>> = vec![None; MAX_PACKETS];
        let mut weakest = f32::INFINITY;
        let mut expected: Option<(usize, usize)> = None;
        for (i, soft) in acc.iter().enumerate() {
            if hits[i] == 0 {
                continue;
            }
            let bits = viterbi(soft);
            let bytes: Vec<u8> = bits
                .chunks(8)
                .map(|c| c.iter().fold(0u8, |b, v| (b << 1) | *v as u8))
                .collect();
            let (body, crc) = bytes.split_at(bytes.len() - 4);
            if crc32(body).to_be_bytes() != crc || body[0] as usize != i {
                continue;
            }
            let count = body[1] as usize;
            let total = u16::from_be_bytes([body[2], body[3]]) as usize;
            if count == 0
                || count > MAX_PACKETS
                || total == 0
                || total.div_ceil(DATA_BYTES) != count
            {
                continue;
            }
            // Signal-to-noise of the coded bits, judged against what they
            // should have been now that the packet is known.
            let agree: Vec<f32> = conv_encode(&bits)
                .iter()
                .zip(soft)
                .map(|(e, v)| e * v)
                .collect();
            let mean = agree.iter().sum::<f32>() / agree.len() as f32;
            let sd = (agree.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / agree.len() as f32)
                .sqrt()
                .max(1e-6);
            let margin = mean / sd;
            weakest = weakest.min(margin);
            expected = expected.or(Some((count, total)));
            found[i] = Some((count, total, body[4..].to_vec()));
        }
        let Some((count, total)) = expected else {
            return Err(if matched == 0 {
                ReadError::NotFound { frames }
            } else {
                ReadError::Incomplete {
                    found: 0,
                    needed: 0,
                    frames,
                }
            });
        };
        let have = (0..count)
            .filter(|i| matches!(&found[*i], Some((c, t, _)) if *c == count && *t == total))
            .count();
        if have < count {
            return Err(ReadError::Incomplete {
                found: have,
                needed: count,
                frames,
            });
        }
        let mut payload = Vec::with_capacity(total);
        for slot in found.iter().take(count) {
            payload.extend_from_slice(&slot.as_ref().unwrap().2);
        }
        payload.truncate(total);
        Ok(Reading {
            payload,
            frames,
            matched,
            packets: count,
            weakest_margin: weakest,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(p: &Pixmap) -> Vec<u8> {
        p.data()
            .chunks(4)
            .map(|c| ((c[0] as u32 * 54 + c[1] as u32 * 183 + c[2] as u32 * 19) >> 8) as u8)
            .collect()
    }

    #[test]
    fn viterbi_corrects_errors() {
        let bits: Vec<bool> = (0..INFO_BITS).map(|i| (i * 37 + 11) % 5 < 2).collect();
        let mut coded = conv_encode(&bits);
        assert_eq!(coded.len(), PACKET_BITS);
        for i in (0..coded.len()).step_by(9) {
            coded[i] = -coded[i] * 0.5; // flip about 11% of the coded bits
        }
        assert_eq!(viterbi(&coded), bits);
    }

    #[test]
    fn crc_matches_reference() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn round_trips_on_clean_frames() {
        let payload: Vec<u8> = (0..300u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut grain = Grain::new(&payload, DEFAULT_STRENGTH).unwrap();
        let mut reader = GrainReader::new(320, 180);
        for f in 0..grain.packet_count() as u32 * 2 {
            let mut p = Pixmap::new(320, 180).unwrap();
            p.fill(tiny_skia::Color::from_rgba8(40, 40 + f as u8, 60, 255));
            grain.apply(&mut p, f);
            reader.push_luma(&luma(&p), f as f64 / 30.0);
        }
        let reading = reader.read().unwrap();
        assert_eq!(reading.payload, payload);
    }

    #[test]
    fn finds_nothing_in_plain_frames() {
        let mut reader = GrainReader::new(320, 180);
        for f in 0..40u8 {
            let mut p = Pixmap::new(320, 180).unwrap();
            p.fill(tiny_skia::Color::from_rgba8(f, 2 * f, 30, 255));
            reader.push_luma(&luma(&p), f as f64 / 30.0);
        }
        assert!(reader.read().is_err());
    }
}
