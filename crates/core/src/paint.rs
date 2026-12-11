//! The canvas a reel draws on: p5-style state (fill, stroke, transform)
//! over a tiny-skia pixmap.

use tiny_skia::{
    BlendMode, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke,
    Transform,
};

use crate::color::Rgba;
use crate::text::{Face, Glyphs};

pub const MAX_SIDE: u32 = 3840;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration: f64,
}

impl Config {
    pub fn frames(&self) -> u32 {
        ((self.duration * self.fps as f64).round() as u32).max(1)
    }

    pub fn checked(width: f64, height: f64, fps: f64, duration: f64) -> Result<Config, String> {
        let side = |v: f64, name: &str| -> Result<u32, String> {
            if !(16.0..=MAX_SIDE as f64).contains(&v) {
                return Err(format!(
                    "video(): {name} must be between 16 and {MAX_SIDE} pixels."
                ));
            }
            let v = v.round() as u32;
            Ok(if v.is_multiple_of(2) { v } else { v + 1 }) // H.264 needs even sides.
        };
        if !(1.0..=120.0).contains(&fps) {
            return Err("video(): fps must be between 1 and 120.".into());
        }
        if !(0.1..=600.0).contains(&duration) {
            return Err("video(): seconds must be between 0.1 and 600.".into());
        }
        Ok(Config {
            width: side(width, "width")?,
            height: side(height, "height")?,
            fps: fps.round() as u32,
            duration,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone)]
struct Style {
    fill: Option<Rgba>,
    stroke: Option<Rgba>,
    stroke_width: f32,
    alpha: f32,
    blend: BlendMode,
    transform: Transform,
    face: Face,
    size: f32,
    align: Align,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Some(Rgba::WHITE),
            stroke: None,
            stroke_width: 2.0,
            alpha: 1.0,
            blend: BlendMode::SourceOver,
            transform: Transform::identity(),
            face: Face::Sans400,
            size: 48.0,
            align: Align::Left,
        }
    }
}

#[derive(Default)]
pub struct Painter {
    pub config: Option<Config>,
    pixmap: Option<Pixmap>,
    style: Style,
    stack: Vec<Style>,
    glyphs: Glyphs,
}

type R<T = ()> = Result<T, String>;

impl Painter {
    pub fn pixmap(&self) -> Option<&Pixmap> {
        self.pixmap.as_ref()
    }

    pub fn pixmap_mut(&mut self) -> Option<&mut Pixmap> {
        self.pixmap.as_mut()
    }

    /// Records the reel's size the first time; later calls must agree.
    pub fn video(&mut self, config: Config) -> R {
        match self.config {
            None => {
                self.pixmap = Some(
                    Pixmap::new(config.width, config.height)
                        .ok_or("video(): could not allocate the canvas.")?,
                );
                self.config = Some(config);
                self.begin_frame();
                Ok(())
            }
            Some(existing) if existing == config => Ok(()),
            Some(_) => Err("video() must be called once, with the same values every frame.".into()),
        }
    }

    pub fn begin_frame(&mut self) {
        self.style = Style::default();
        self.stack.clear();
        if let Some(pixmap) = self.pixmap.as_mut() {
            pixmap.fill(tiny_skia::Color::BLACK);
        }
    }

    fn canvas(&mut self) -> R<&mut Pixmap> {
        self.pixmap
            .as_mut()
            .ok_or_else(|| "Call video(width, height, fps, seconds) before drawing.".to_string())
    }

    // ── state ────────────────────────────────────────────────────────────

    pub fn background(&mut self, color: Rgba) -> R {
        let pixmap = self.canvas()?;
        // Always opaque: the frame is a video frame, not a transparent layer.
        pixmap.fill(Rgba { a: 1.0, ..color }.to_skia(1.0));
        Ok(())
    }

    pub fn fill(&mut self, color: Option<Rgba>) {
        self.style.fill = color;
    }

    pub fn stroke(&mut self, color: Option<Rgba>, width: Option<f32>) {
        self.style.stroke = color;
        if let Some(w) = width {
            self.style.stroke_width = w.max(0.0);
        }
    }

