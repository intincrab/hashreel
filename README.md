<div align="center">

<a href="https://hashreel.vercel.app"><img src="docs/intro.gif" width="220" alt="The intro reel: this video is a link, typed out word by word"></a>

<h1>hashreel</h1>

<p><b>Videos that live in their link, and links that live in their video.</b></p>

<p>
<a href="https://hashreel.vercel.app"><b>Open hashreel</b></a>
&nbsp;&nbsp;&nbsp;
<a href="https://hashreel.vercel.app/how.html">How it works</a>
&nbsp;&nbsp;&nbsp;
<a href="#examples">Examples</a>
&nbsp;&nbsp;&nbsp;
<a href="#command-line">Command line</a>
</p>

</div>

<br>

A hashreel is a few lines of script that draw one frame as a function of
time. The script is compressed into the part of the link after `#`, which
browsers never send to a server, so **the link is the video**: no upload, no
file, no account. Open it and a Rust renderer compiled to WebAssembly plays it
in your browser.

Download it as an MP4 and every frame carries the script as faint grain. Drop
any copy back in, even re-encoded, shrunk or re-timed, and the exact, editable
code comes back out. hashreel then draws every frame again and compares, so it
can tell you the footage is untouched, or show where and when it was edited.

```text
  ┌────────┐  compress   ┌────────┐   your browser draws it   ┌────────┐
  │ script │ ──────────▶ │  link  │ ────────────────────────▶ │ frames │
  └────────┘             └────────┘                           └────────┘
      ▲                                                            │
      │                                                            │ Download MP4
      │ read the grain,                                            ▼
      │ check every frame   ┌──────────┐   re-encoded,   ┌───────────────────┐
      └──────────────────── │ copy.mp4 │ ◀── resized ─── │  script in grain  │
                            └──────────┘                 └───────────────────┘
```

<br>

## Examples

Each one is the whole video. Click to watch, then change the script.

