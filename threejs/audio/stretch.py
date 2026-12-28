"""Render the supplied 1908 chorus for the park organ. Offline only, NumPy + SciPy."""
import sys

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, fftconvolve, sosfilt

RATE = 24000
LENGTH = 31970  # ms, including the last release and room tail

# Vocal stave, PDF pp. 3–4, starting at CHORUS and taking ending 2.
# One cell per quarter in 3/4. A dash holds the previous key, even across
# a bar line. Dots are rests. The last measure has just two beats.
MELODY = """
D4 - D5 | B4 A4 F#4 | A4 - - | E4 - - | D4 - D5 | B4 A4 F#4 | A4 - - | - - . |
B4 A#4 B4 | F#4 G4 A4 | B4 - G4 | E4 - - | B4 - B4 | B4 C#5 D5 | E5 C#5 B4 | A4 F#4 E4 |
D4 - D5 | B4 A4 F#4 | A4 - - | E4 - E4 | D4 - E4 | F#4 G4 A4 | B4 - - | - B4 C#5 |
D5 - - | D5 - - | D5 C#5 B4 | A4 G#4 A4 | B4 - - | C#5 - - | D5 - - | - .
"""

# Condense the two piano staves onto lower manual and pedal. Keep the
# descending inner line under the first long notes, chromatic bass under
# the count and the accented high D chord on the last downbeat. A colon
# gives the number of beats to sustain an inner voice or pedal note.
OPENING = """
D3 F#3+A3 F#3+A3 | A2 F#3+A3+D4 F#3+A3+D4 | E2 G3+A3+E4 G3+A3+D4 | A2+C#4 G3+B3 A2+A3 |
"""
LOWER = OPENING + """
D3 F#3+A3 F#3+A3 | A2 F#3+A3+D4 F#3+A3+D4 | E2+G4:5 C#4+E4 C#4+E4 | A2 A3+C#4 C3+E4+G4+A#4 |
B2+D#4:6 F#3 B2+A3 | B2 F#3+A3+B3 F#3+A3+B3 | E2+E4:3 G3+B3 G3+B3 | B2 G3+B3 G3+B3 |
G#2+G#4:6 E3+G#3+D4 E3+G#3+D4 | C#2 E3+G#3+E4 E3+G#3+D4 | A2+G4 A3+C#4+E4+G4 A3+D4+E4+G4 | A3+C#4+E4+G4 F#3 E3 |
""" + OPENING + """
D2 F#3+A3 F#3+A3 | D2+D4 E2+B3 F#2+C4+D4 | G2 D4+G3+B3 D4+G3+B3 | G2+D4+G4 G3+B3+D4 G3+B3+D4 |
B2:3 E4+G4 E4+G4 | Bb2:3 F4+G#4 F4+G#4 | A2:2+D4+F#4 B3+F#4 G2+B3+D4 | F#2+A3+D4 E#2+G#3+D4 F#2+A3+D4 |
E2:3+B3:3 D4+G#4 D4+G#4 | A2:3+C#4:3 G4+A4 G4+A4 | D3+F#4:3+A4:3 A2 F#2 | D2+D5+F#5+D6 .
"""

# Drawbar strengths from 16' through 1'. The pedals double the bass at
# the octave so the rhythm carries through the loudspeaker's low cut.
STOPS = {
    'upper': (.42, .25, 1, .72, .39, .26, .09, .072, .05),
    'lower': (.12, .08, 1, .52, .22, .11, .06, .04, .025),
    'pedal': (0, 0, .90, 1, .56, .45, .16, .10, .07),
}


def bars(part):
    lines = [bar.split() for bar in part.split('|')]
    assert list(map(len, lines)) == [3] * 31 + [2]
    return sum(lines, [])


