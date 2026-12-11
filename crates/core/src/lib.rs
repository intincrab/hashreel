//! hashreel: a video that lives in a URL.
//!
//! A reel is a short Rhai script. It runs once per frame with `t` (seconds)
//! in scope and draws on a tiny-skia canvas, so every frame is a pure
//! function of time and can be rendered in any order, on any thread.

mod api;
pub mod codec;
pub mod color;
pub mod grain;
pub mod math;
pub mod paint;
pub mod proof;
pub mod text;

use std::cell::{Ref, RefCell};
use std::fmt;
use std::rc::Rc;

use rhai::{Engine, EvalAltResult, ParseError, Position, Scope, AST, INT};

pub use paint::Config;
use paint::Painter;

/// Script operations allowed per frame; stops endless loops.
pub const MAX_OPERATIONS: u64 = 30_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct ReelError {
    pub message: String,
    /// 1-based line in the reel's source, when known.
    pub line: Option<usize>,
}

impl fmt::Display for ReelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for ReelError {}

fn strip_position(message: String) -> String {
    match message.rfind(" (line ") {
        Some(i) if message.ends_with(')') => message[..i].to_string(),
        _ => message,
    }
}

fn line_of(pos: Position) -> Option<usize> {
    pos.line()
}

impl From<Box<EvalAltResult>> for ReelError {
    fn from(err: Box<EvalAltResult>) -> Self {
        // Errors inside closures carry the innermost position.
        let mut line = line_of(err.position());
        let mut inner: &EvalAltResult = &err;
        while let EvalAltResult::ErrorInFunctionCall(_, _, next, _) = inner {
            line = line_of(next.position()).or(line);
            inner = next;
        }
        let message = match &*err {
            EvalAltResult::ErrorTooManyOperations(_) => {
                "This frame ran too long (over 30 million steps). Is there an endless loop?"
                    .to_string()
            }
            _ => match inner {
                // Our own errors read better without Rhai's "Runtime error:" prefix.
                EvalAltResult::ErrorRuntime(value, _) => value.to_string(),
                _ => strip_position(inner.to_string()),
            },
        };
        ReelError { message, line }
    }
}

impl From<ParseError> for ReelError {
    fn from(err: ParseError) -> Self {
        let line = line_of(err.position());
        ReelError {
            message: strip_position(err.to_string()),
            line,
        }
    }
}

impl From<String> for ReelError {
    fn from(message: String) -> Self {
        ReelError {
            message,
            line: None,
        }
    }
}

fn engine(painter: Rc<RefCell<Painter>>) -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(64);
    engine.set_max_expr_depths(64, 64);
    engine.set_max_string_size(100_000);
    engine.set_max_array_size(200_000);
    engine.set_max_map_size(10_000);
    engine.set_max_variables(10_000);
    engine.set_max_functions(1_000);
    engine.disable_symbol("eval");
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});
    api::register(&mut engine, painter);
    engine
}

pub struct Reel {
    engine: Engine,
    ast: AST,
    painter: Rc<RefCell<Painter>>,
    config: Config,
    bytes: INT,
    grain: Option<grain::Grain>,
}

impl Reel {
    /// Compiles `source` and runs it once at t = 0 to read its size and catch
    /// mistakes. `bytes` is the length of the link fragment, exposed to the
    /// script as `bytes`.
    pub fn new(source: &str, bytes: usize) -> Result<Reel, ReelError> {
        if source.len() > codec::MAX_SOURCE_BYTES {
            return Err(format!(
                "The reel is longer than {} KB.",
                codec::MAX_SOURCE_BYTES / 1024
            )
            .into());
        }
        let painter = Rc::new(RefCell::new(Painter::default()));
        let engine = engine(painter.clone());
        let ast = engine.compile(source)?;
        let mut reel = Reel {
            engine,
            ast,
            painter,
            config: Config {
                width: 1080,
                height: 1080,
                fps: 30,
                duration: 1.0,
            },
            bytes: bytes as INT,
            grain: None,
        };
        reel.run(0.0)?;
        reel.config = reel.painter.borrow().config.ok_or_else(|| {
            ReelError::from("The reel never called video(width, height, fps, seconds). Put it on the first line.".to_string())
        })?;
        // Run again now that w and h are real.
        reel.run(0.0)?;
        Ok(reel)
    }

    pub fn config(&self) -> Config {
        self.config
    }

    /// Draws the frame at `t` seconds.
    pub fn render(&mut self, t: f64) -> Result<(), ReelError> {
        self.run(t)
    }

    /// Makes `render_frame` weave `source` into every frame as grain, so any
    /// copy of the exported video carries the code that made it. Returns
    /// false when the source is too long to carry.
    pub fn embed_source(&mut self, source: &str, strength: f32) -> bool {
        self.grain = grain::Grain::new(&codec::pack(source), strength);
        self.grain.is_some()
    }

