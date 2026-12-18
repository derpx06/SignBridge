#!/usr/bin/env bash
# Scores speech recognition on every real-noise condition made by fetch-noisy-eval.py, with and without the denoiser.
#   engine/scripts/eval-noisy.sh [label]      -> prints a table and appends it to engine/eval/results/<label>.txt
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=./target/release/voicio-engine
LABEL=${1:-run}
OUT=eval/results/$LABEL.txt
mkdir -p eval/results
{
  echo "# noisy speech WER ($LABEL, $(date +%F))"
  printf "%-16s %10s %10s\n" condition denoise-on denoise-off
  for dir in "$HOME"/.cache/voicio/eval/noisy-*; do
    name=$(basename "$dir")
    on=$($BIN --eval "$dir" --no-diarize 2>/dev/null | grep '^TOTAL' | awk '{print $2}')
    off=$($BIN --eval "$dir" --no-diarize --no-denoise 2>/dev/null | grep '^TOTAL' | awk '{print $2}')
    printf "%-16s %10s %10s\n" "${name#noisy-}" "$on" "$off"
  done
} | tee "$OUT"
