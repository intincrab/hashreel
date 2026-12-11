//! hashreel CLI: render a reel link (or a .rhai file) natively.
//! Frames are pure functions of time, so they render on every core at once.

use std::collections::BTreeMap;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use std::io::{BufReader, Read};

use hashreel_core::grain::{GrainReader, DEFAULT_STRENGTH};
use hashreel_core::proof::Verifier;
use hashreel_core::{codec, Reel, ReelError};

const USAGE: &str = "hashreel — a video that lives in a URL

USAGE:
  hashreel render <link|file.rhai> [-o out.mp4] [-j threads] [--crf 18] [--grain 4 | --clean]
  hashreel reveal <video> [-o source.rhai] [--verify]
  hashreel frame  <link|file.rhai> [--at seconds] [-o frame.png]
  hashreel link   <file.rhai> [--base URL]
  hashreel source <link>

A link is anything with the reel after '#', e.g. https://hashreel.vercel.app/#1K8t…
Rendered videos carry their own source as faint grain; `reveal` reads it back
from any copy, and --verify re-renders it to show what, if anything, was edited.";

/// Flags that take no value.
const SWITCHES: [&str; 2] = ["clean", "verify"];

const DEFAULT_BASE: &str = "https://hashreel.vercel.app/";

struct Args {
    positional: Vec<String>,
    flags: Vec<(String, String)>,
}

impl Args {
    fn parse(raw: impl Iterator<Item = String>) -> Result<Args, String> {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut raw = raw.peekable();
        while let Some(arg) = raw.next() {
            if let Some(name) = arg
                .strip_prefix("--")
                .or_else(|| arg.strip_prefix('-').filter(|n| n.len() == 1))
            {
                if SWITCHES.contains(&name) {
                    flags.push((name.to_string(), String::new()));
                    continue;
                }
                let value = raw.next().ok_or_else(|| format!("{arg} needs a value"))?;
                flags.push((name.to_string(), value));
            } else {
                positional.push(arg);
            }
        }
        Ok(Args { positional, flags })
    }

    fn flag(&self, names: &[&str]) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(n, _)| names.contains(&n.as_str()))
            .map(|(_, v)| v.as_str())
    }

    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }

    fn input(&self) -> Result<&str, String> {
        self.positional
            .get(1)
            .map(String::as_str)
            .ok_or_else(|| "Missing the link or file.".to_string())
    }
}

/// Reads a reel from a file or a link. Returns (source, fragment length).
fn load(input: &str) -> Result<(String, usize), String> {
    let path = Path::new(input);
    if path.is_file() {
        let source =
            std::fs::read_to_string(path).map_err(|e| format!("Can't read {input}: {e}"))?;
        let bytes = codec::encode(&source).len();
        return Ok((source, bytes));
    }
    let source = codec::decode(input)?;
    Ok((source, codec::fragment_of(input).len()))
}

fn reel_error(err: ReelError) -> String {
    format!("The reel failed: {err}")
}