| <a href="https://hashreel.vercel.app/#1VVLLjqMwELzzFSVnDzDLEgOZBGmU4x72G1YrDQGTWMPYke0kG0X5rr3vl023QfNAwmq6q7uq2iyX-HlW7hoO2uxxtSd4paA9etdeDHZXUMXDd04fQ4FfAe5kPKzpFI7KJcslBte-Klx0OCBgS_2dNb3P0ZqemtXcCx28GgeM-qw8tImlUZuXIjnrXtm0lI3MMZ01vZvsKdm13cve2ZPpU7GQSvayE5RORhVgT8xW4gcx7tOQY13UOWSxziG0YRijLtb1nnC_BfsQVItsHEyfLR9Rh_hDkwdrQlo-Er_wrWFEIyXNGqxDysNy6IzlT4NvCehhIh9ax4JkUeM7NB4oqpqnWG_H46FNZ5kRyELrjEDkIptAgx7HVA_Uut1ihRvEYhged-UgcIcavYop1al131Fq7grqb5h1lWXcnJzpyQRF6acFvTNvyB2vVmQsoWF_9yT5orIqKkauPjRGfWLRtE29aURcCa2qXtGsV2ssZ6KY5283TYXdNdA9P-B9HgGrLLtjKvz_B2PZs5pDrxz9h89sg5AHUk1--K4nWV80zHuhhFNdSOWMJ8UXYjzSjIpqbw"><img src="web/public/examples/intro.jpg" height="112" alt="This video is a link"></a> | <a href="https://hashreel.vercel.app/#1VZJNTsMwFIT3OcUINkkJidPSNlCxYMkeDuAmbmPVtSPbaVWhbjkAR-QkPKfpD5FsS37fZObZznNMGEPLrZeVEg5GQxvpDjB2Kb3L8O6hjGkdWmFXovLq8BLlOcRO2AO4XiuBymxJubJmizbFvpFVA9tpB4bf7x8UWbSTtTBxwUqW4jRPaJTJIlryarO2ptN1fHfP5lSr7mjbW66d4l7Ee-QYp2jCEnglAsrrOmDRylhISA2WZaGRrwj0KeFheS07h1eUDA-wJJLknWCESckWF8x3VgeqIEhqHw_guAeTK9c23Anihvok1D_ePq9A04Vy8Xzj9hSgYj64haibIep0CHoWc5KeHB4Qt3gkcEQcY7PBh-Y-6eKfzIZApz5JF-5NxJVxMe-NyYV6SuGkvuwk9G8WlhHOufpsUqm4cTQ6QfcyTTGjM2dZeYlSTJPkylfS0mu5etkbF9vzQT-9qMtBe4yO0R8"><img src="web/public/examples/orbits.jpg" height="112" alt="Orbits"></a> | <a href="https://hashreel.vercel.app/#1bVNNr5pAFN3zK254m0F5yKCgxrhomnTXVZt2YVwMMsgEHAyM1eTF_94zAz5rUhMHzv0-5w6zGX2hQyU6Q6YShvKLaoqelOllU0b0tRL6KOGSVAgjvNmMhC4cbpSubSb8PV2VqZAUeX9UIVvG10kcEo9XOOf4Z8HGy8WhPnbtRRfMfyvnspSZD7PXSONq05Z2O_97q_2QFsk-pJ3_8yIB0pUDv2UBME8HT3UBWC73oUf__Hb-t07BseYu6ocwANliABdXeb3fj01Ne0bPeOOVbUcFKT2M8TE6TuLG8BZSseP7YEN3l9TI0sCZxMizOBe9BF6tRtyfhQbmaTIajsIWm2dj-BWAuaB355oQs12jRmoWwMaDgGYvtgnxKLZCieZcCdbLIzMhQdQ4ygLYS9U0UJQLvuJO0bLVhmWLkPxe6B6cV7HNN_JmmP9L9cq0XY8VKqxNyhoBlhTWtRzbqKNm_kFqI7uhXoeBQlLBUyOnuiVUg89jpCilKSkMHEc8Rb2IYwa7dlvlkZBXyLCSWppW6YEfHmkW46yfoTdEOr2HqgziTa1oY7VBDz4iJ4Mqh9LbrVviB-GmlWnOS5_uJBusyppGqeg-pnbyYNgtHHb5jgnxeg3dM3tUt5rOraanVrf2UjlNPxv7b1mepenhwdSJXexi3LwbhsbkM0rGDlMkv1AY9eNR8qJfHC2C1x7PHX_2GD4oR3pCJ6UZNK-D4D9tLTEcyQLpd-8pnmM_3AAbF7orjA8Nrr8"><img src="web/public/examples/chart.jpg" height="112" alt="Bar chart"></a> | <a href="https://hashreel.vercel.app/#1bVRdbtpAEH7nFKMljezGGK9jJ05SKlVqH6pWvQBBiVmv8SrGi7xLAEW89gB96YF6k56kM2sTaFUkm_2Z-b5vvhkYj-EDWNkuVZPXYKQxSjcB2N1KFqDXNhyMx_ApFxXUqpG3MF21ermyGCG3-N5UsgFlwdi8tWYWDp5VIbXH4ywK4DrG1yUt_LvBPBdPi1avm8JjQx5xzhOGx4NaWgdtYALTAeBnys6ABcBE3i40qAax6xqq3FStlDXeRGEyC_pQCjxc3YKtJErStQSnA4GfEVg17gJZnkKMj0P-mt4xHQCglU0hW7hnZ18_f_tyz2CkgS7C5SpxmTenxI8fNVly9jLfWWn2IKq8zQWaaUCXjg5-f_8BZMavn2hGJ-oxgCS8-kcBPmkY4-EMLSlVXZNJc17EMZnUSmG9BI2kZwMjIHer_psnGFHqFjwRgPKp2ikblmVaptcEPSzlXMTSLeNMZEnEZvDi2B2RwHTaCNWKWnrXGVyAgrcQZ9i4JIAM7_coSjfWozO21I0mVdQ59Othi50b8eN-h_uol0SdPajqutwxqxIsvHNH0xjlgEB41azlHexdAIF1QziBZb71sFCFAjyLVR-yRjgJlz5K5Vd-XwSlmUpvGkxTZRcZzWAyQYuRxe35DPYgayOPB6FZzx-MbVWzICZH7MP-iEk18TTqrUmju6N_zus5L1kvgX4YXk8cuA7t_JPw_6hiwyzPypuMHXWxoRTyqhB4dFIZOZ2RCOJ42KjCVgemU3JnQADbI_OhTdu_c13gSQhVuaNuo8gu5T22Es7PnfeWhiJMfXgDMWmPTqfoVXAP50a2w7gAnKIOfgQxrnlKfwturP4A"><img src="web/public/examples/terminal.jpg" height="112" alt="Terminal"></a> | <a href="https://hashreel.vercel.app/#1ZVBLTsMwEN37FE9l45Y0cVJaFSoWXbKHA4TYaSyMHcVu0wh1ywE4IidhnAqplJE8mnme9-aTZdii1spIuBrSBZ-g021rtN3B7UNfdjLFU4BxrvUPCI1CXx4UyzKEjgLjEXqHvnFGoRoqozwlmpIW3d56CHx_fiFP2UFL5Xgu1iLB2S_oraYb9lpWb7vO7a3kkxuhhBTVhGBmVIDFIxarzRhXyhhKe2SwG1a7DgO0hUhTiw8Gsogdr7BokS2J2gytC_yIOelmKHBLhcuEZP4A1PuSGPclrteWS8xiwZLqWwqfty_ki4v6WhvDG294IUhrZM6QrxPcU5v3suURSjDP6QbJ-LEqptMLgUp3dENOM55HIXpcOwEfrpH_cnGX8UhxyrviV_fETuwH"><img src="web/public/examples/ripple.jpg" height="112" alt="Ripple"></a> |
|:-:|:-:|:-:|:-:|:-:|
| **This video is a link**<br><sub>579 characters</sub> | **Orbits**<br><sub>476 characters</sub> | **Bar chart**<br><sub>756 characters</sub> | **Terminal**<br><sub>849 characters</sub> | **Ripple**<br><sub>397 characters</sub> |

