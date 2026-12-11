//! Proof: once the source is recovered, re-render every frame and compare it
//! with the copy. Compression leaves small differences everywhere, larger on
//! busy detail (ringing around edges and text); an edit leaves differences
//! that are large for the detail they sit on. Each block is judged against
//! honest blocks of similar texture, so the blocks that stand out are the
//! parts of the video that are not what the code draws.

/// Blocks along the short side of the frame.
pub const BLOCKS_SHORT: u32 = 36;

use crate::{grain, Reel, ReelError};

/// Luma of RGBA, BT.601 weights (what most decoders' RGB came from).
pub fn luma_of_rgba(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|c| ((c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29 + 128) >> 8) as u8)
        .collect()
}

/// Re-renders a recovered reel frame by frame alongside a copy of it.
pub struct Verifier {
    reel: Reel,
    proof: Proof,
    width: u32,
    height: u32,
}

impl Verifier {
    /// `width × height` is the copy's size; `bytes` the link's length.
    pub fn new(source: &str, bytes: usize, width: u32, height: u32) -> Result<Verifier, ReelError> {
        let mut reel = Reel::new(source, bytes)?;
        reel.embed_source(source, grain::DEFAULT_STRENGTH);
        Ok(Verifier {
            reel,
            proof: Proof::new(width, height),
            width,
            height,
        })
    }

    fn render(&mut self, index: u32) -> Result<Vec<u8>, ReelError> {
        self.reel.render_frame(index)?;
        let c = self.reel.config();
        Ok(resample_rgba(
            &self.reel.pixels(),
            c.width,
            c.height,
            self.width,
            self.height,
        ))
    }

    /// Compares the copy's frame shown at `time` seconds. A copy at another
    /// frame rate shows the source frame on one side or the other of its
    /// timestamp, so both are tried and the closer one is used.
    pub fn push(&mut self, copy_luma: &[u8], time: f64) -> Result<(), ReelError> {
        let c = self.reel.config();
        let last = c.frames() - 1;
        let at = time * c.fps as f64;
        let rendered = if (at - at.round()).abs() < 0.02 {
            self.render((at.round().max(0.0) as u32).min(last))?
        } else {
            let (a, b) = (
                (at.floor().max(0.0) as u32).min(last),
                (at.ceil().max(0.0) as u32).min(last),
            );
            let first = self.render(a)?;
            if a == b {
                first
            } else {
                let second = self.render(b)?;
                if Proof::distance(&second, copy_luma) < Proof::distance(&first, copy_luma) {
                    second
                } else {
                    first
                }
            }
        };
        self.proof.push(&rendered, copy_luma);
        Ok(())
    }

    pub fn verdict(&self) -> Verdict {
        self.proof.verdict()
    }
}

/// Area-averaging resize of RGBA.
pub fn resample_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let planes: Vec<Vec<u8>> = (0..4)
        .map(|c| {
            resample(
                &src.iter().skip(c).step_by(4).copied().collect::<Vec<_>>(),
                sw,
                sh,
                dw,
                dh,
            )
        })
        .collect();
    (0..(dw * dh) as usize)
        .flat_map(|i| [planes[0][i], planes[1][i], planes[2][i], planes[3][i]])
        .collect()
}

/// Area-averaging resize of one 8-bit channel.
pub fn resample(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let (fx, fy) = (sw as f64 / dw as f64, sh as f64 / dh as f64);
    let mut out = Vec::with_capacity((dw * dh) as usize);
    for y in 0..dh {
        let (y0, y1) = (y as f64 * fy, (y + 1) as f64 * fy);
        for x in 0..dw {
            let (x0, x1) = (x as f64 * fx, (x + 1) as f64 * fx);
            let mut sum = 0.0;
            let mut area = 0.0;
            let mut sy = y0.floor();
            while sy < y1 {
                let hy = (y1.min(sy + 1.0) - y0.max(sy)).max(0.0);
                let mut sx = x0.floor();
                while sx < x1 {
                    let wx = (x1.min(sx + 1.0) - x0.max(sx)).max(0.0);
                    let (px, py) = ((sx as u32).min(sw - 1), (sy as u32).min(sh - 1));
                    sum += src[(py * sw + px) as usize] as f64 * wx * hy;
                    area += wx * hy;
                    sx += 1.0;
                }
                sy += 1.0;
            }
            out.push((sum / area.max(1e-9)).round() as u8);
        }
    }
    out
}

