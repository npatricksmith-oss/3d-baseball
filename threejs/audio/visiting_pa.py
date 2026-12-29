"""Build the visiting PA from the game's original announcer banks (option B).

Offline only. See introductions.md for dependencies and listening checks.
"""
import json
from pathlib import Path
import subprocess

import numpy as np
import parselmouth
from parselmouth.praat import call
from scipy import ndimage, signal

HERE = Path(__file__).resolve().parent
RATE = 16000
STEP = .005
JOIN_HZ = 142
LOW_PASS = signal.butter(2, 1900, fs=RATE, output="sos")

# A few takes have strong alternating pulses. Use the upper pitch track
# there so the analysis doesn't jump down an octave halfway through a vowel.
UPPER_TRACK = {
    "Austin", "Josh", "Mike", "Paul", "Ryan", "Sean", "Tyler",
    "Ivan", "Javier", "Sota", "Choi", "Porter", "White", "Wilson", "Young",
}


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def voiced(voice, take, floor, *, verify=False):
    """Measure voiced frames above the quiet edges of the recording."""
    pitch = voice.to_pitch_ac(time_step=STEP, pitch_floor=floor,
                              pitch_ceiling=415 if verify else 425,
                              very_accurate=not verify, voicing_threshold=.56 if verify else .5)
    times = pitch.xs()
    hz = pitch.selected_array["frequency"]
    power = ndimage.uniform_filter1d(take ** 2, int(.032 * RATE), mode="constant")
    gate = .086 if verify else .065
    use = (hz > 0) & (power[(times * RATE).astype(int)] > power.max() * gate ** 2)
    if not np.any(use):
        raise ValueError("No voiced frames in recording")
    return times[use], hz[use]


def inflection(take, key, role):
    voice = parselmouth.Sound(take, RATE)
    floor = 140 if key in UPPER_TRACK else 83
    if key == "Kyle":  # Keep the low, voiced L as well as the stressed vowel.
        floor = 128
    active, frequencies = voiced(voice, take, floor)
    notes = 12 * np.log2(frequencies)
    center = np.mean(np.clip(notes, *np.percentile(notes, [8, 92])))
    high = np.percentile(frequencies, 95)
    # Allow headroom on especially high calls so Praat doesn't track half the pitch.
    # "Sixth" ends in an unvoiced hiss that can masquerade as a 400 Hz note.
    ceiling = 450 if high > 320 and key != "order6" else 350
    if key == "Sota":
        ceiling = 400  # The breath after the last vowel registers above 410 Hz.
    speech = call(voice, "To Manipulation", STEP, max(85, floor), ceiling)
    tier = call(speech, "Extract pitch tier")
    points = call(tier, "Down to TableOfReal", "Hertz")
    t, hz = call(points, "To Matrix").values.T.copy()
    notes = 12 * np.log2(hz)
    delta = notes - center

    # Each performance keeps its own register. Give the low notes room,
    # especially as the last stress resolves at the end of the phrase.
    keep, lower = (.44, 1.9) if role == "call" else (.50, 2.45)
    lower += .5 * smooth((center - 12 * np.log2(216)) / 2.1)
    tail = smooth((t - active[-1] + .29) / .23)
    low = smooth(-delta / 3)
    amount = keep + ((.73 - keep) * tail + .12 * (1 - tail)) * low
    if role == "given":
        amount = keep + .16 * (amount - keep)
    elif role == "family":
        amount += (.73 - keep) * .16 * smooth((.23 - t) / .15) * low
    shift = np.clip((amount - 1) * delta - lower, -5.25, 2.35)
    if key == "order1":
        # The final unvoiced /st/ in "first" produces a spurious octave drop.
        shift[t > 1.125] = np.interp(1.125, t, shift)
    target = notes + shift
    # On the highest shouts, ease the top of the register a little further.
    target -= 1.55 * smooth((center - 12 * np.log2(255)) / 4)
    if role in ("name", "family"):
        # Some short, emphatic endings hang high or go up again. Ease
        # them down without disturbing an existing final fall.
        finish = smooth((t - active[-1] + .19) / .19)
        target -= 2.6 * finish * smooth((delta + 3) / 3)

    # Only the facing voiced edges need to agree. Move into and out of
    # the same low register without imposing it on the middle of the word.
    if role in ("given", "family"):
        # Stop before the /k/ release or the quiet, irregular end of a vowel.
        end = {"Zach": .435, "Sota": .695, "Kyle": .73}.get(key, active[-1])
        distance = end - t if role == "given" else t - active[0]
        blend = smooth((.185 - distance) / .12)
        target += blend * (12 * np.log2(JOIN_HZ) - target)

    call(tier, "Remove points between", 0, voice.duration)
    for time, freq in zip(t, 2 ** (target / 12)):
        call(tier, "Add point", time, freq)
    call([tier, speech], "Replace pitch tier")
    return call(speech, "Get resynthesis (overlap-add)").values[0].copy()