    pub fn alpha(&mut self, a: f32) {
        self.style.alpha = if a.is_finite() {
            a.clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    pub fn blend(&mut self, name: &str) -> R {
        self.style.blend = match name.to_ascii_lowercase().as_str() {
            "normal" | "source-over" => BlendMode::SourceOver,
            "add" | "lighter" | "plus" => BlendMode::Plus,
            "multiply" => BlendMode::Multiply,
            "screen" => BlendMode::Screen,
            "overlay" => BlendMode::Overlay,
            "darken" => BlendMode::Darken,
            "lighten" => BlendMode::Lighten,
            "difference" => BlendMode::Difference,
            "exclusion" => BlendMode::Exclusion,
            other => return Err(format!("Unknown blend mode '{other}'. Try normal, add, multiply, screen, overlay or difference.")),
        };
        Ok(())
    }

    pub fn push(&mut self) -> R {
        if self.stack.len() >= 256 {
            return Err("push() was called more than 256 times without pop().".into());
        }
        self.stack.push(self.style.clone());
        Ok(())
    }

    pub fn pop(&mut self) {
        if let Some(style) = self.stack.pop() {
            self.style = style;
        }
    }

    pub fn translate(&mut self, x: f32, y: f32) {
        self.style.transform = self.style.transform.pre_translate(x, y);
    }

    pub fn rotate(&mut self, radians: f32) {
        self.style.transform = self.style.transform.pre_rotate(radians.to_degrees());
    }

    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.style.transform = self.style.transform.pre_scale(sx, sy);
    }

    pub fn font(&mut self, size: f32, face: Face) {
        self.style.size = size.clamp(1.0, 2000.0);
        self.style.face = face;
    }

    pub fn align(&mut self, name: &str) -> R {
        self.style.align = match name.to_ascii_lowercase().as_str() {
            "left" | "start" => Align::Left,
            "center" | "centre" | "middle" => Align::Center,
            "right" | "end" => Align::Right,
            other => {
                return Err(format!(
                    "Unknown alignment '{other}'. Use \"left\", \"center\" or \"right\"."
                ))
            }
        };
        Ok(())
    }

    // ── shapes ───────────────────────────────────────────────────────────

    fn paint(&self, color: Rgba) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia(self.style.alpha));
        paint.anti_alias = true;
        paint.blend_mode = self.style.blend;
        paint
    }

    fn draw(&mut self, path: Option<Path>) -> R {
        let Some(path) = path else { return Ok(()) };
        let fill = self.style.fill.map(|c| self.paint(c));
        let stroke = self
            .style
            .stroke
            .filter(|_| self.style.stroke_width > 0.0)
            .map(|c| self.paint(c));
        let width = self.style.stroke_width;
        let transform = self.style.transform;
        let pixmap = self.canvas()?;
        if let Some(paint) = fill {
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
        if let Some(paint) = stroke {
            let stroke = Stroke {
                width,
                line_join: LineJoin::Round,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }
        Ok(())
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> R {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
        if r <= 0.0 {
            return self.draw(Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect));
        }
        let k = r * 0.447_715; // 1 - 0.552285: cubic circle approximation
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        pb.line_to(x, y + r);
        pb.cubic_to(x, y + k, x + k, y, x + r, y);
        pb.close();
        self.draw(pb.finish())
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) -> R {
        let (rx, ry) = (rx.abs(), ry.abs());
        self.draw(
            Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).and_then(PathBuilder::from_oval),
        )
    }

    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, start: f32, end: f32) -> R {
        let sweep = (end - start).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
        let steps = ((sweep.abs() / std::f32::consts::TAU) * 96.0)
            .ceil()
            .max(2.0) as usize;
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let a = start + sweep * i as f32 / steps as f32;
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                pb.move_to(x, y)
            } else {
                pb.line_to(x, y)
            }
        }
        self.draw_open(pb.finish())
    }

    /// Strokes an open path, with the fill colour when no stroke is set.
    fn draw_open(&mut self, path: Option<Path>) -> R {
        let saved = (self.style.fill, self.style.stroke);
        self.style.stroke = self.style.stroke.or(self.style.fill);
        self.style.fill = None;
        let result = self.draw(path);
        (self.style.fill, self.style.stroke) = saved;
        result
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> R {
        let mut pb = PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        self.draw_open(pb.finish())
    }

    pub fn poly(&mut self, points: &[(f32, f32)], closed: bool) -> R {
        let mut pb = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                pb.move_to(*x, *y)
            } else {
                pb.line_to(*x, *y)
            }
        }
        if closed {
            pb.close();
            self.draw(pb.finish())
        } else {
            self.draw_open(pb.finish())
        }
    }

    // ── text ─────────────────────────────────────────────────────────────

    pub fn text_width(&self, text: &str) -> f32 {
        text.lines()
            .map(|l| self.glyphs.width(self.style.face, self.style.size, l))
            .fold(0.0, f32::max)
    }

    /// Draws text with its first baseline at y. Lines split on "\n".
    pub fn text(&mut self, text: &str, x: f32, y: f32) -> R {
        let Some(color) = self.style.fill else {
            return Ok(());
        };
        let paint = self.paint(color);
        let Style {
            face,
            size,
            align,
            transform,
            ..
        } = self.style.clone();
        let pixmap = self
            .pixmap
            .as_mut()
            .ok_or("Call video(width, height, fps, seconds) before drawing.")?;
        for (i, line) in text.split('\n').enumerate() {
            let width = self.glyphs.width(face, size, line);
            let left = match align {
                Align::Left => x,
                Align::Center => x - width / 2.0,
                Align::Right => x - width,
            };
            let baseline = y + i as f32 * size * 1.2;
            self.glyphs.layout(face, size, line, |glyph| {
                let t = transform
                    .pre_translate(left + glyph.x, baseline)
                    .pre_scale(glyph.scale, glyph.scale);
                pixmap.fill_path(glyph.path, &paint, FillRule::Winding, t, None);
            });
        }
        Ok(())
    }
}
