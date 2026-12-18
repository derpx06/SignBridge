# Speech accuracy and speed (desktop, on-device)

Measured 2026-12-18 with `engine/scripts/asr-bench.sh` on an Intel Core i5-13500H laptop (2 decode threads, no GPU),
speech only (no clean-up model, no diarization). Word error rate (WER, lower is better) against the reference text,
lower-cased without punctuation; RTF = decode time / audio length (0.03 means 1 s of speech decodes in 30 ms).

- `librispeech-test-clean`: 100 LibriSpeech test-clean utterances (774 s).
- `noisy-<scene>-<snr>db`: 40 utterances each, mixed with real recorded noise from the DEMAND corpus (cafeteria,
  living room, train station, traffic) at 10, 5 and 0 dB signal-to-noise (0 dB: the noise is as loud as the voice).

Lite = Parakeet TDT 110M (English); Quality = Parakeet TDT 0.6B v3 (25 European languages).

| Set | Lite: Parakeet 110M | Quality: Parakeet 0.6B v3 |
|---|---|---|
| librispeech-test-clean | 2.37 % (RTF 0.027) | 1.97 % (RTF 0.097) |
| noisy-cafe-0db | 13.79 % (RTF 0.029) | 9.35 % (RTF 0.101) |
| noisy-cafe-10db | 2.52 % (RTF 0.029) | 1.92 % (RTF 0.099) |
| noisy-cafe-5db | 4.44 % (RTF 0.030) | 2.52 % (RTF 0.100) |
| noisy-living-0db | 3.84 % (RTF 0.031) | 3.36 % (RTF 0.097) |
| noisy-living-10db | 2.28 % (RTF 0.029) | 1.56 % (RTF 0.098) |
| noisy-living-5db | 3.12 % (RTF 0.029) | 2.40 % (RTF 0.100) |
| noisy-station-0db | 6.71 % (RTF 0.027) | 5.16 % (RTF 0.095) |
| noisy-station-10db | 2.04 % (RTF 0.029) | 1.32 % (RTF 0.095) |
| noisy-station-5db | 2.76 % (RTF 0.029) | 2.76 % (RTF 0.096) |
| noisy-traffic-0db | 3.36 % (RTF 0.028) | 2.88 % (RTF 0.097) |
| noisy-traffic-10db | 2.40 % (RTF 0.028) | 1.80 % (RTF 0.096) |
| noisy-traffic-5db | 2.28 % (RTF 0.028) | 1.92 % (RTF 0.099) |

Averages: clean 2.37 % (Lite) and 1.97 % (Quality); the 12 noisy sets 4.13 % and 3.08 %.
A 5-second sentence decodes in about 0.14 s (Lite) or 0.5 s (Quality) after the key is released.

## What changed because of this benchmark
- Each utterance is decoded with 0.25 s of silence on both sides (`decode_pad` in `engine/src/lib.rs`, the same in
  the Android engine). Without it the 0.6B model returned nothing at all for one clean 14.5 s sentence (41 words lost)
  whose speech starts at the first sample. Before -> after: clean 2.91 -> 2.37 % (Lite), 3.99 -> 1.97 % (Quality);
  noisy average 4.13 -> 4.13 % (Lite), 3.34 -> 3.08 % (Quality).
- The noise filter (`engine/src/denoise.rs`, on by default) checked on this real noise, WER without -> with it
  (Lite / Quality): cafe 0 dB 15.59 -> 13.79 / 10.19 -> 9.35; station 0 dB 6.71 -> 6.71 / 6.00 -> 5.16; traffic 0 dB
  3.48 -> 3.36 / 3.12 -> 2.88; cafe 5 dB 4.68 -> 4.44 / 3.36 -> 2.52; living room 0 dB 4.20 -> 3.84 / 3.12 -> 3.36.
  Better in 8 of 10, equal in 1, slightly worse in 1: it stays on.
- Most remaining Quality "errors" on clean speech are British spellings (colour, neighbours) against American
  references, not misheard words.

Reproduce: `engine/scripts/fetch-eval.py` for the sets, then
`engine/scripts/asr-bench.sh OUT.md EVAL_DIR MODELS_DIR:ASR_NAME ...` (Quality needs `BUDGET_MB` above 1100, the default is 4096).
