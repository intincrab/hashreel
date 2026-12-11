// A chart that builds itself. Change the data
// and the link changes with it.
video(1920, 1080, 30, 6);
background("#f3efe6");

let data = [["Mon", 42], ["Tue", 58], ["Wed", 35], ["Thu", 77],
            ["Fri", 91], ["Sat", 64], ["Sun", 49]];

let top = 0;
for d in data { top = max(top, d[1]); }
let left = 200;
let base = 880;
let span = 1520;
let gap = 36;
let bw = (span - gap * (data.len() - 1)) / (data.len() * 1.0);

alpha(seg(t, 0, 0.6));
fill("#1a1816");
font(64, "sans", 800);
text("Visitors this week", left, 170);

align("center");
for (d, i) in data {
    let k = seg(t, 0.5 + i * 0.15, 1.1, "back");
    let bh = d[1] / (top * 1.0) * 560 * k;
    let x = left + i * (bw + gap);
    alpha(1);
    fill(if d[1] == top { "#ff5b1f" } else { "#1a1816" });
    rect(x, base - bh, bw, bh, 6);
    font(34, "mono", 600);
    fill("#6b655c");
    text(d[0], x + bw / 2, base + 60);
    alpha(seg(t, 1.2 + i * 0.15, 0.4));
    fill("#1a1816");
    text(round(d[1] * min(1, k)), x + bw / 2, base - bh - 24);
}
alpha(1);
rect(left, base, span, 3);