    /// Draws frame `index` (0-based), with source grain if it is embedded.
    pub fn render_frame(&mut self, index: u32) -> Result<(), ReelError> {
        self.run(index as f64 / self.config.fps as f64)?;
        if let Some(grain) = self.grain.as_mut() {
            if let Some(pixmap) = self.painter.borrow_mut().pixmap_mut() {
                grain.apply(pixmap, index);
            }
        }
        Ok(())
    }

    /// The last frame as RGBA bytes. Frames are opaque, so these are plain
    /// (not premultiplied) values.
    pub fn pixels(&self) -> Ref<'_, [u8]> {
        Ref::map(self.painter.borrow(), |p| {
            p.pixmap().map(|m| m.data()).unwrap_or(&[])
        })
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        let painter = self.painter.borrow();
        let pixmap = painter.pixmap().ok_or("No frame has been drawn.")?;
        pixmap.encode_png().map_err(|e| e.to_string())
    }

    fn run(&mut self, t: f64) -> Result<(), ReelError> {
        self.painter.borrow_mut().begin_frame();
        let Config {
            width,
            height,
            fps,
            duration,
        } = self.config;
        let mut scope = Scope::new();
        scope.push_constant("t", t);
        scope.push_constant("p", (t / duration).clamp(0.0, 1.0));
        scope.push_constant("frame", (t * fps as f64).round() as INT);
        scope.push_constant("w", width as f64);
        scope.push_constant("h", height as f64);
        scope.push_constant("fps", fps as INT);
        scope.push_constant("duration", duration);
        scope.push_constant("bytes", self.bytes);
        scope.push_constant("PI", std::f64::consts::PI);
        scope.push_constant("TAU", std::f64::consts::TAU);
        self.engine.run_ast_with_scope(&mut scope, &self.ast)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(reel: &Reel, x: u32, y: u32) -> [u8; 4] {
        let w = reel.config().width;
        let i = ((y * w + x) * 4) as usize;
        let px = reel.pixels();
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    }

    #[test]
    fn draws_a_frame() {
        let mut reel = Reel::new(
            "video(64, 32, 30, 2);\nbackground(\"#102030\");\nfill(\"#ff0000\");\nrect(0, 0, w / 2 * p * 2, h);",
            0,
        )
        .unwrap();
        assert_eq!(
            reel.config(),
            Config {
                width: 64,
                height: 32,
                fps: 30,
                duration: 2.0
            }
        );
        reel.render(1.0).unwrap();
        assert_eq!(pixel(&reel, 5, 5), [255, 0, 0, 255]);
        assert_eq!(pixel(&reel, 60, 5), [0x10, 0x20, 0x30, 255]);
        reel.render(0.0).unwrap();
        assert_eq!(pixel(&reel, 5, 5), [0x10, 0x20, 0x30, 255]);
    }

    #[test]
    fn mixes_integers_and_floats() {
        let src = "video(32, 32, 30, 1);\nlet i = 3;\nlet a = i * 0.5 + 1 - t / 2;\nif a > 2 { fill(hsl(i * 40, 50, 50)); }\nlet b = sin(i) + max(i, 2.5) + floor(i);\nlet n = \"abc\".sub_string(0, max(0, int(t * 3.7)));\ncircle(w / 2, h / 2, 10);\ntext(1.0 + 2.0, 0, 20);";
        Reel::new(src, 0).unwrap();
    }

    #[test]
    fn reports_lines() {
        let err = Reel::new("video(32, 32, 30, 1);\n\nfill(\"nope\");", 0)
            .err()
            .unwrap();
        assert_eq!(err.line, Some(3), "{err}");
        assert!(err.message.contains("not a colour"), "{err}");

        let err = Reel::new("video(32, 32, 30, 1);\nlet x = ;", 0)
            .err()
            .unwrap();
        assert_eq!(err.line, Some(2), "{err}");

        let err = Reel::new("rect(0, 0, 1, 1);", 0).err().unwrap();
        assert!(err.message.contains("video("), "{err}");

        let err = Reel::new("let x = 1;", 0).err().unwrap();
        assert!(err.message.contains("never called video"), "{err}");
    }

    #[test]
    fn stops_endless_loops() {
        let err = Reel::new("video(32, 32, 30, 1);\nloop { }", 0)
            .err()
            .unwrap();
        assert!(err.message.contains("endless loop"), "{err}");
    }

    #[test]
    fn renders_text() {
        let mut reel = Reel::new(
            "video(200, 80, 30, 1);\nbackground(\"#000\");\nfill(\"#fff\");\nfont(60, \"sans\", 800);\ntext(\"HI\", 10, 65);",
            0,
        )
        .unwrap();
        reel.render(0.0).unwrap();
        let lit = reel.pixels().chunks(4).filter(|p| p[0] > 128).count();
        assert!(lit > 500, "only {lit} lit pixels");
    }
}