def visiting(take, key, role):
    result = inflection(take, key, role)
    # Ease only the strongest vowel peaks. The second word of "Now batting"
    # is particularly forceful. Leave the spaces and quiet syllables alone.
    envelope = np.sqrt(ndimage.gaussian_filter1d(result ** 2, .023 * RATE))
    peak = np.percentile(envelope, 79)
    result *= (peak / np.maximum(envelope, peak)) ** .56
    if key.startswith("now"):
        result *= 10 ** (-1.45 * smooth((np.arange(len(result)) / RATE - .53) / .38) / 20)
    # Soften the upper harmonics slightly before the stadium horn.
    low = signal.sosfiltfilt(LOW_PASS, result)
    result = low + (result - low) * 10 ** (-1.05 / 20)
    if len(result) != len(take) or not np.any(result) or not np.isfinite(result).all():
        raise ValueError(f"Missing or invalid speech for {key}")
    gain = min(.89 * np.sqrt(np.mean(take ** 2) / np.mean(result ** 2)),
               .83 / np.max(np.abs(result)))
    if key.startswith("now"):
        gain *= .90
    elif role != "call":
        gain *= 1.045
    # Fade through the low breath before two surnames and isolated clicks
    # in six full-name pre-rolls. Speech starts after the fade in each case.
    if key in ("Rivera", "Marquez", "Matt Davis", "Mike Russell", "Angel Soto",
               "Sean White", "Felix Espinoza", "Brandon Thompson"):
        result *= smooth((np.arange(len(result)) / RATE - .04) / .06)
    return result * gain


def decode(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path,
                                   "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"])
    return np.frombuffer(raw, dtype="<f4")


def slot(start, length):
    return slice(start * RATE // 1000, (start + length) * RATE // 1000)


def check_joins(samples, given, family):
    """Check the encoded edges. The game simply concatenates these samples."""
    def edge(bounds, first):
        take = samples[slot(*bounds)].astype(float)
        t, hz = voiced(parselmouth.Sound(take, RATE), take, 85, verify=True)
        distance = t - t[0] if first else t[-1] - t
        return np.median(hz[distance <= .036])

    ends = np.array([edge(bounds, False) for bounds in given.values()])
    starts = np.array([edge(bounds, True) for bounds in family.values()])
    jumps = np.abs(12 * np.log2(starts / ends[:, None]))
    i, j = np.unravel_index(jumps.argmax(), jumps.shape)
    pair = f"{list(given)[i]} {list(family)[j]}"
    print(f"{jumps.size} joins, largest pitch step {jumps.max():.2f} semitones ({pair})")
    if jumps.max() > 1:
        raise ValueError(f"Listen to the pitch change in {pair}")


def build(name, groups):
    samples = decode(HERE / name)
    out = np.zeros_like(samples)
    for role, slots in groups.items():
        for key, bounds in slots.items():
            span = slot(*bounds)
            out[span] = visiting(samples[span].astype(float), key, role)
    path = HERE / ("visiting-" + name)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
                    "-ac", "1", "-i", "-", "-c:a", "libmp3lame", "-b:a", "48k", path],
                   input=out.tobytes(), check=True)
    rendered = decode(path)
    if len(rendered) != len(samples) or not np.all(np.abs(rendered) < 1):
        raise ValueError(f"{path} changed length or clipped")
    return rendered


if __name__ == "__main__":
    indexes = subprocess.check_output(["node", "--input-type=module", "-e", """
        import { calls } from './batter-bank.js'
        import { givenNames, familyNames } from './roster-bank.js'
        console.log(JSON.stringify([calls, givenNames, familyNames]))
    """], cwd=HERE.parent)
    whole, given, family = json.loads(indexes)
    calls = {key: bounds for key, bounds in whole.items() if " " not in key}
    names = {key: bounds for key, bounds in whole.items() if " " in key}
    build("introductions.mp3", {"call": calls, "name": names})
    parts = build("roster-names.mp3", {"given": given, "family": family})
    check_joins(parts, given, family)