<br>

<img src="docs/editor.png" alt="The editor: the reel playing on the left, its script on the right, the reel drawn in characters below">

## Writing a reel

Type in the editor and the reel redraws as you go. The address bar always
holds the current reel, so **Copy link** is the whole save-and-share story.
Space plays and pauses, the arrow keys step a frame, and **Download MP4**
renders it in the browser.

The first line says how big, how fast and how long. Then draw:

```rust
video(1080, 1080, 30, 4);   // width, height, fps, seconds
background("#0e0d0c");
fill("#ff5b1f");
circle(w / 2, h / 2, 200);
```

The script runs once per frame, top to bottom, with `t` (seconds) in scope.
Anything that uses `t` moves:

```rust
video(1080, 1080, 30, 4);
background("#0e0d0c");
fill("#ff5b1f");
circle(w / 2 + 300 * sin(t * TAU / 4), h / 2, 120);
```

`p` runs from 0 to 1 over the whole reel, which makes loops easy. Use it with
ordinary Rust-like code:

```rust
video(1080, 1080, 30, 4);
background("#0e0d0c");
for i in 0..12 {
    let a = i / 12.0 * TAU + p * TAU;
    fill(hsl(i * 30, 90, 60));
    circle(w / 2 + 320 * cos(a), h / 2 + 320 * sin(a), 40);
}
```

`seg(t, start, duration, ease)` turns a stretch of time into 0 → 1, for
anything that should happen once:

```rust
video(1920, 1080, 30, 4);
background("#f2eee6");
font(180, "serif");
fill("#16130f");
let k = seg(t, 0.5, 1.2, "back");    // from 0.5 s, overshooting a little
text("hello", 160, 560 + (1 - k) * 200);
```

Randomness is seeded, so every frame (and every machine) agrees. `rnd(i)` is
the same number every time you ask for it:

```rust
video(1080, 1080, 30, 6);
background("#0e0d0c");
for i in 0..400 {
    let speed = 0.05 + 0.1 * rnd(i, 2);
    let y = fract(rnd(i, 1) + t * speed) * h;      // fall, and wrap around
    fill(hsl(190 + 70 * rnd(i, 3), 80, 65, 0.8));
    circle(rnd(i) * w, y, 3 + 6 * noise(i, t));
}
```

