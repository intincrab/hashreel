//! Browser bindings: the web worker owns one `WasmReel` at a time.

use hashreel_core::grain::{GrainReader, DEFAULT_STRENGTH};
use hashreel_core::proof::{luma_of_rgba, Verifier};
use hashreel_core::{codec, Reel, ReelError};
use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;

fn js_error(err: ReelError) -> JsValue {
    let obj = Object::new();
    let _ = Reflect::set(&obj, &"message".into(), &err.message.into());
    let line = err
        .line
        .map(|l| JsValue::from(l as u32))
        .unwrap_or(JsValue::NULL);
    let _ = Reflect::set(&obj, &"line".into(), &line);
    obj.into()
}

#[wasm_bindgen]
pub struct WasmReel {
    inner: Reel,
}

#[wasm_bindgen]
impl WasmReel {
    /// Throws `{ message, line }` when the reel doesn't compile or run.
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, bytes: u32) -> Result<WasmReel, JsValue> {
        Reel::new(source, bytes as usize)
            .map(|inner| WasmReel { inner })
            .map_err(js_error)
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.inner.config().width
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.inner.config().height
    }

    #[wasm_bindgen(getter)]
    pub fn fps(&self) -> u32 {
        self.inner.config().fps
    }

    #[wasm_bindgen(getter)]
    pub fn duration(&self) -> f64 {
        self.inner.config().duration
    }

    /// Draws time `t` and returns its RGBA pixels (no grain: for previews).
    pub fn render(&mut self, t: f64) -> Result<Vec<u8>, JsValue> {
        self.inner.render(t).map_err(js_error)?;
        Ok(self.inner.pixels().to_vec())
    }

    /// Weaves `source` into frames drawn by `render_frame`. False if it is
    /// too long to carry.
    pub fn embed_source(&mut self, source: &str) -> bool {
        self.inner.embed_source(source, DEFAULT_STRENGTH)
    }

    /// Draws frame `index` with source grain, for export.
    pub fn render_frame(&mut self, index: u32) -> Result<Vec<u8>, JsValue> {
        self.inner.render_frame(index).map_err(js_error)?;
        Ok(self.inner.pixels().to_vec())
    }
}

fn set(obj: &Object, key: &str, value: JsValue) {
    let _ = Reflect::set(obj, &key.into(), &value);
}

/// Reads the source back out of a copy's frames.
#[wasm_bindgen]
pub struct WasmGrainReader {
    inner: GrainReader,
}

#[wasm_bindgen]
impl WasmGrainReader {
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32) -> WasmGrainReader {
        WasmGrainReader {
            inner: GrainReader::new(width, height),
        }
    }

    /// One decoded frame as RGBA, shown at `time` seconds.
    pub fn push_rgba(&mut self, rgba: &[u8], time: f64) {
        self.inner.push_luma(&luma_of_rgba(rgba), time);
    }

    /// `{ source, fragment, frames, matched, packets, margin }`, or throws
    /// `{ message, line: null }`.
    pub fn read(&self) -> Result<JsValue, JsValue> {
        let fail = |message: String| {
            js_error(ReelError {
                message,
                line: None,
            })
        };
        let reading = self.inner.read().map_err(|e| fail(e.to_string()))?;
        let source = codec::unpack(&reading.payload).map_err(fail)?;
        let fragment = codec::fragment_of_payload(&reading.payload)
            .ok_or_else(|| fail("Unknown source format.".into()))?;
        let obj = Object::new();
        set(&obj, "source", source.into());
        set(&obj, "fragment", fragment.into());
        set(&obj, "frames", (reading.frames as u32).into());
        set(&obj, "matched", (reading.matched as u32).into());
        set(&obj, "packets", (reading.packets as u32).into());
        set(&obj, "margin", reading.weakest_margin.into());
        Ok(obj.into())
    }
}

/// Re-renders a recovered reel against a copy, frame by frame.
#[wasm_bindgen]
pub struct WasmVerifier {
    inner: Verifier,
}

#[wasm_bindgen]
impl WasmVerifier {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, bytes: u32, width: u32, height: u32) -> Result<WasmVerifier, JsValue> {
        Verifier::new(source, bytes as usize, width, height)
            .map(|inner| WasmVerifier { inner })
            .map_err(js_error)
    }

    pub fn push_rgba(&mut self, rgba: &[u8], time: f64) -> Result<(), JsValue> {
        self.inner.push(&luma_of_rgba(rgba), time).map_err(js_error)
    }

    /// `{ authentic, frames, cols, rows, noise, spans: [{ first, last,
    /// region: [x0, y0, x1, y1], peak, edited }], heat }` where `heat` is
    /// each block's worst difference ÷ threshold during the edited spans
    /// (zero everywhere when the copy is authentic).
    pub fn verdict(&self) -> JsValue {
        let v = self.inner.verdict();
        let obj = Object::new();
        set(&obj, "authentic", v.authentic().into());
        set(&obj, "frames", (v.frames as u32).into());
        set(&obj, "cols", v.cols.into());
        set(&obj, "rows", v.rows.into());
        set(&obj, "noise", v.noise.into());
        let spans = js_sys::Array::new();
        for s in &v.spans {
            let o = Object::new();
            set(&o, "first", (s.first_frame as u32).into());
            set(&o, "last", (s.last_frame as u32).into());
            set(
                &o,
                "region",
                js_sys::Float32Array::from(&s.region[..]).into(),
            );
            set(&o, "peak", s.peak.into());
            set(&o, "edited", s.edited.into());
            spans.push(&o);
        }
        set(&obj, "spans", spans.into());
        let blocks = (v.cols * v.rows) as usize;
        let mut heat = vec![0f32; blocks];
        for span in v.edits() {
            for row in &v.excess[span.first_frame..=span.last_frame] {
                for (h, e) in heat.iter_mut().zip(row) {
                    *h = h.max(*e);
                }
            }
        }
        set(&obj, "heat", js_sys::Float32Array::from(&heat[..]).into());
        obj.into()
    }
}

#[wasm_bindgen]
pub fn encode(source: &str) -> String {
    codec::encode(source)
}

/// Throws `{ message, line: null }` for a damaged link.
#[wasm_bindgen]
pub fn decode(link: &str) -> Result<String, JsValue> {
    codec::decode(link).map_err(|message| {
        js_error(ReelError {
            message,
            line: None,
        })
    })
}
