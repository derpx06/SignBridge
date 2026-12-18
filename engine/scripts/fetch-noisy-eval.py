# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["soundfile", "numpy"]
# ///
"""Dev tooling: real-life noisy speech for `voicio-engine --eval`.

    uv run engine/scripts/fetch-noisy-eval.py [clips]     (run fetch-eval.py first)

Mixes clean LibriSpeech clips (from fetch-eval.py) with real recordings from the DEMAND noise corpus
(cafeteria, street traffic, living room, train station; CC BY 4.0, https://zenodo.org/records/1227121)
at 10, 5 and 0 dB signal-to-noise ratio. Output: ~/.cache/voicio/eval/noisy-<env>-<snr>db, one folder per
condition, in the same wav+txt layout `--eval` reads. Deterministic (fixed seed), so runs are comparable.
"""
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
import soundfile

EVAL = Path.home() / ".cache" / "voicio" / "eval"
NOISE = EVAL / "demand"
ENVS = {"cafe": "PCAFETER", "traffic": "STRAFFIC", "living": "DLIVING", "station": "PSTATION"}
SNRS = (10, 5, 0)


def noise_for(env: str) -> np.ndarray:
    zip_path = NOISE / f"{ENVS[env]}_16k.zip"
    if not zip_path.exists():
        NOISE.mkdir(parents=True, exist_ok=True)
        url = f"https://zenodo.org/records/1227121/files/{ENVS[env]}_16k.zip"
        print(f"downloading {url}", flush=True)
        urllib.request.urlretrieve(url, zip_path.with_suffix(".part"))
        zip_path.with_suffix(".part").rename(zip_path)
    with zipfile.ZipFile(zip_path) as z:
        name = next(n for n in z.namelist() if n.endswith("ch01.wav"))
        with z.open(name) as f:
            data, rate = soundfile.read(f, dtype="float32")
    assert rate == 16_000
    return data


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 50
    clean = EVAL / "librispeech-test-clean"
    clips = sorted(clean.glob("*.wav"))[:count]
    assert clips, "run fetch-eval.py first"
    for env in ENVS:
        noise = noise_for(env)
        for snr in SNRS:
            out = EVAL / f"noisy-{env}-{snr}db"
            out.mkdir(exist_ok=True)
            rng = np.random.default_rng(1234 + snr)
            for clip in clips:
                speech, rate = soundfile.read(clip, dtype="float32")
                start = int(rng.integers(0, max(1, len(noise) - len(speech))))
                segment = np.resize(noise[start : start + len(speech)], len(speech))
                p_speech = float(np.mean(speech**2)) + 1e-12
                p_noise = float(np.mean(segment**2)) + 1e-12
                gain = np.sqrt(p_speech / (p_noise * 10 ** (snr / 10)))
                mixed = np.clip(speech + gain * segment, -1.0, 1.0)
                soundfile.write(out / clip.name, (mixed * 32767).astype(np.int16), rate, subtype="PCM_16")
                (out / clip.with_suffix(".txt").name).write_text(clip.with_suffix(".txt").read_text())
            print(f"wrote {len(clips)} clips to {out}", flush=True)


if __name__ == "__main__":
    main()