fn render(args: &Args) -> Result<(), String> {
    let (source, bytes) = load(args.input()?)?;
    let probe = Reel::new(&source, bytes).map_err(reel_error)?;
    let config = probe.config();
    drop(probe);
    let out = PathBuf::from(args.flag(&["o", "out"]).unwrap_or("reel.mp4"));
    let crf = args.flag(&["crf"]).unwrap_or("18");
    let threads = match args.flag(&["j", "threads"]) {
        Some(n) => n.parse::<usize>().map_err(|_| "-j needs a number")?.max(1),
        None => std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4),
    };
    let total = config.frames();
    let strength: f32 = match args.flag(&["grain"]) {
        Some(v) => v
            .parse()
            .map_err(|_| "--grain needs a number (levels, e.g. 4)")?,
        None => DEFAULT_STRENGTH,
    };
    let grain = !args.has("clean") && strength > 0.0;
    if grain
        && codec::pack(&source).len()
            > hashreel_core::grain::MAX_PACKETS * hashreel_core::grain::DATA_BYTES
    {
        return Err("This reel is too long to carry as grain. Use --clean, or shorten it.".into());
    }

    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &format!("{}x{}", config.width, config.height), "-r", &config.fps.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", crf, "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(&out)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start ffmpeg ({e}). Install it (e.g. `brew install ffmpeg`), or use `hashreel frame` for PNGs."))?;
    let mut stdin = ffmpeg.stdin.take().expect("piped stdin");

    eprintln!(
        "Rendering {}×{} · {} fps · {:.2} s · {total} frames on {threads} threads → {}",
        config.width,
        config.height,
        config.fps,
        config.duration,
        out.display()
    );
    if grain {
        let packets = codec::pack(&source)
            .len()
            .div_ceil(hashreel_core::grain::DATA_BYTES);
        eprintln!(
            "Weaving the source into the picture as grain ({packets} packets, strength {strength})"
        );
    }
    let started = Instant::now();
    let next = AtomicU32::new(0);
    let written = AtomicU32::new(0);
    let stop = AtomicBool::new(false);
    let window = (threads as u32) * 4;
    let (tx, rx) = mpsc::sync_channel::<(u32, Result<Vec<u8>, ReelError>)>(threads * 2);

    let result = std::thread::scope(|scope| -> Result<(), String> {
        for _ in 0..threads {
            let tx = tx.clone();
            let (source, next, written, stop) = (&source, &next, &written, &stop);
            scope.spawn(move || {
                let mut reel = match Reel::new(source, bytes) {
                    Ok(mut reel) => {
                        if grain {
                            reel.embed_source(source, strength);
                        }
                        reel
                    }
                    Err(err) => {
                        let _ = tx.send((0, Err(err)));
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= total || stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // Don't run too far ahead of the frame being written.
                    while i > written.load(Ordering::Relaxed) + window
                        && !stop.load(Ordering::Relaxed)
                    {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    let frame = reel.render_frame(i).map(|_| reel.pixels().to_vec());
                    if tx.send((i, frame)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(tx);

        let mut pending = BTreeMap::new();
        let mut expected = 0u32;
        let tty = std::io::stderr().is_terminal();
        let fail = |message: String| {
            stop.store(true, Ordering::Relaxed);
            Err(message)
        };
        for (i, frame) in rx {
            match frame {
                Ok(pixels) => {
                    pending.insert(i, pixels);
                }
                Err(err) => return fail(reel_error(err)),
            }
            while let Some(pixels) = pending.remove(&expected) {
                if let Err(e) = stdin.write_all(&pixels) {
                    return fail(format!("ffmpeg stopped accepting frames: {e}"));
                }
                expected += 1;
                written.store(expected, Ordering::Relaxed);
                if tty && (expected.is_multiple_of(10) || expected == total) {
                    let fps = expected as f64 / started.elapsed().as_secs_f64();
                    eprint!(
                        "\r  frame {expected}/{total}  {:>3}%  {fps:.0} fps ",
                        expected * 100 / total
                    );
                }
            }
        }
        if expected < total {
            return fail("Rendering stopped early.".into());
        }
        Ok(())
    });
    drop(stdin);
    let status = ffmpeg.wait().map_err(|e| e.to_string())?;
    eprintln!();
    result?;
    if !status.success() {
        return Err(format!("ffmpeg failed ({status})."));
    }
    let secs = started.elapsed().as_secs_f64();
    eprintln!(
        "Done in {secs:.2} s ({:.0} frames/s, {:.1}× real time): {}",
        total as f64 / secs,
        config.duration / secs,
        out.display()
    );
    Ok(())
}

struct VideoInfo {
    width: u32,
    height: u32,
    fps: f64,
}

fn probe(path: &str) -> Result<VideoInfo, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Couldn't run ffprobe ({e}). Install ffmpeg."))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.trim().split(',');
    let (Some(w), Some(h), Some(rate)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(format!("{path} doesn't look like a video."));
    };
    let fps = match rate.split_once('/') {
        Some((n, d)) => n.parse::<f64>().unwrap_or(30.0) / d.parse::<f64>().unwrap_or(1.0).max(1.0),
        None => rate.parse().unwrap_or(30.0),
    };
    Ok(VideoInfo {
        width: w.parse().map_err(|_| "bad width")?,
        height: h.parse().map_err(|_| "bad height")?,
        fps,
    })
}

/// Calls `each` with every frame's 8-bit luma, in order.
fn frames(
    path: &str,
    info: &VideoInfo,
    mut each: impl FnMut(usize, &[u8]) -> Result<(), String>,
) -> Result<usize, String> {
    let mut child = Command::new("ffmpeg")
        .args([
            "-v", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "gray", "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't run ffmpeg ({e})."))?;
    let mut reader = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut buf = vec![0u8; (info.width * info.height) as usize];
    let mut n = 0;
    loop {
        match reader.read_exact(&mut buf) {
            Ok(()) => {
                if let Err(e) = each(n, &buf) {
                    let _ = child.kill();
                    return Err(e);
                }
                n += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.to_string()),
        }
    }
    let _ = child.wait();
    Ok(n)
}

fn reveal(args: &Args) -> Result<(), String> {
    let path = args.input()?;
    let info = probe(path)?;
    let started = Instant::now();
    let mut reader = GrainReader::new(info.width, info.height);
    frames(path, &info, |f, luma| {
        reader.push_luma(luma, f as f64 / info.fps);
        Ok(())
    })?;
    let reading = reader.read().map_err(|e| e.to_string())?;
    let source = codec::unpack(&reading.payload)?;
    let fragment = codec::fragment_of_payload(&reading.payload).ok_or("Unknown source format.")?;
    eprintln!(
        "Recovered the source from {} of {} frames ({} packets, weakest bit {:.1}σ) in {:.2} s",
        reading.matched,
        reading.frames,
        reading.packets,
        reading.weakest_margin,
        started.elapsed().as_secs_f64()
    );
    let base = args.flag(&["base"]).unwrap_or(DEFAULT_BASE);
    println!("{}#{fragment}", base.trim_end_matches('#'));
    if let Some(out) = args.flag(&["o", "out"]) {
        std::fs::write(out, &source).map_err(|e| format!("Can't write {out}: {e}"))?;
        eprintln!("Saved the source to {out}");
    }
    if args.has("verify") {
        verify(path, &info, &source, fragment.len())?;
    }
    Ok(())
}

fn verify(path: &str, info: &VideoInfo, source: &str, bytes: usize) -> Result<(), String> {
    let mut verifier = Verifier::new(source, bytes, info.width, info.height).map_err(reel_error)?;
    let count = frames(path, info, |f, copy| {
        verifier.push(copy, f as f64 / info.fps).map_err(reel_error)
    })?;
    let v = verifier.verdict();
    let faint: Vec<_> = v.spans.iter().filter(|s| !s.edited).collect();
    let faint_note = if faint.is_empty() {
        String::new()
    } else {
        let worst = faint.iter().map(|s| s.peak).fold(0.0, f32::max);
        format!(
            " {} brief, faint difference{} look{} like compression (largest {worst:.0} levels).",
            faint.len(),
            if faint.len() == 1 { "" } else { "s" },
            if faint.len() == 1 { "s" } else { "" }
        )
    };
    if v.authentic() {
        println!(
            "Verified: all {count} frames are what the source draws (typical difference {:.1} levels).{faint_note}",
            v.noise
        );
    } else {
        let edited: usize = v.edits().map(|s| s.last_frame + 1 - s.first_frame).sum();
        println!("Edited: {edited} of {count} frames are not what the source draws:");
        for s in v.edits() {
            let pct = |v: f32| (v * 100.0).round();
            println!(
                "  {:.2}–{:.2} s · region x {}–{}%, y {}–{}% · up to {:.0} levels off",
                s.first_frame as f64 / info.fps,
                (s.last_frame + 1) as f64 / info.fps,
                pct(s.region[0]),
                pct(s.region[2]),
                pct(s.region[1]),
                pct(s.region[3]),
                s.peak
            );
        }
        if !faint_note.is_empty() {
            println!("  Also:{faint_note}");
        }
    }
    Ok(())
}

fn frame(args: &Args) -> Result<(), String> {
    let (source, bytes) = load(args.input()?)?;
    let mut reel = Reel::new(&source, bytes).map_err(reel_error)?;
    let at: f64 = args
        .flag(&["at", "t"])
        .unwrap_or("0")
        .parse()
        .map_err(|_| "--at needs a number of seconds")?;
    reel.render(at).map_err(reel_error)?;
    let out = args.flag(&["o", "out"]).unwrap_or("frame.png");
    std::fs::write(out, reel.png()?).map_err(|e| format!("Can't write {out}: {e}"))?;
    eprintln!("Wrote {out} (t = {at} s)");
    Ok(())
}

fn link(args: &Args) -> Result<(), String> {
    let path = args.input()?;
    let source = std::fs::read_to_string(path).map_err(|e| format!("Can't read {path}: {e}"))?;
    Reel::new(&source, 0).map_err(reel_error)?;
    let base = args.flag(&["base"]).unwrap_or(DEFAULT_BASE);
    let fragment = codec::encode(&source);
    println!("{}#{fragment}", base.trim_end_matches('#'));
    eprintln!(
        "{} bytes of source → {} characters in the link",
        source.len(),
        fragment.len()
    );
    Ok(())
}

fn source(args: &Args) -> Result<(), String> {
    print!("{}", codec::decode(args.input()?)?);
    Ok(())
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match args.positional.first().map(String::as_str) {
        Some("render") => render(&args),
        Some("frame") => frame(&args),
        Some("reveal") => reveal(&args),
        Some("link") => link(&args),
        Some("source") => source(&args),
        _ => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