/// A run of frames where the same region differs from the source.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub first_frame: usize,
    pub last_frame: usize,
    /// Bounding box in 0..1 frame coordinates: x0, y0, x1, y1.
    pub region: [f32; 4],
    /// Largest block difference seen, in 8-bit levels.
    pub peak: f32,
    /// Largest difference relative to its block's threshold.
    pub peak_excess: f32,
    /// Strong or lasting enough to be an edit rather than compression.
    pub edited: bool,
}

/// A span is an edit if it is far over threshold, or clearly over it for a
/// few frames. Weaker spans are what heavy compression does to fine detail.
const STRONG_EXCESS: f32 = 6.0;
const LASTING_EXCESS: f32 = 2.5;
const LASTING_FRAMES: usize = 3;

#[derive(Debug, Clone)]
pub struct Verdict {
    pub frames: usize,
    pub cols: u32,
    pub rows: u32,
    /// Typical block difference (compression noise), in levels.
    pub noise: f32,
    /// Threshold on flat areas, in levels; busier blocks get higher ones.
    pub threshold: f32,
    /// Per frame, per block: how far over its threshold the block is
    /// (difference ÷ threshold, so > 1 means edited). For heatmaps.
    pub excess: Vec<Vec<f32>>,
    /// Frames with no block above the threshold.
    pub clean_frames: usize,
    pub spans: Vec<Span>,
}

impl Verdict {
    /// No span is an edit (faint compression differences are allowed).
    pub fn authentic(&self) -> bool {
        !self.spans.iter().any(|s| s.edited)
    }

    pub fn edits(&self) -> impl Iterator<Item = &Span> {
        self.spans.iter().filter(|s| s.edited)
    }
}

pub struct Proof {
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
    frames: Vec<Vec<f32>>,
    activity: Vec<Vec<f32>>,
    previous: Option<Vec<f32>>,
}

/// Texture bins that thresholds are learned in.
const BINS: usize = 8;
/// Box radius of the low-pass applied to the difference image.
const SMOOTH: usize = 2;

/// Separable box blur of radius `r`.
fn box_blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0f32; v.len()];
    for y in 0..h {
        let row = &v[y * w..(y + 1) * w];
        let mut acc: f32 = row[..r.min(w)].iter().sum();
        for x in 0..w {
            if x + r < w {
                acc += row[x + r];
            }
            if x > r {
                acc -= row[x - r - 1];
            }
            let n = (x + r).min(w - 1) + 1 - x.saturating_sub(r);
            tmp[y * w + x] = acc / n as f32;
        }
    }
    let mut out = vec![0f32; v.len()];
    for x in 0..w {
        let mut acc: f32 = (0..r.min(h)).map(|y| tmp[y * w + x]).sum();
        for y in 0..h {
            if y + r < h {
                acc += tmp[(y + r) * w + x];
            }
            if y > r {
                acc -= tmp[(y - r - 1) * w + x];
            }
            let n = (y + r).min(h - 1) + 1 - y.saturating_sub(r);
            out[y * w + x] = acc / n as f32;
        }
    }
    out
}

