"""Build the visiting PA from the game's two original announcer banks.

Run offline with Python, NumPy, praat-parselmouth, Node and FFmpeg.
See introductions.md for the listening checks. No runtime dependencies.
"""
from pathlib import Path
import json
import subprocess

import numpy as np
import parselmouth
from parselmouth.praat import call

HERE = Path(__file__).resolve().parent
RATE = 16000


def neutral(take):
    """Keep consonants and timing. Reduce pitch movement and syllable stress."""
    voice = parselmouth.Sound(take, RATE)
    speech = call(voice, "To Manipulation", .01, 80, 430)
    pitch = call(speech, "Extract pitch tier")
    # Keep 12% of the original movement in semitones. A common center
    # keeps the tag, first name and last name in the same register.
    call(pitch, "Formula", "172 * (self / 200) ^ 0.12")
    call([pitch, speech], "Replace pitch tier")
    result = call(speech, "Get resynthesis (overlap-add)").values[0].copy()
    # Soften the loudest syllables over a short window. Bound the lift
    # between words, then match the original take to within about 1 dB.
    window = np.hanning(1601)
    envelope = np.sqrt(np.convolve(result ** 2, window / window.sum(), mode="same"))
    result *= np.clip(np.sqrt(.135 / np.maximum(envelope, .05)), .65, 1.3)
    if not np.any(result) or not np.isfinite(result).all():
        raise ValueError("Missing or invalid speech in this slot")
    result *= min(.89 * np.linalg.norm(take) / np.linalg.norm(result), .86 / np.max(np.abs(result)))
    return result


def decode(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path,
                                   "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"])
    return np.frombuffer(raw, dtype="<f4")


def build(name, slots):
    samples = decode(HERE / name)
    out = np.zeros_like(samples)
    for start, length in slots:
        span = slice(start * 16, (start + length) * 16)
        out[span] = neutral(samples[span])
    path = HERE / ("visiting-" + name)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
                    "-ac", "1", "-i", "-", "-c:a", "libmp3lame", "-b:a", "48k", path],
                   input=out.tobytes(), check=True)
    if len(decode(path)) != len(samples):
        raise ValueError(f"{path} lost the original sample offsets")


if __name__ == "__main__":
    indexes = subprocess.check_output(["node", "--input-type=module", "-e", """
        import { calls } from './batter-bank.js'
        import { givenNames, familyNames } from './roster-bank.js'
        console.log(JSON.stringify([Object.values(calls),
          [...Object.values(givenNames), ...Object.values(familyNames)]]))
    """], cwd=HERE.parent)
    whole, words = json.loads(indexes)
    build("introductions.mp3", whole)
    build("roster-names.mp3", words)
