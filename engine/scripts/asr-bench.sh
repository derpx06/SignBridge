#!/usr/bin/env bash
# Word error rate and speed of each speech model on clean and noisy speech, as a Markdown table.
# usage: scripts/asr-bench.sh OUT.md EVAL_DIR MODELS_DIR:ASR_NAME [MODELS_DIR:ASR_NAME ...]
# EVAL_DIR holds sets of WAV + TXT pairs (scripts/fetch-eval.py): librispeech-test-clean, noisy-<scene>-<snr>db.
set -euo pipefail
out=$1; eval_dir=$2; shift 2
engine="$(dirname "$0")/../target/release/voicio-engine"
sets=$(cd "$eval_dir" && ls -d librispeech-test-clean noisy-*db 2>/dev/null)
{
  printf '| Set |'; for m in "$@"; do printf ' %s |' "${m#*:}"; done; echo
  printf '|---|'; for _ in "$@"; do printf -- '---|'; done; echo
  for s in $sets; do
    printf '| %s |' "$s"
    for m in "$@"; do
      # the Quality pack needs more than the worker's default 1 GB budget; the bench measures, it does not budget
      line=$("$engine" --models "${m%%:*}" --asr "${m#*:}" --memory-budget "${BUDGET_MB:-4096}" --no-cleanup --no-diarize --eval "$eval_dir/$s" 2>&1 | grep -E '^(TOTAL|Error)' || echo "Error: no result")
      if [[ $line == Error* ]]; then printf ' %s |' "${line#Error: }"; continue; fi
      wer=$(sed -E 's/^TOTAL ([0-9.]+)% WER.*/\1/' <<<"$line"); rtf=$(sed -E 's/.*RTF ([0-9.]+).*/\1/' <<<"$line")
      printf ' %s %% (RTF %s) |' "$wer" "$rtf"
    done
    echo
  done
} | tee "$out"
