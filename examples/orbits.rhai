// 300 particles on noisy orbits. It loops perfectly:
// every angle comes from p, which runs 0 → 1.
video(1080, 1080, 30, 8);
background("#07080c");
translate(w / 2, h / 2);
blend("add");

for i in 0..300 {
    let radius = 80 + rnd(i, 1) * 380;
    let turns = 1 + int(rnd(i, 2) * 3);
    let phase = rnd(i, 3) * TAU;
    let hue = 190 + rnd(i, 4) * 170;
    for k in 0..5 {
        let a = phase + (p - k * 0.006) * TAU * turns;
        let r = radius + (noise(cos(a) * 1.5 + i, sin(a) * 1.5) - 0.5) * 70;
        fill(hsl(hue, 85, 62, 0.8 - k * 0.15));
        circle(cos(a) * r, sin(a) * r * 0.62, 5 - k * 0.8);
    }
}
