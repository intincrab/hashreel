//! Text drawn from embedded fonts, so a reel renders identically in the
//! browser and on the command line. Glyph outlines become tiny-skia paths.

use std::collections::HashMap;
use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, GlyphId, OutlineCurve};
use tiny_skia::{Path, PathBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Sans400,
    Sans600,
    Sans800,
    Mono400,
    Mono600,
    Serif400,
}

const FACES: [(Face, &[u8]); 6] = [
    (Face::Sans400, include_bytes!("../fonts/Inter-Regular.ttf")),
    (Face::Sans600, include_bytes!("../fonts/Inter-SemiBold.ttf")),
    (
        Face::Sans800,
        include_bytes!("../fonts/Inter-ExtraBold.ttf"),
    ),
    (
        Face::Mono400,
        include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    ),
    (
        Face::Mono600,
        include_bytes!("../fonts/JetBrainsMono-SemiBold.ttf"),
    ),
    (
        Face::Serif400,
        include_bytes!("../fonts/InstrumentSerif-Regular.ttf"),
    ),
];

fn fonts() -> &'static [FontRef<'static>] {
    static FONTS: OnceLock<Vec<FontRef<'static>>> = OnceLock::new();
    FONTS.get_or_init(|| {
        FACES
            .iter()
            .map(|(_, bytes)| FontRef::try_from_slice(bytes).expect("embedded font"))
            .collect()
    })
}

impl Face {
    /// `family` is sans, serif or mono; the weight snaps to the nearest embedded one.
    pub fn pick(family: &str, weight: f64) -> Result<Face, String> {
        Ok(match family.trim().to_ascii_lowercase().as_str() {
            "sans" | "sans-serif" | "inter" => match weight {
                w if w < 500.0 => Face::Sans400,
                w if w < 700.0 => Face::Sans600,
                _ => Face::Sans800,
            },
            "mono" | "monospace" | "code" => {
                if weight < 500.0 {
                    Face::Mono400
                } else {
                    Face::Mono600
                }
            }
            "serif" => Face::Serif400,
            other => {
                return Err(format!(
                    "Unknown font family '{other}'. Use \"sans\", \"serif\" or \"mono\"."
                ))
            }
        })
    }

    fn font(self) -> &'static FontRef<'static> {
        &fonts()[FACES.iter().position(|(f, _)| *f == self).unwrap()]
    }

    fn units_per_em(self) -> f32 {
        self.font().units_per_em().unwrap_or(1000.0)
    }
}

/// Unscaled glyph outlines (font units, y pointing down), built once.
#[derive(Default)]
pub struct Glyphs {
    paths: HashMap<(Face, GlyphId), Option<Path>>,
}

pub struct PlacedGlyph<'a> {
    pub path: &'a Path,
    /// Pen position in pixels relative to the start of the line.
    pub x: f32,
    /// Pixels per font unit.
    pub scale: f32,
}

impl Glyphs {
    fn outline(&mut self, face: Face, id: GlyphId) -> Option<&Path> {
        if self.paths.len() > 4096 {
            self.paths.clear();
        }
        self.paths
            .entry((face, id))
            .or_insert_with(|| build_path(face.font(), id))
            .as_ref()
    }

    pub fn width(&self, face: Face, size: f32, line: &str) -> f32 {
        let font = face.font();
        let scale = size / face.units_per_em();
        let mut pen = 0.0;
        let mut prev: Option<GlyphId> = None;
        for ch in line.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                pen += font.kern_unscaled(p, id) * scale;
            }
            pen += font.h_advance_unscaled(id) * scale;
            prev = Some(id);
        }
        pen
    }

    /// Calls `draw` for each visible glyph of one line.
    pub fn layout(
        &mut self,
        face: Face,
        size: f32,
        line: &str,
        mut draw: impl FnMut(PlacedGlyph<'_>),
    ) {
        let font = face.font();
        let scale = size / face.units_per_em();
        let mut pen = 0.0;
        let mut prev: Option<GlyphId> = None;
        for ch in line.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                pen += font.kern_unscaled(p, id) * scale;
            }
            if let Some(path) = self.outline(face, id) {
                draw(PlacedGlyph {
                    path,
                    x: pen,
                    scale,
                });
            }
            pen += font.h_advance_unscaled(id) * scale;
            prev = Some(id);
        }
    }
}

fn build_path(font: &FontRef<'static>, id: GlyphId) -> Option<Path> {
    let outline = font.outline(id)?;
    let mut pb = PathBuilder::new();
    let mut last: Option<ab_glyph::Point> = None;
    let flip = |p: ab_glyph::Point| (p.x, -p.y);
    for curve in &outline.curves {
        let (start, end) = match curve {
            OutlineCurve::Line(a, b) => (*a, *b),
            OutlineCurve::Quad(a, _, b) => (*a, *b),
            OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
        };
        if last != Some(start) {
            if last.is_some() {
                pb.close();
            }
            let (x, y) = flip(start);
            pb.move_to(x, y);
        }
        match curve {
            OutlineCurve::Line(_, b) => {
                let (x, y) = flip(*b);
                pb.line_to(x, y);
            }
            OutlineCurve::Quad(_, c, b) => {
                let ((cx, cy), (x, y)) = (flip(*c), flip(*b));
                pb.quad_to(cx, cy, x, y);
            }
            OutlineCurve::Cubic(_, c1, c2, b) => {
                let ((ax, ay), (bx, by), (x, y)) = (flip(*c1), flip(*c2), flip(*b));
                pb.cubic_to(ax, ay, bx, by, x, y);
            }
        }
        last = Some(end);
    }
    if last.is_some() {
        pb.close();
    }
    pb.finish()
}
