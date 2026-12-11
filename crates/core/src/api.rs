//! Everything a reel script can call. Numbers may be written as integers or
//! floats; colours as "#hex" strings or values from hsl()/rgb().

use std::cell::RefCell;
use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, EvalAltResult, FLOAT, INT};

use crate::color::Rgba;
use crate::math;
use crate::paint::{Config, Painter};
use crate::text::Face;

type Res<T = ()> = Result<T, Box<EvalAltResult>>;

fn num(d: &Dynamic) -> Res<f64> {
    if let Ok(f) = d.as_float() {
        return Ok(f);
    }
    if let Ok(i) = d.as_int() {
        return Ok(i as f64);
    }
    Err(format!("Expected a number but got {}.", d.type_name()).into())
}

fn f(d: &Dynamic) -> Res<f32> {
    num(d).map(|v| v as f32)
}

fn color(d: &Dynamic) -> Res<Rgba> {
    if let Some(c) = d.clone().try_cast::<Rgba>() {
        return Ok(c);
    }
    if let Ok(s) = d.clone().into_immutable_string() {
        return Rgba::parse(&s).ok_or_else(|| {
            format!("'{s}' is not a colour. Use \"#rrggbb\", hsl(h, s, l) or rgb(r, g, b).").into()
        });
    }
    Err(format!("Expected a colour but got {}.", d.type_name()).into())
}

fn points(arr: &Array) -> Res<Vec<(f32, f32)>> {
    if arr.iter().all(|d| d.is_array()) {
        arr.iter()
            .map(|d| {
                let pair = d.read_lock::<Array>().ok_or("Each point must be [x, y].")?;
                match pair.as_slice() {
                    [x, y, ..] => Ok((f(x)?, f(y)?)),
                    _ => Err("Each point must be [x, y].".into()),
                }
            })
            .collect()
    } else {
        if !arr.len().is_multiple_of(2) {
            return Err("A flat point list needs an even count: [x0, y0, x1, y1, ...].".into());
        }
        arr.chunks(2).map(|c| Ok((f(&c[0])?, f(&c[1])?))).collect()
    }
}

fn pairs(arr: &Array) -> Res<Vec<(f64, f64)>> {
    arr.iter()
        .map(|d| {
            let pair = d
                .read_lock::<Array>()
                .ok_or("keys() needs [[time, value], ...].")?;
            match pair.as_slice() {
                [a, b] => Ok((num(a)?, num(b)?)),
                _ => Err("keys() needs [[time, value], ...].".into()),
            }
        })
        .collect()
}

fn text_of(d: &Dynamic) -> String {
    if let Ok(f) = d.as_float() {
        // Avoid "3.0000000000000004" style noise in captions.
        let rounded = (f * 1e6).round() / 1e6;
        return if rounded.fract() == 0.0 && rounded.abs() < 1e15 {
            format!("{}", rounded as i64)
        } else {
            rounded.to_string()
        };
    }
    d.to_string()
}

fn err<T>(r: Result<T, String>) -> Res<T> {
    r.map_err(Into::into)
}