/// Least-squares fit of `copy ≈ a·R + b·G + c·B + d`, refitted twice
/// without the pixels the previous fit explains worst (edits, mostly).
/// Falls back to standard luma weights when the frame has too little colour
/// variety to pin down all four coefficients.
fn fit_luma(rgba: &[u8], copy: &[u8]) -> [f64; 4] {
    const STEP: usize = 3;
    let mut coef = [0.299, 0.587, 0.114, 0.0];
    let mut cutoff = f64::INFINITY;
    for _ in 0..3 {
        let mut ata = [[0f64; 4]; 4];
        let mut atb = [0f64; 4];
        let mut residuals = Vec::new();
        for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate().step_by(STEP) {
            let x = [p[0] as f64, p[1] as f64, p[2] as f64, 1.0];
            let y = copy[i] as f64;
            let res = (x[0] * coef[0] + x[1] * coef[1] + x[2] * coef[2] + coef[3] - y).abs();
            residuals.push(res as f32);
            if res > cutoff {
                continue;
            }
            for r in 0..4 {
                atb[r] += x[r] * y;
                for c in 0..4 {
                    ata[r][c] += x[r] * x[c];
                }
            }
        }
        // A little ridge towards the current guess keeps flat or one-colour
        // frames well-posed.
        let n = ata[3][3].max(1.0);
        for k in 0..3 {
            ata[k][k] += n * 4.0;
            atb[k] += n * 4.0 * coef[k];
        }
        if let Some(next) = solve4(ata, atb) {
            coef = next;
        }
        let m = median(&mut residuals) as f64;
        cutoff = 3.0 * m + 4.0;
    }
    coef
}

/// Gaussian elimination with partial pivoting.
fn solve4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
    for col in 0..4 {
        let pivot = (col..4).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-9 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..4 {
            let f = a[row][col] / a[col][col];
            for k in col..4 {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0f64; 4];
    for row in (0..4).rev() {
        let s: f64 = (row + 1..4).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - s) / a[row][row];
    }
    Some(x)
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    v.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
    v[mid]
}

impl Proof {
    /// `width × height` is the size of the copy being checked.
    pub fn new(width: u32, height: u32) -> Proof {
        let (cols, rows) = if width >= height {
            (
                (BLOCKS_SHORT as f64 * width as f64 / height as f64).round() as u32,
                BLOCKS_SHORT,
            )
        } else {
            (
                BLOCKS_SHORT,
                (BLOCKS_SHORT as f64 * height as f64 / width as f64).round() as u32,
            )
        };
        Proof {
            width,
            height,
            cols,
            rows,
            frames: Vec::new(),
            activity: Vec::new(),
            previous: None,
        }
    }

    pub fn grid(&self) -> (u32, u32) {
        (self.cols, self.rows)
    }

    /// Compares one frame. `rendered` is the re-rendered frame as RGBA,
    /// already resized to the copy's size; `copy` is the copy's 8-bit luma.
    /// Returns each block's difference in levels.
    ///
    /// Encoders turn RGB into luma with different matrices (BT.601 in
    /// ffmpeg, often BT.709 in browsers) and ranges (16–235 or 0–255), which
    /// on saturated colours differ by more than compression does. So the
    /// copy's luma is fitted from the rendered R, G and B each frame
    /// (copy ≈ a·R + b·G + c·B + d), robustly, so an edit can't skew it.
    /// Mean absolute luma difference after the fit, without recording the
    /// frame: for picking which source frame a re-timed copy shows.
    pub fn distance(rendered: &[u8], copy: &[u8]) -> f32 {
        let c = fit_luma(rendered, copy);
        let total: f64 = rendered
            .as_chunks::<4>()
            .0
            .iter()
            .zip(copy)
            .step_by(3)
            .map(|(p, y)| {
                (c[0] * p[0] as f64 + c[1] * p[1] as f64 + c[2] * p[2] as f64 + c[3] - *y as f64)
                    .abs()
            })
            .sum();
        (total / (copy.len() / 3).max(1) as f64) as f32
    }