The [examples](examples/) have more: a bar chart, a terminal session typed
out, orbits, a ripple field, and the intro above, which is 579 characters of
link.

Scripts are [Rhai](https://rhai.rs): sandboxed, no network, no files, no DOM.
Each frame is capped at 30 million steps, so `loop {}` stops with an error
instead of freezing the tab. Mistakes show the line and keep the last good
frame on screen.

## Checking a video


Press **Check a video** (or drop a file anywhere on the page). hashreel
decodes the video, reads the script back out of the grain, then re-renders
every frame from it and compares them with what's in the file.

![Reveal on a forged copy: the code comes back, and the one changed bar is highlighted](docs/reveal.png)

That's a bar chart where someone re-rendered the second half with Wednesday's
35 changed to 38 and spliced it in. The code came back from the grain, and
the check flagged exactly that bar and its label, from 3.00 s to 6.00 s.
**Open this script** puts the recovered script straight into the editor.

From the command line:

```bash
hashreel reveal copy.mp4                       # prints the link
hashreel reveal copy.mp4 -o recovered.rhai     # and saves the script
hashreel reveal copy.mp4 --verify              # and checks every frame
```

<img src="docs/reveal.png" alt="Checking a forged copy: the code comes back, and the one changed bar is marked">

<details>
<summary><b>How well it holds up</b>: the exact script came back from 47 of 50 mangled copies</summary>

<br>

Measured, not hoped for: each example was rendered once, then mangled nine
ways with ffmpeg ([`scripts/ladder.sh`](scripts/ladder.sh)). ✓ means the
exact script came back (CRC-checked). The number is the weakest packet's
signal-to-noise ratio.

| | master | CRF 23 | CRF 28 | CRF 32 | 720p | 480p | VP9 | 24 fps | first 3 s | veryfast |
|---|---|---|---|---|---|---|---|---|---|---|
| intro | ✓ 3.8 | ✓ 3.7 | ✓ 3.5 | ✓ 2.8 | ✓ 3.6 | ✓ 2.9 | ✓ 3.5 | ✓ 3.7 | ✓ 3.6 | ✓ 1.9 |
| orbits | ✓ 3.4 | ✓ 3.3 | ✓ 3.2 | ✓ 2.9 | ✓ 3.2 | ✓ 2.8 | ✓ 3.2 | ✓ 3.3 | ✓ 3.2 | ✓ 2.5 |
| chart | ✓ 5.0 | ✓ 5.0 | ✓ 4.6 | ✓ 3.6 | ✓ 4.8 | ✓ 3.6 | ✓ 4.4 | ✓ 4.9 | ✓ 4.6 | ✓ 2.0 |
| terminal | ✓ 5.3 | ✓ 5.1 | ✓ 4.3 | ✓ 2.2 | ✓ 5.1 | ✓ 3.9 | ✓ 4.2 | ✓ 5.2 | ✓ 5.1 | ✓ 2.6 |
| ripple | ✓ 3.3 | ✓ 2.8 | ✓ 2.2 | ✗ | ✓ 1.8 | ✓ 2.4 | ✓ 3.0 | ✗ | ✓ 1.3 | ✗ |

That's 47 of 50. ("veryfast" is 720p at CRF 28 with x264's veryfast preset,
close to what upload sites do.) On the check:

- Every recovered copy of intro, orbits, chart and ripple verifies as
  untouched.
- Planted edits were found and located: a red box (2.00–3.53 s,
  x 67–89 %), a small dark patch on a 720p copy (4.00–6.00 s, x 9–14 %,
  y 28–33 %), and the spliced re-render above.
- There's one false alarm: terminal at CRF 32. The encoder puts halos
  around the small coloured window buttons for its first second.

</details>

<details>
<summary><b>What it can't do yet</b></summary>

<br>

- **It costs bitrate.** A pattern that changes every frame is new
  information to the encoder. Simple motion graphics grow from about
  40–120 KB to 3–5 MB at CRF 18; busy ones grow about 1.7×. Holding each
  pattern for two frames saved only about 40%. This is the main open problem.
  `render --clean` exports without grain.
- **Busy, fast content is hardest.** `ripple`, a full frame of pulsing
  dots, fails under the heaviest settings.
