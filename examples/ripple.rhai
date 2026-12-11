// A field of dots, rippling outward. It loops: the wave
// travels two whole cycles while p runs 0 → 1.
video(1080, 1080, 30, 6);
background("#0e0d0c");

let n = 36;
let cell = w / n;
for y in 0..n {
    for x in 0..n {
        let d = hypot(x - n / 2 + 0.5, y - n / 2 + 0.5);
        let wave = sin(d * 0.55 - p * TAU * 2);
        fill(hsl(20 + wave * 18, 95, map(wave, -1, 1, 18, 62)));
        circle((x + 0.5) * cell, (y + 0.5) * cell, map(wave, -1, 1, 1.5, cell * 0.42));
    }
}