    pub fn push(&mut self, rendered: &[u8], copy: &[u8]) -> &[f32] {
        let (w, h) = (self.width as usize, self.height as usize);
        let coef = fit_luma(rendered, copy);
        let fitted: Vec<f32> = rendered
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                (coef[0] * p[0] as f64 + coef[1] * p[1] as f64 + coef[2] * p[2] as f64 + coef[3])
                    as f32
            })
            .collect();
        // Signed difference, low-passed so zero-mean ringing cancels out.
        let diff: Vec<f32> = fitted
            .iter()
            .zip(copy)
            .map(|(r, c)| r - *c as f32)
            .collect();
        let diff = box_blur(&diff, w, h, SMOOTH);
        let blocks = (self.cols * self.rows) as usize;
        let mut sum = vec![0f32; blocks];
        let mut grad = vec![0f32; blocks];
        let mut count = vec![0f32; blocks];
        for y in 0..h {
            let by = (y * self.rows as usize / h) * self.cols as usize;
            for x in 0..w {
                let block = by + x * self.cols as usize / w;
                let i = y * w + x;
                sum[block] += diff[i].abs();
                let r = fitted[i];
                let gx = if x + 1 < w {
                    (fitted[i + 1] - r).abs()
                } else {
                    0.0
                };
                let gy = if y + 1 < h {
                    (fitted[i + w] - r).abs()
                } else {
                    0.0
                };
                // Fresh or moving detail is where encoders lag behind.
                let gt = self.previous.as_ref().map_or(0.0, |p| (p[i] - r).abs());
                grad[block] += gx + gy + 2.0 * gt;
                count[block] += 1.0;
            }
        }
        self.activity.push(
            grad.iter()
                .zip(&count)
                .map(|(s, c)| s / c.max(1.0))
                .collect(),
        );
        self.previous = Some(fitted);
        let row: Vec<f32> = sum
            .iter()
            .zip(&count)
            .map(|(s, c)| s / c.max(1.0))
            .collect();
        self.frames.push(row);
        self.frames.last().unwrap()
    }

    /// Threshold for every block: learned per texture bin as median + 10·MAD
    /// of all blocks in that bin. Edits are rare and local, so they barely
    /// move a median; compression error grows with texture, which the bins
    /// follow. Never below 8 levels.
    fn thresholds(&self) -> (Vec<Vec<f32>>, f32, f32) {
        let mut acts: Vec<f32> = self.activity.iter().flatten().copied().collect();
        if acts.is_empty() {
            return (Vec::new(), 0.0, 8.0);
        }
        acts.sort_by(|a, b| a.total_cmp(b));
        let edges: Vec<f32> = (1..BINS).map(|k| acts[k * acts.len() / BINS]).collect();
        let bin = |a: f32| edges.iter().take_while(|e| a > **e).count();
        let mut per_bin: Vec<Vec<f32>> = vec![Vec::new(); BINS];
        for (row, act) in self.frames.iter().zip(&self.activity) {
            for (d, a) in row.iter().zip(act) {
                per_bin[bin(*a)].push(*d);
            }
        }
        let limit: Vec<f32> = per_bin
            .iter_mut()
            .map(|v| {
                let m = median(v);
                let mut dev: Vec<f32> = v.iter().map(|d| (d - m).abs()).collect();
                (m + 10.0 * median(&mut dev).max(0.3)).max(8.0)
            })
            .collect();
        // Busier never gets stricter than calmer.
        let mut limit = limit;
        for k in 1..BINS {
            limit[k] = limit[k].max(limit[k - 1]);
        }
        let mut all: Vec<f32> = self.frames.iter().flatten().copied().collect();
        let noise = median(&mut all);
        let per_block = self
            .activity
            .iter()
            .map(|act| act.iter().map(|a| limit[bin(*a)]).collect())
            .collect();
        (per_block, noise, limit[0])
    }

    pub fn verdict(&self) -> Verdict {
        let (limits, noise, threshold) = self.thresholds();
        let excess: Vec<Vec<f32>> = self
            .frames
            .iter()
            .zip(&limits)
            .map(|(row, lim)| row.iter().zip(lim).map(|(d, l)| d / l).collect())
            .collect();
        let cols = self.cols as usize;
        let mut spans: Vec<Span> = Vec::new();
        let mut clean_frames = 0;
        let mut open: Option<Span> = None;
        for (f, (row, ex)) in self.frames.iter().zip(&excess).enumerate() {
            let hot: Vec<usize> = ex
                .iter()
                .enumerate()
                .filter(|(_, v)| **v > 1.0)
                .map(|(i, _)| i)
                .collect();
            if hot.is_empty() {
                clean_frames += 1;
                if let Some(span) = open.take() {
                    spans.push(span);
                }
                continue;
            }
            let peak = hot.iter().map(|&i| row[i]).fold(0.0, f32::max);
            let peak_excess = hot.iter().map(|&i| ex[i]).fold(0.0, f32::max);
            let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
            for &i in &hot {
                let (bx, by) = (i % cols, i / cols);
                x0 = x0.min(bx);
                y0 = y0.min(by);
                x1 = x1.max(bx + 1);
                y1 = y1.max(by + 1);
            }
            let region = [
                x0 as f32 / self.cols as f32,
                y0 as f32 / self.rows as f32,
                x1 as f32 / self.cols as f32,
                y1 as f32 / self.rows as f32,
            ];
            match open.as_mut() {
                Some(span) if span.last_frame + 1 == f => {
                    span.last_frame = f;
                    span.peak = span.peak.max(peak);
                    span.peak_excess = span.peak_excess.max(peak_excess);
                    span.region = [
                        span.region[0].min(region[0]),
                        span.region[1].min(region[1]),
                        span.region[2].max(region[2]),
                        span.region[3].max(region[3]),
                    ];
                }
                _ => {
                    if let Some(span) = open.take() {
                        spans.push(span);
                    }
                    open = Some(Span {
                        first_frame: f,
                        last_frame: f,
                        region,
                        peak,
                        peak_excess,
                        edited: false,
                    });
                }
            }
        }
        if let Some(span) = open {
            spans.push(span);
        }
        for s in &mut spans {
            let lasting = s.last_frame + 1 - s.first_frame >= LASTING_FRAMES;
            s.edited =
                s.peak_excess >= STRONG_EXCESS || (lasting && s.peak_excess >= LASTING_EXCESS);
        }
        Verdict {
            frames: self.frames.len(),
            cols: self.cols,
            rows: self.rows,
            noise,
            threshold,
            excess,
            clean_frames,
            spans,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_keeps_flat_levels() {
        let src = vec![100u8; 64 * 36];
        assert!(resample(&src, 64, 36, 30, 17).iter().all(|v| *v == 100));
    }

    #[test]
    fn learns_the_luma_matrix() {
        let rgba: Vec<u8> = (0..5000u32)
            .flat_map(|i| {
                [
                    (i * 7 % 256) as u8,
                    (i * 13 % 256) as u8,
                    (i * 29 % 256) as u8,
                    255,
                ]
            })
            .collect();
        let copy: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                (16.0 + 0.859 * (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64))
                    .round() as u8
            })
            .collect();
        let c = fit_luma(&rgba, &copy);
        assert!(
            (c[0] - 0.257).abs() < 0.01 && (c[1] - 0.504).abs() < 0.01 && (c[3] - 16.0).abs() < 1.0,
            "{c:?}"
        );
    }

    #[test]
    fn flags_a_local_edit() {
        let (w, h) = (360, 200);
        let mut proof = Proof::new(w, h);
        for f in 0..30 {
            let rendered: Vec<u8> = (0..w * h)
                .flat_map(|i| [((i % w) / 3) as u8, 40, ((i / w) / 2) as u8, 255])
                .collect();
            // A different luma matrix and range than any fixed one, plus noise.
            let mut copy: Vec<u8> = rendered
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    (16.0
                        + 0.8
                            * (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32))
                        as u8
                        + (i % 3) as u8
                })
                .collect();
            if (10..20).contains(&f) {
                for y in 20..60 {
                    for x in 200..300 {
                        copy[(y * w + x) as usize] = 255;
                    }
                }
            }
            proof.push(&rendered, &copy);
        }
        let v = proof.verdict();
        assert_eq!(v.spans.len(), 1, "{v:?}");
        assert!(!v.authentic() && v.spans[0].edited);
        let s = &v.spans[0];
        assert_eq!((s.first_frame, s.last_frame), (10, 19));
        assert!(
            s.region[0] > 0.5 && s.region[2] < 0.9 && s.region[3] < 0.35,
            "{s:?}"
        );
        assert_eq!(v.clean_frames, 20);
    }
}
