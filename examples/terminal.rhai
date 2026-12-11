// A terminal session, typed out.
// Each line: [prompt, text, when it starts].
video(1280, 720, 30, 7);
background("#101114");

let lines = [
    ["$ ", "cargo install hashreel", 0.4],
    ["", "hashreel: the whole video lives in the link.", 2.1],
    ["$ ", "hashreel render \"$LINK\" -o reel.mp4", 2.9],
    ["", `Done: ${bytes} characters of link → 1280×720 video`, 4.6],
    ["$ ", "", 5.2],
];

fill("#1b1d22");
rect(40, 40, w - 80, h - 80, 14);
for (c, i) in ["#ff5f57", "#febc2e", "#28c840"] {
    fill(c);
    circle(78 + i * 28, 74, 8);
}

font(28, "mono");
let end_x = -1;
let end_y = 0;
for (line, i) in lines {
    if t < line[2] { continue; }
    let typed = max(0, int((t - line[2] - 0.3) * 16));
    let shown = if line[0] == "" { line[1] } else { line[1].sub_string(0, typed) };
    let y = 150 + i * 50;
    fill("#ff5b1f");
    text(line[0], 80, y);
    fill(if line[0] == "" { "#8a8f98" } else { "#ece6dc" });
    let x = 80 + text_width(line[0]);
    text(shown, x, y);
    end_x = x + text_width(shown);
    end_y = y;
}
if end_x >= 0 && int(t * 2.5) % 2 == 0 {
    fill("#ece6dc");
    rect(end_x + 4, end_y - 24, 15, 30);
}
