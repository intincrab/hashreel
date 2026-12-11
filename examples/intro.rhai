// Everything you see is drawn by this script. It runs once per
// frame with t = seconds, and the script itself lives in the link.
video(1080, 1080, 30, 7);
background("#0e0d0c");

let out = 1 - seg(t, 6.3, 0.6, "in");
let words = ["this", "video", "is", "a", "link."];

font(150, "sans", 800);
for (word, i) in words {
    let start = 0.3 + i * 0.28;
    alpha(seg(t, start, 0.3) * out);
    fill(if i == 4 { "#ff5b1f" } else { "#ece6dc" });
    text(word, 110, 300 + i * 150 + (1 - seg(t, start, 0.7, "back")) * 80);
}

alpha(seg(t, 2.2, 0.4) * out);
fill("#8a8378");
font(34, "mono");
text(`${int(bytes * seg(t, 2.4, 2))} bytes · no file · no server`, 114, h - 110);

alpha(out);
fill("#ff5b1f");
rect(0, h - 12, w * p, 12);