/// Registers the canvas, colour and math API on `engine`.
pub fn register(engine: &mut Engine, painter: Rc<RefCell<Painter>>) {
    engine.register_type_with_name::<Rgba>("Color");
    engine.register_fn("to_string", |c: &mut Rgba| c.to_hex());
    engine.register_fn("to_debug", |c: &mut Rgba| c.to_hex());

    let p = painter;
    macro_rules! with {
        ($p:ident => $body:expr) => {{
            let $p = p.clone();
            $body
        }};
    }

    // ── canvas ───────────────────────────────────────────────────────────
    with!(p => engine.register_fn("video", move |w: Dynamic, h: Dynamic, fps: Dynamic, secs: Dynamic| -> Res {
        let config = err(Config::checked(num(&w)?, num(&h)?, num(&fps)?, num(&secs)?))?;
        err(p.borrow_mut().video(config))
    }));
    with!(p => engine.register_fn("background", move |c: Dynamic| -> Res { err(p.borrow_mut().background(color(&c)?)) }));
    with!(p => engine.register_fn("fill", move |c: Dynamic| -> Res { p.borrow_mut().fill(Some(color(&c)?)); Ok(()) }));
    with!(p => engine.register_fn("no_fill", move || p.borrow_mut().fill(None)));
    with!(p => engine.register_fn("stroke", move |c: Dynamic| -> Res { p.borrow_mut().stroke(Some(color(&c)?), None); Ok(()) }));
    with!(p => engine.register_fn("stroke", move |c: Dynamic, w: Dynamic| -> Res {
        p.borrow_mut().stroke(Some(color(&c)?), Some(f(&w)?));
        Ok(())
    }));
    with!(p => engine.register_fn("no_stroke", move || p.borrow_mut().stroke(None, None)));
    with!(p => engine.register_fn("alpha", move |a: Dynamic| -> Res { p.borrow_mut().alpha(f(&a)?); Ok(()) }));
    with!(p => engine.register_fn("blend", move |m: &str| -> Res { err(p.borrow_mut().blend(m)) }));
    with!(p => engine.register_fn("push", move || -> Res { err(p.borrow_mut().push()) }));
    with!(p => engine.register_fn("pop", move || p.borrow_mut().pop()));
    with!(p => engine.register_fn("translate", move |x: Dynamic, y: Dynamic| -> Res { p.borrow_mut().translate(f(&x)?, f(&y)?); Ok(()) }));
    with!(p => engine.register_fn("rotate", move |a: Dynamic| -> Res { p.borrow_mut().rotate(f(&a)?); Ok(()) }));
    with!(p => engine.register_fn("scale", move |s: Dynamic| -> Res { let s = f(&s)?; p.borrow_mut().scale(s, s); Ok(()) }));
    with!(p => engine.register_fn("scale", move |x: Dynamic, y: Dynamic| -> Res { p.borrow_mut().scale(f(&x)?, f(&y)?); Ok(()) }));

    with!(p => engine.register_fn("rect", move |x: Dynamic, y: Dynamic, w: Dynamic, h: Dynamic| -> Res {
        err(p.borrow_mut().rect(f(&x)?, f(&y)?, f(&w)?, f(&h)?, 0.0))
    }));
    with!(p => engine.register_fn("rect", move |x: Dynamic, y: Dynamic, w: Dynamic, h: Dynamic, r: Dynamic| -> Res {
        err(p.borrow_mut().rect(f(&x)?, f(&y)?, f(&w)?, f(&h)?, f(&r)?))
    }));
    with!(p => engine.register_fn("circle", move |x: Dynamic, y: Dynamic, r: Dynamic| -> Res {
        let r = f(&r)?;
        err(p.borrow_mut().ellipse(f(&x)?, f(&y)?, r, r))
    }));
    with!(p => engine.register_fn("ellipse", move |x: Dynamic, y: Dynamic, rx: Dynamic, ry: Dynamic| -> Res {
        err(p.borrow_mut().ellipse(f(&x)?, f(&y)?, f(&rx)?, f(&ry)?))
    }));
    with!(p => engine.register_fn("arc", move |x: Dynamic, y: Dynamic, r: Dynamic, a: Dynamic, b: Dynamic| -> Res {
        err(p.borrow_mut().arc(f(&x)?, f(&y)?, f(&r)?, f(&a)?, f(&b)?))
    }));
    with!(p => engine.register_fn("line", move |x1: Dynamic, y1: Dynamic, x2: Dynamic, y2: Dynamic| -> Res {
        err(p.borrow_mut().line(f(&x1)?, f(&y1)?, f(&x2)?, f(&y2)?))
    }));
    with!(p => engine.register_fn("poly", move |pts: Array| -> Res { err(p.borrow_mut().poly(&points(&pts)?, true)) }));
    with!(p => engine.register_fn("path", move |pts: Array| -> Res { err(p.borrow_mut().poly(&points(&pts)?, false)) }));

    with!(p => engine.register_fn("font", move |size: Dynamic| -> Res {
        let mut painter = p.borrow_mut();
        painter.font(f(&size)?, Face::Sans400);
        Ok(())
    }));
    with!(p => engine.register_fn("font", move |size: Dynamic, family: &str| -> Res {
        p.borrow_mut().font(f(&size)?, err(Face::pick(family, 400.0))?);
        Ok(())
    }));
    with!(p => engine.register_fn("font", move |size: Dynamic, family: &str, weight: Dynamic| -> Res {
        p.borrow_mut().font(f(&size)?, err(Face::pick(family, num(&weight)?))?);
        Ok(())
    }));
    with!(p => engine.register_fn("align", move |a: &str| -> Res { err(p.borrow_mut().align(a)) }));
    with!(p => engine.register_fn("text", move |s: Dynamic, x: Dynamic, y: Dynamic| -> Res {
        err(p.borrow_mut().text(&text_of(&s), f(&x)?, f(&y)?))
    }));
    with!(p => engine.register_fn("text_width", move |s: Dynamic| -> FLOAT { p.borrow().text_width(&text_of(&s)) as FLOAT }));

    // ── colour ───────────────────────────────────────────────────────────
    engine.register_fn("hsl", |h: Dynamic, s: Dynamic, l: Dynamic| -> Res<Rgba> {
        Ok(Rgba::hsl(num(&h)?, num(&s)?, num(&l)?, 1.0))
    });
    engine.register_fn(
        "hsl",
        |h: Dynamic, s: Dynamic, l: Dynamic, a: Dynamic| -> Res<Rgba> {
            Ok(Rgba::hsl(num(&h)?, num(&s)?, num(&l)?, num(&a)?))
        },
    );
    engine.register_fn("rgb", |r: Dynamic, g: Dynamic, b: Dynamic| -> Res<Rgba> {
        Ok(Rgba::new(
            f(&r)? / 255.0,
            f(&g)? / 255.0,
            f(&b)? / 255.0,
            1.0,
        ))
    });
    engine.register_fn(
        "rgb",
        |r: Dynamic, g: Dynamic, b: Dynamic, a: Dynamic| -> Res<Rgba> {
            Ok(Rgba::new(
                f(&r)? / 255.0,
                f(&g)? / 255.0,
                f(&b)? / 255.0,
                f(&a)?,
            ))
        },
    );
    engine.register_fn("mix", |a: Dynamic, b: Dynamic, k: Dynamic| -> Res<Rgba> {
        Ok(color(&a)?.mix(color(&b)?, f(&k)?))
    });
    engine.register_fn("fade", |c: Dynamic, a: Dynamic| -> Res<Rgba> {
        let c = color(&c)?;
        Ok(Rgba::new(c.r, c.g, c.b, c.a * f(&a)?))
    });

    // ── timing and maths ─────────────────────────────────────────────────
    engine.register_fn("lerp", |a: Dynamic, b: Dynamic, k: Dynamic| -> Res<FLOAT> {
        Ok(math::lerp(num(&a)?, num(&b)?, num(&k)?))
    });
    engine.register_fn("clamp", |v: Dynamic| -> Res<FLOAT> {
        Ok(math::clamp(num(&v)?, 0.0, 1.0))
    });
    engine.register_fn(
        "clamp",
        |v: Dynamic, a: Dynamic, b: Dynamic| -> Res<FLOAT> {
            Ok(math::clamp(num(&v)?, num(&a)?, num(&b)?))
        },
    );
    engine.register_fn(
        "map",
        |v: Dynamic, a: Dynamic, b: Dynamic, c: Dynamic, d: Dynamic| -> Res<FLOAT> {
            Ok(math::map(num(&v)?, num(&a)?, num(&b)?, num(&c)?, num(&d)?))
        },
    );
    engine.register_fn(
        "smooth",
        |a: Dynamic, b: Dynamic, v: Dynamic| -> Res<FLOAT> {
            Ok(math::smooth(num(&a)?, num(&b)?, num(&v)?))
        },
    );
    engine.register_fn("fract", |v: Dynamic| -> Res<FLOAT> {
        let v = num(&v)?;
        Ok(v - v.floor())
    });
    engine.register_fn("ease", |name: &str, k: Dynamic| -> Res<FLOAT> {
        err(math::ease(name, num(&k)?))
    });
    engine.register_fn("seg", |t: Dynamic, s: Dynamic, d: Dynamic| -> Res<FLOAT> {
        err(math::seg(num(&t)?, num(&s)?, num(&d)?, "out"))
    });
    engine.register_fn(
        "seg",
        |t: Dynamic, s: Dynamic, d: Dynamic, e: &str| -> Res<FLOAT> {
            err(math::seg(num(&t)?, num(&s)?, num(&d)?, e))
        },
    );
    engine.register_fn("keys", |t: Dynamic, frames: Array| -> Res<FLOAT> {
        err(math::keys(num(&t)?, &pairs(&frames)?, "inOut"))
    });
    engine.register_fn("keys", |t: Dynamic, frames: Array, e: &str| -> Res<FLOAT> {
        err(math::keys(num(&t)?, &pairs(&frames)?, e))
    });
    engine.register_fn("rnd", |i: Dynamic| -> Res<FLOAT> {
        Ok(math::rnd(num(&i)?, 0.0))
    });
    engine.register_fn("rnd", |i: Dynamic, j: Dynamic| -> Res<FLOAT> {
        Ok(math::rnd(num(&i)?, num(&j)?))
    });
    engine.register_fn("noise", |x: Dynamic| -> Res<FLOAT> {
        Ok(math::noise(num(&x)?, 0.0))
    });
    engine.register_fn("noise", |x: Dynamic, y: Dynamic| -> Res<FLOAT> {
        Ok(math::noise(num(&x)?, num(&y)?))
    });

    // Fallbacks so these accept integers and mixed arguments as well.
    macro_rules! unary {
        ($($name:literal => $op:expr),* $(,)?) => {$(
            engine.register_fn($name, |v: Dynamic| -> Res<FLOAT> { let v = num(&v)?; Ok(($op)(v)) });
        )*};
    }
    unary!(
        "sin" => f64::sin, "cos" => f64::cos, "tan" => f64::tan, "sqrt" => f64::sqrt,
        "abs" => f64::abs, "floor" => f64::floor, "ceil" => f64::ceil, "exp" => f64::exp,
        "ln" => f64::ln, "sign" => f64::signum,
    );
    engine.register_fn("round", |v: Dynamic| -> Res<FLOAT> { Ok(num(&v)?.round()) });
    engine.register_fn("pow", |a: Dynamic, b: Dynamic| -> Res<FLOAT> {
        Ok(num(&a)?.powf(num(&b)?))
    });
    engine.register_fn("atan2", |y: Dynamic, x: Dynamic| -> Res<FLOAT> {
        Ok(num(&y)?.atan2(num(&x)?))
    });
    engine.register_fn("hypot", |x: Dynamic, y: Dynamic| -> Res<FLOAT> {
        Ok(num(&x)?.hypot(num(&y)?))
    });
    // Integers stay integers, so min/max results still work as counts.
    engine.register_fn("min", |a: Dynamic, b: Dynamic| -> Res<Dynamic> {
        Ok(match (a.as_int(), b.as_int()) {
            (Ok(x), Ok(y)) => Dynamic::from_int(x.min(y)),
            _ => Dynamic::from_float(num(&a)?.min(num(&b)?)),
        })
    });
    engine.register_fn("max", |a: Dynamic, b: Dynamic| -> Res<Dynamic> {
        Ok(match (a.as_int(), b.as_int()) {
            (Ok(x), Ok(y)) => Dynamic::from_int(x.max(y)),
            _ => Dynamic::from_float(num(&a)?.max(num(&b)?)),
        })
    });
    // Rhai's own int() returns a float; these exact signatures take precedence.
    engine.register_fn("int", |v: FLOAT| -> INT { v.floor() as INT });
    engine.register_fn("int", |v: INT| -> INT { v });
}