- **No geometry changes.** Cropping, rotation, letterboxing and screen
  recordings aren't handled; the reader assumes the full frame.
- **The check's thresholds were tuned on these five reels.** On very
  different content, treat the verdict as strong evidence, not proof.
- **It isn't invisible.** On large flat areas the grain shows as a faint
  mottle if you look for it.
- **Size limit.** It carries about 2 KB of compressed script. Past that,
  the CLI refuses and the web export saves a plain file.

</details>

## Command line

Needs [ffmpeg](https://ffmpeg.org) on your PATH for video in and out.

```bash
cargo build --release -p hashreel
./target/release/hashreel render examples/orbits.rhai -o orbits.mp4      # file or link
./target/release/hashreel render "https://hashreel.vercel.app/#1VZJ…" -o reel.mp4 --crf 18 -j 8
./target/release/hashreel frame  examples/chart.rhai --at 2.5 -o chart.png
./target/release/hashreel link   examples/intro.rhai                     # prints a link
./target/release/hashreel source "https://hashreel.vercel.app/#1VZJ…"          # prints the script
./target/release/hashreel reveal copy.mp4 --verify -o recovered.rhai
```

`render` takes `--grain N` (strength in 8-bit levels, default 3) or
`--clean`. Frames render in parallel; the intro renders 13× faster than real
time on a laptop.

## Run it locally

```bash
cd crates/wasm && wasm-pack build --release --target web --out-dir ../../web/src/wasm --out-name hashreel
cd ../../web && npm install && npm run dev        # http://localhost:5480
```

It runs in recent Chrome, Edge, Firefox and Safari; export needs WebCodecs.
This is an experiment, and issues and pull requests are welcome.

## Reference

<details>
<summary><b>Everything a script can call</b></summary>

<br>

In scope every frame: `t` (seconds), `p` (0 → 1 over the reel), `frame`, `w`,
`h`, `fps`, `duration`, `bytes` (length of the link), `PI`, `TAU`.

| | |
|---|---|
| Setup | `video(width, height, fps, seconds)` first, then `background(color)` |
| Style | `fill(c)` `no_fill()` `stroke(c, width)` `no_stroke()` `alpha(a)` `blend("add" \| "multiply" \| "screen" …)` |
| Shapes | `rect(x, y, w, h, radius?)` `circle(x, y, r)` `ellipse(x, y, rx, ry)` `line(x1, y1, x2, y2)` `arc(x, y, r, from, to)` `poly([[x, y], …])` `path([…])` |
| Text | `font(size, "sans" \| "serif" \| "mono", weight?)` `align("left" \| "center" \| "right")` `text(value, x, y)` `text_width(value)` |
| Transform | `push()` `pop()` `translate(x, y)` `rotate(radians)` `scale(s)` `scale(sx, sy)` |
| Colour | `"#rgb"` `"#rrggbb"` `"#rrggbbaa"` `hsl(h, s, l, a?)` `rgb(r, g, b, a?)` `mix(a, b, k)` `fade(c, a)` |
| Timing | `seg(t, start, dur, ease?)` → 0..1 · `keys(t, [[time, value], …], ease?)` · `ease(name, k)` with linear, in, out, inOut, sine, expo, back, elastic, bounce |
| Maths | `lerp` `clamp` `map(v, a, b, c, d)` `smooth(a, b, v)` `fract` `rnd(i, salt?)` `noise(x, y?)` `int` plus `sin cos tan sqrt abs floor ceil round pow atan2 hypot min max` |

Sizes go up to 3840 px, frame rates to 120, durations to 10 minutes.

</details>

## How it works

The [How it works page](https://hashreel.vercel.app/how.html) walks one reel
through the whole system, with diagrams.

<a href="https://hashreel.vercel.app/how.html"><img src="docs/how.png" alt="The How it works page: a frame's grain spelling out one packet of the link"></a>

<details>
<summary><b>The details</b>: link format, grain, reading it back, the check</summary>

<br>

```
crates/core   Rhai engine, tiny-skia canvas, embedded fonts, link codec, grain, proof
crates/wasm   wasm-bindgen wrapper for the web workers
crates/cli    the `hashreel` command
web/          Vite app: editor, player, export and reveal (WebCodecs via mediabunny)
examples/     the reels the site ships with
scripts/      ladder.sh, the re-encoding torture test
```

**The link** is `#1` plus base64url (no padding) of raw DEFLATE of the
script. The `1` is the format version. Links decode to at most 256 KB of
script.

**Same pixels everywhere.** Drawing is tiny-skia, and text comes from fonts
embedded in the binary (Inter, JetBrains Mono, Instrument Serif), so the
browser and the CLI produce the same frame. Frames are pure functions of `t`:
the CLI renders them in parallel and the player can seek anywhere.

**The grain.**
- The script is packed and split into 16-byte packets, each with its index,
  count, length and a CRC-32, and protected by a rate-½ convolutional code
  (K = 7).
- A packet's 192 coded bits are spread over a 96-cell grid by a keyed
  pseudo-random pattern, as a smooth field of about ±3 levels. The grid is
  sized along the short side, so it scales with the picture. Textured areas
  get up to 2.5× more, since texture hides it.
- Each frame carries one packet. Packets cycle with a prime period, so
  frame-rate conversion doesn't keep dropping the same one.

**Reading it back.**
- Each cell is matched-filtered. The reader removes the mean over time and a
  spatial high-pass, and weights each cell by how quiet it is over time, so
  moving content counts for less.
- It searches for the frame rate, packet count and phase that make the whole
  sequence agree. No single frame has to be readable.
- Soft bits are summed per packet and decoded with soft-decision Viterbi,
  then the CRC.

**The check.**
- Every frame is re-rendered at the copy's size.
- Encoders convert RGB to luma differently (BT.601, BT.709, limited or full
  range), so the copy's luma is fitted from the rendered R, G and B per
  frame. The fit is robust, so an edit can't skew it.
- The low-passed difference is judged per block against honest blocks of
  similar texture and motion.
- A re-timed copy is compared against whichever neighbouring source frame it
  shows.
- A span counts as an edit if it's far over threshold, or clearly over it for
  three or more frames. Brief, faint ones are reported as compression.

```bash
cargo test --workspace          # unit tests: codec, grain, Viterbi, proof, renderer
scripts/ladder.sh               # render, mangle with ffmpeg, reveal; prints the table above
```

</details>

<details>
<summary><b>Libraries and tools used</b></summary>

<br>

- [Rhai](https://rhai.rs): the scripting language
- [tiny-skia](https://github.com/linebender/tiny-skia): 2D rendering
- [ab_glyph](https://github.com/alexheretic/ab-glyph): font outlines
- [miniz_oxide](https://github.com/Frommi/miniz_oxide): DEFLATE
- [wasm-bindgen](https://github.com/rustwasm/wasm-bindgen) and [wasm-pack](https://github.com/rustwasm/wasm-pack)
- [Mediabunny](https://mediabunny.dev): MP4/WebM in and out of WebCodecs
- [CodeMirror](https://codemirror.net): the editor
- [Vite](https://vite.dev)
- Fonts: [Inter](https://rsms.me/inter/), [JetBrains Mono](https://www.jetbrains.com/lp/mono/), [Instrument Serif](https://github.com/Instrument/instrument-serif)

</details>

## Inspiration

- [fframes](https://github.com/dmtrKovalenko/fframes): video as a pure
  function of the frame number, rendered in Rust without a browser in the
  loop. hashreel started from that idea.
- [Hydra](https://github.com/hydra-synth/hydra): live-coded visuals, shared
  as code in a link.
- [tixy.land](https://tixy.land) and [Dwitter](https://www.dwitter.net): how
  much fits in very little code.
- Digital watermarking, in particular the spread-spectrum idea that a weak
  signal spread over many pixels and frames survives what a strong local one
  doesn't.

#### Related projects

- [twigl](https://twigl.app) and [Shadertoy](https://www.shadertoy.com):
  shader sketches in the browser
- [Motion Canvas](https://motioncanvas.io) and
  [Remotion](https://www.remotion.dev): code-driven video, with projects
  rather than links

## Licence

Code is MIT (see [LICENSE](LICENSE)). The fonts in `crates/core/fonts/` are
under the SIL Open Font License, with their licence files beside them.
