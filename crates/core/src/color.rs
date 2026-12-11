/// A straight-alpha colour with channels in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const BLACK: Rgba = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const WHITE: Rgba = Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        let c = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Rgba {
            r: c(r),
            g: c(g),
            b: c(b),
            a: c(a),
        }
    }

    pub fn parse(text: &str) -> Option<Rgba> {
        let text = text.trim();
        match text.to_ascii_lowercase().as_str() {
            "black" => return Some(Self::BLACK),
            "white" => return Some(Self::WHITE),
            "transparent" | "none" => {
                return Some(Rgba {
                    a: 0.0,
                    ..Self::BLACK
                })
            }
            _ => {}
        }
        let hex = text.strip_prefix('#')?;
        let nib = |i: usize| {
            u8::from_str_radix(&hex[i..i + 1], 16)
                .ok()
                .map(|v| (v * 17) as f32 / 255.0)
        };
        let byte = |i: usize| {
            u8::from_str_radix(&hex[i..i + 2], 16)
                .ok()
                .map(|v| v as f32 / 255.0)
        };
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            3 => Some(Rgba::new(nib(0)?, nib(1)?, nib(2)?, 1.0)),
            4 => Some(Rgba::new(nib(0)?, nib(1)?, nib(2)?, nib(3)?)),
            6 => Some(Rgba::new(byte(0)?, byte(2)?, byte(4)?, 1.0)),
            8 => Some(Rgba::new(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }

    /// Hue in degrees, saturation and lightness in 0..100, alpha in 0..1.
    pub fn hsl(h: f64, s: f64, l: f64, a: f64) -> Rgba {
        let h = h.rem_euclid(360.0) / 360.0;
        let s = (s / 100.0).clamp(0.0, 1.0);
        let l = (l / 100.0).clamp(0.0, 1.0);
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        let channel = |mut t: f64| {
            t = t.rem_euclid(1.0);
            if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            }
        };
        Rgba::new(
            channel(h + 1.0 / 3.0) as f32,
            channel(h) as f32,
            channel(h - 1.0 / 3.0) as f32,
            a as f32,
        )
    }

    pub fn mix(self, other: Rgba, k: f32) -> Rgba {
        let k = k.clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * k;
        Rgba::new(
            l(self.r, other.r),
            l(self.g, other.g),
            l(self.b, other.b),
            l(self.a, other.a),
        )
    }

    pub fn to_skia(self, alpha: f32) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(self.r, self.g, self.b, (self.a * alpha).clamp(0.0, 1.0))
            .unwrap_or(tiny_skia::Color::BLACK)
    }

    pub fn to_hex(self) -> String {
        let b = |v: f32| (v * 255.0).round() as u8;
        if self.a >= 1.0 {
            format!("#{:02x}{:02x}{:02x}", b(self.r), b(self.g), b(self.b))
        } else {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                b(self.r),
                b(self.g),
                b(self.b),
                b(self.a)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex() {
        assert_eq!(Rgba::parse("#ff5b1f").unwrap().to_hex(), "#ff5b1f");
        assert_eq!(Rgba::parse("#fff").unwrap(), Rgba::WHITE);
        assert_eq!(Rgba::parse("#00000080").unwrap().to_hex(), "#00000080");
        assert!(Rgba::parse("ff0000").is_none());
        assert!(Rgba::parse("#ééé").is_none());
    }

    #[test]
    fn hsl_matches_css() {
        assert_eq!(Rgba::hsl(0.0, 100.0, 50.0, 1.0).to_hex(), "#ff0000");
        assert_eq!(Rgba::hsl(120.0, 100.0, 25.0, 1.0).to_hex(), "#008000");
        assert_eq!(Rgba::hsl(-120.0, 100.0, 50.0, 1.0).to_hex(), "#0000ff");
    }
}