def render():
    rng = np.random.default_rng(1908)
    # A little forward motion in the middle and room for the final chord.
    beat = np.arange(95)
    pace = np.interp(beat, [0, 24, 42, 48, 66, 72, 81, 86, 93, 94],
                     [1, .992, .978, 1, .976, 1.04, .99, 1.02, 1.21, 1.32])
    pace *= np.take([1.018, .976, 1.006], beat % 3)
    attacks = .208 + np.r_[0, pace.cumsum()] * 31.47 / pace.sum()
    time = np.arange(LENGTH * RATE // 1000) / RATE
    manuals, pedals = np.zeros((2, len(time)))

    def key(name, start, duration, level, rank):
        midi = 12 * (1 + int(name[-1])) + 'C D EF G A B'.index(name[0])
        midi += name.count('#') - name.count('b')
        hz = 440 * 2 ** ((midi - 69) / 12)
        first = round(start * RATE)
        section = slice(first, first + round((duration + .056) * RATE))
        t = time[section] - start
        signal = np.zeros_like(t)
        for stop, strength in zip((.5, 1.5, 1, 2, 3, 4, 5, 6, 8), STOPS[rank]):
            if not strength or hz * stop > 6500:
                continue
            # Free-running wheels, with a short percussion stop on the lead.
            gain = strength
            if rank == 'upper' and stop == 3:
                gain = strength * (1.55 if start > attacks[47] else 1.25) + .62 * np.exp(-t / .079)
            signal += gain * np.sin(2 * np.pi * (hz * stop * time[section] + .19 * midi * stop))
        signal += .20 * rng.normal(size=len(t)) * np.exp(-t / .006)
        envelope = np.clip(t / .005, 0, 1) * np.exp(-np.maximum(t - duration, 0) / .009)
        bus = pedals if rank == 'pedal' else manuals
        bus[section] += signal * envelope * level

    for i in (0, 12, 48):
        for j, name in enumerate(('A3', 'B3', 'C#4')):
            start = attacks[i] - .055 * (3 - j)
            key(name, start, .049, .42 + .10 * j, 'upper')
            key(name[:-1] + str(int(name[-1]) - 1), start, .047, .20, 'pedal')
    print('Phrase starts (seconds)', np.round(attacks[[24, 48, 72]] - [.035, .198, .035], 3))
    for part, lead in [(bars(MELODY), True), (bars(LOWER), False)]:
        for i, cell in enumerate(part):
            if cell in ('-', '.'):
                continue
            j = i + 1
            while j < len(part) and part[j] == '-':
                j += 1
            span = attacks[j] - attacks[i]
            accent = 1.13 if i % 3 == 0 else 1 if i % 3 == 1 else .96
            if lead:
                gap = .19 if j in (12, 48) else .078 if j in (24, 36, 72, 75, 78, 81, 84) else .031
                key(cell, attacks[i], span - gap, accent, 'upper')
            else:
                for token in cell.split('+'):
                    note, _, beats = token.partition(':')
                    bass = int(note[-1]) <= 2 or (note == 'D3' and i % 3 == 0)
                    count = int(beats or 1)
                    length = (attacks[i + count] - attacks[i]) * (.96 if beats else .82 if bass else .58)
                    gain = .81 if bass else .53 if i == 93 else .37 if beats else .42
                    key(note, attacks[i] + rng.uniform(.001, .012), length,
                        gain * accent, 'pedal' if bass else 'lower')

    # Spin up the horn for the return to the opening and let it coast.
    spin = np.interp(time, [0, 6, 10, 14, 17, 20, 24, 26, 31],
                     [4.9, 5.8, 1.2, 1, 5.9, 5.8, 2.6, 5.7, 5.9])
    angle = spin.cumsum() * (2 * np.pi / RATE)
    horn = np.interp(time + .00031 * np.sin(angle), time, manuals)
    swell = np.interp(time, [0, 7, 11, 16, 22, 25, 29, 31],
                      [.93, 1.04, .89, 1.05, .94, 1.11, 1, 1.13])
    amp = np.tanh(.44 * swell * (horn * (1 + .14 * np.cos(angle)) + pedals))
    dry = sosfilt(butter(2, [168, 4900], 'bandpass', fs=RATE, output='sos'), amp)
    room = rng.normal(size=RATE) * np.exp(-np.arange(RATE) / (RATE * .115)) * .0041
    room[:round(.04 * RATE)] = 0
    for delay, gain in [(0, 1), (.054, .10), (.108, .22), (.184, .075)]:
        room[round(delay * RATE)] = gain
    mix = fftconvolve(dry, room)[:len(dry)]
    mix *= np.clip((LENGTH / 1000 - .08 - time) / .15, 0, 1)
    return mix * (10 ** (-17.45 / 20) / np.sqrt(np.mean(mix ** 2)))


if __name__ == '__main__':
    audio = render()
    assert np.max(np.abs(audio)) < .9
    wavfile.write(sys.argv[1], RATE, np.rint(audio * 32767).astype('<i2'))
