#!/usr/bin/env bash
# Torture test for source grain: render each example, mangle copies the way
# platforms and people do, and check whether `hashreel reveal` still recovers
# the exact source. Usage: scripts/ladder.sh [out-dir] [example ...]
set -u
cd "$(dirname "$0")/.."
BIN=./target/release/hashreel
OUT=${1:-/tmp/hashreel-ladder}; shift || true
EXAMPLES=${*:-intro orbits chart terminal ripple}
STRENGTH=${GRAIN:-3}
mkdir -p "$OUT"

variant() { # name, ffmpeg args...
  local name=$1; shift
  ffmpeg -v error -y -i "$OUT/$ex.mp4" "$@" "$OUT/$ex.$name" 2>/dev/null
}

printf '%-9s' example
for v in master crf23 crf28 crf32 720p 480p vp9 24fps first3s veryfast; do printf '%-10s' "$v"; done; echo
for ex in $EXAMPLES; do
  $BIN render "examples/$ex.rhai" -o "$OUT/$ex.mp4" --grain "$STRENGTH" 2>/dev/null
  variant crf23.mp4    -c:v libx264 -crf 23 -pix_fmt yuv420p
  variant crf28.mp4    -c:v libx264 -crf 28 -pix_fmt yuv420p
  variant crf32.mp4    -c:v libx264 -crf 32 -pix_fmt yuv420p
  variant 720p.mp4     -vf scale=-2:720 -c:v libx264 -crf 23 -pix_fmt yuv420p
  variant 480p.mp4     -vf scale=-2:480 -c:v libx264 -crf 26 -pix_fmt yuv420p
  variant vp9.webm     -c:v libvpx-vp9 -crf 36 -b:v 0 -deadline realtime -cpu-used 8
  variant 24fps.mp4    -vf fps=24 -c:v libx264 -crf 23 -pix_fmt yuv420p
  variant first3s.mp4  -t 3 -c:v libx264 -crf 23 -pix_fmt yuv420p
  variant veryfast.mp4 -vf scale=-2:720 -c:v libx264 -preset veryfast -crf 28 -pix_fmt yuv420p
  printf '%-9s' "$ex"
  for f in mp4 crf23.mp4 crf28.mp4 crf32.mp4 720p.mp4 480p.mp4 vp9.webm 24fps.mp4 first3s.mp4 veryfast.mp4; do
    log=$($BIN reveal "$OUT/$ex.$f" 2>&1 >/dev/null | tail -1)
    if [[ $log == Recovered* ]]; then
      m=$(sed -E 's/.*weakest bit ([0-9.]+)σ.*/\1/' <<<"$log")
      printf '%-10s' "ok ${m}σ"
    elif [[ $log == *"Found "* ]]; then
      printf '%-10s' "$(sed -E 's/Found ([0-9]+) of ([0-9]+).*/\1\/\2/; s/^error: //' <<<"${log#error: }")"
    else
      printf '%-10s' "FAIL"
    fi
  done
  echo
done
