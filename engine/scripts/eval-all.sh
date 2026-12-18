#!/usr/bin/env bash
# One command, every accuracy measurement, saved under engine/eval/results/<label>-*.txt so two runs can be diffed:
#   engine/scripts/eval-all.sh <label>          e.g. before-change / after-change
#   diff eval/results/before-change-summary.txt eval/results/after-change-summary.txt
# Needs the models (fetch-models.sh) and, for the speech parts, fetch-eval.py + fetch-noisy-eval.py. Never touches the app.
set -euo pipefail
cd "$(dirname "$0")/.."
LABEL=${1:?usage: eval-all.sh <label>}
BIN=./target/release/voicio-engine
R=eval/results
mkdir -p "$R"
# VOICIO_EVAL_DUMP: every case as category/input/got/want/exact/word-errors (tab separated, line breaks as \\n), for before/after tables
summary() { grep -A16 'what the user gets' | grep -E '^(category|[a-z-]+ +[0-9]|ALL|over-edited)' ; }
{
  echo "== rules only (no model): cargo test rules_baseline"
  cargo test --release --offline -p voicio-engine rules_baseline -- --nocapture 2>&1 | grep -E 'WER' || true
  echo; echo "== cleanup, eval/fluency.tsv"; VOICIO_EVAL_DUMP="$R/$LABEL-fluency.tsv" $BIN --eval-tsv eval/fluency.tsv 2>&1 | summary
  echo; echo "== cleanup, eval/reallife.tsv"; VOICIO_EVAL_DUMP="$R/$LABEL-reallife.tsv" $BIN --eval-tsv eval/reallife.tsv 2>&1 | summary
  echo; echo "== cleanup, eval/emails.tsv (semi-formal,auto,email)"; VOICIO_EVAL_DUMP="$R/$LABEL-emails.tsv" $BIN --eval-tsv eval/emails.tsv --control semi-formal,auto,email 2>&1 | summary
  echo; echo "== latency / memory (fluency run)"; $BIN --eval-tsv eval/fluency.tsv 2>&1 | grep -E '^rss after run|latency p50' | sed -E 's/.*(latency p50 [0-9]+ ms p95 [0-9]+ ms).*/\1/' | sort -u
  if [ -d "$HOME/.cache/voicio/eval/librispeech-test-clean" ]; then
    echo; echo "== speech, clean LibriSpeech"; $BIN --eval "$HOME/.cache/voicio/eval/librispeech-test-clean" --no-diarize 2>&1 | grep '^TOTAL'
  fi
} | tee "$R/$LABEL-summary.txt"
if ls "$HOME"/.cache/voicio/eval/noisy-* >/dev/null 2>&1; then bash scripts/eval-noisy.sh "$LABEL-noisy"; fi
