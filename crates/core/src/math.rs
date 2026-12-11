//! Pure helpers for timing and generative work. Every one is a function of
//! its arguments only, so any frame can be rendered in any order.

use std::f64::consts::{PI, TAU};

pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    if v.is_nan() {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

pub fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

pub fn map(v: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return c;
    }
    lerp(c, d, clamp((v - a) / (b - a), 0.0, 1.0))
}

pub fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let k = if a == b {
        if v < a {
            0.0
        } else {
            1.0
        }
    } else {
        clamp((v - a) / (b - a), 0.0, 1.0)
    };
    k * k * (3.0 - 2.0 * k)
}

pub fn ease(name: &str, k: f64) -> Result<f64, String> {
    let k = clamp(k, 0.0, 1.0);
    Ok(match name {
        "linear" => k,
        "in" => k * k * k,
        "out" => 1.0 - (1.0 - k).powi(3),
        "inOut" | "in_out" | "inout" => {
            if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) / 2.0 }
        }
        "sine" => -((PI * k).cos() - 1.0) / 2.0,
        "expo" => if k >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * k) },
        "back" => 1.0 + 2.70158 * (k - 1.0).powi(3) + 1.70158 * (k - 1.0).powi(2),
        "elastic" => {
            if k <= 0.0 || k >= 1.0 { k } else { 2f64.powf(-10.0 * k) * ((k * 10.0 - 0.75) * (TAU / 3.0)).sin() + 1.0 }
        }
        "bounce" => {
            let (n, d) = (7.5625, 2.75);
            if k < 1.0 / d {
                n * k * k
            } else if k < 2.0 / d {
                let k = k - 1.5 / d;
                n * k * k + 0.75
            } else if k < 2.5 / d {
                let k = k - 2.25 / d;
                n * k * k + 0.9375
            } else {
                let k = k - 2.625 / d;
                n * k * k + 0.984375
            }
        }
        other => {
            return Err(format!(
                "Unknown easing '{other}'. Use linear, in, out, inOut, sine, expo, back, elastic or bounce."
            ))
        }
    })
}

/// Eased progress (0..1) of a segment starting at `start` and lasting `dur` seconds.
pub fn seg(t: f64, start: f64, dur: f64, easing: &str) -> Result<f64, String> {
    let k = if dur <= 0.0 {
        if t >= start {
            1.0
        } else {
            0.0
        }
    } else {
        (t - start) / dur
    };
    ease(easing, k)
}

/// Interpolates through `(time, value)` pairs sorted by time.
pub fn keys(t: f64, frames: &[(f64, f64)], easing: &str) -> Result<f64, String> {
    let Some(first) = frames.first() else {
        return Err("keys(): give at least one [time, value] pair.".into());
    };
    if t <= first.0 {
        return Ok(first.1);
    }
    for pair in frames.windows(2) {
        let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
        if t <= t1 {
            let k = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            return Ok(lerp(v0, v1, ease(easing, k)?));
        }
    }
    Ok(frames[frames.len() - 1].1)
}

fn mix64(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// Deterministic random number in 0..1 for an index (and optional salt).
pub fn rnd(i: f64, j: f64) -> f64 {
    let a = mix64(i.to_bits() ^ mix64(j.to_bits().wrapping_add(0x9e37_79b9_7f4a_7c15)));
    (a >> 11) as f64 / (1u64 << 53) as f64
}

fn lattice(x: i64, y: i64) -> f64 {
    let h = mix64(
        (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f),
    );
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in 0..1.
pub fn noise(x: f64, y: f64) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let (u, v) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let (xi, yi) = (xi as i64, yi as i64);
    lerp(
        lerp(lattice(xi, yi), lattice(xi + 1, yi), u),
        lerp(lattice(xi, yi + 1), lattice(xi + 1, yi + 1), u),
        v,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_hit_their_ends() {
        for name in [
            "linear", "in", "out", "inOut", "sine", "expo", "back", "elastic", "bounce",
        ] {
            assert!((ease(name, 0.0).unwrap()).abs() < 1e-9, "{name} at 0");
            assert!((ease(name, 1.0).unwrap() - 1.0).abs() < 1e-9, "{name} at 1");
        }
        assert!(ease("wobble", 0.5).is_err());
    }

    #[test]
    fn keys_interpolate() {
        let f = [(0.0, 0.0), (1.0, 10.0), (2.0, 0.0)];
        assert_eq!(keys(-1.0, &f, "linear").unwrap(), 0.0);
        assert_eq!(keys(0.5, &f, "linear").unwrap(), 5.0);
        assert_eq!(keys(1.5, &f, "linear").unwrap(), 5.0);
        assert_eq!(keys(9.0, &f, "linear").unwrap(), 0.0);
    }

    #[test]
    fn randomness_is_stable_and_bounded() {
        assert_eq!(rnd(3.0, 0.0), rnd(3.0, 0.0));
        assert_ne!(rnd(3.0, 0.0), rnd(4.0, 0.0));
        for i in 0..1000 {
            let v = rnd(i as f64, 7.0);
            assert!((0.0..1.0).contains(&v));
            let n = noise(i as f64 * 0.37, 1.3);
            assert!((0.0..=1.0).contains(&n));
        }
    }
}
