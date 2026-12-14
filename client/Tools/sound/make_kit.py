#!/usr/bin/env python3
"""Build the recorded sound kit for the client (docs/sound.md §1.1).

Downloads public-domain (CC0) recordings from Freesound, cuts them into single takes, trims
each to its onset, fades its end, scales its peak to 0.9 and sorts the bat takes into
sweet-spot and off-centre sets by how they sound (bright and short, or dull and ringing).
Writes WAV files (48 kHz mono 16-bit) to <out>/sfx/ and a CREDITS.txt. The kit stays out of
the repository (client/Sounds/ is in .gitignore): the client plays these takes, shaped by the
play's speeds, and makes the sound in code where a set is empty.

  python3 client/Tools/sound/make_kit.py [out]     (default: client/Sounds)

Needs curl and ffmpeg (to read the MP3 previews). Standard library only otherwise.
Freesound's previews are about 128 kb/s MP3; a free Freesound account gives the original
files, which can replace them (same names).
"""
import math
import os
import struct
import subprocess
import sys
import tempfile
import wave

RATE = 48000

# (Freesound user, sound id, what it is, use): every one checked CC0 on 2026-12-10.
# use: "bat" one hit per file; "bat_multi" several hits; "catch" one catch per file;
# "catch_multi" several catches.
SOURCES = [
    ("martinimeniscus", 162863, "Bat Hit 1", "bat"),
    ("martinimeniscus", 162862, "Bat Hit 2", "bat"),
    ("martinimeniscus", 162868, "Bat Hit 3", "bat"),
    ("martinimeniscus", 162867, "Bat Hit 4", "bat"),
    ("martinimeniscus", 162866, "Bat Hit 5", "bat"),
    ("martinimeniscus", 162884, "Bat Hit 6", "bat"),
    ("martinimeniscus", 162883, "Bat Hit 7", "bat"),
    ("martinimeniscus", 162882, "Bat Hit 8", "bat"),
    ("martinimeniscus", 162886, "Bat Hit 9", "bat"),
    ("martinimeniscus", 162874, "Bat Hit 10", "bat"),
    ("martinimeniscus", 162873, "Bat Hit 11", "bat"),
    ("martinimeniscus", 162872, "Bat Hit 12", "bat"),
    ("martinimeniscus", 162871, "Bat Hit 13", "bat"),
    ("martinimeniscus", 162885, "Bat Hit 18", "bat"),
    ("bowlingballout", 860786, "Softball/Baseball Hit (three hits)", "bat_multi"),
    ("martinimeniscus", 164499, "Glove Catch 1", "catch"),
    ("martinimeniscus", 164526, "Glove Catch 2", "catch"),
    ("martinimeniscus", 164527, "Glove Catch 3", "catch"),
    ("martinimeniscus", 164528, "Glove Catch 4", "catch"),
    ("martinimeniscus", 164529, "Glove Catch 5", "catch"),
    ("martinimeniscus", 164530, "Glove Catch 6", "catch"),
    ("martinimeniscus", 164531, "Glove Catch 7", "catch"),
    ("martinimeniscus", 164532, "Glove Catch 8", "catch"),
    ("martinimeniscus", 164533, "Glove Catch 9", "catch"),
    ("martinimeniscus", 164525, "Glove Catch 10", "catch"),
    ("martinimeniscus", 164534, "Glove Catch 11", "catch"),
    ("martinimeniscus", 164536, "Glove Catch 12", "catch"),
    ("Josherman4", 469189, "baseball slapping into mitt", "catch_multi"),
    ("keus92", 432502, "Baseball Into Glove (close-mic)", "catch_multi"),
    ("Luisa_Sanchez", 813394, "Catching a baseball glove", "catch"),
    ("Luisa_Sanchez", 816984, "catching a baseball glove", "catch"),
]


def run(cmd):
    return subprocess.run(cmd, check=True, capture_output=True)


def fetch(user, sid, work):
    """The sound's MP3 preview, decoded to 48 kHz mono floats."""
    page = run(["curl", "-sL", "-m", "30", f"https://freesound.org/people/{user}/sounds/{sid}/"]).stdout.decode("utf8", "ignore")
    if "publicdomain/zero" not in page:
        raise RuntimeError(f"{sid}: not CC0 on its page any more; skipped")
    at = page.find("cdn.freesound.org/previews/")
    url = "https://" + page[at:page.find('"', at)].replace("-lq.mp3", "-hq.mp3")
    mp3, wav = os.path.join(work, f"{sid}.mp3"), os.path.join(work, f"{sid}.wav")
    run(["curl", "-sL", "-m", "60", "-o", mp3, url])
    run(["ffmpeg", "-loglevel", "error", "-y", "-i", mp3, "-ac", "1", "-ar", str(RATE), "-sample_fmt", "s16", wav])
    with wave.open(wav) as w:
        n = w.getnframes()
        return [v / 32768.0 for v in struct.unpack(f"<{n}h", w.readframes(n))]


def energy(x, frame):
    return [sum(v * v for v in x[i:i + frame]) / frame for i in range(0, max(0, len(x) - frame), frame)]


def onsets(x, min_gap_s=0.35, rel=0.12):
    """Sharp rises of energy (5 ms frames) to at least rel of the loudest, min_gap_s apart."""
    fr = RATE // 200
    e = energy(x, fr)
    if not e:
        return []
    top = max(e)
    out = []
    for i in range(1, len(e)):
        if e[i] > rel * top and e[i] > 10.0 * max(e[i - 1], 1e-12):
            t = i * fr
            if not out or t - out[-1] > min_gap_s * RATE:
                out.append(t)
    return out


def take(x, start, length_s):
    """From 5 ms before the onset, length_s long, with a 30 ms fade at the end."""
    a = max(0, start - RATE // 200)
    y = list(x[a:a + int(length_s * RATE)])
    fade = min(len(y), int(0.03 * RATE))
    for i in range(fade):
        y[len(y) - fade + i] *= 1.0 - (i + 1) / fade
    peak = max((abs(v) for v in y), default=0.0)
    return [v * 0.9 / peak for v in y] if peak > 0 else y


def brightness(y):
    """Spectral centroid of the first 60 ms, Hz (a plain transform on a 50 Hz grid)."""
    n = min(len(y), int(0.06 * RATE))
    num = den = 0.0
    for f in range(50, 12001, 50):
        re = im = 0.0
        for i in range(n):
            a = 2.0 * math.pi * f * i / RATE
            re += y[i] * math.cos(a)
            im += y[i] * math.sin(a)
        p = re * re + im * im
        num += f * p
        den += p
    return num / den if den else 0.0


def ring_s(y):
    """How long after its peak the take stays above 3% of it, s."""
    k = max(range(len(y)), key=lambda i: abs(y[i]))
    last = max(i for i, v in enumerate(y) if abs(v) > 0.027)
    return (last - k) / RATE


def write(path, y):
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(struct.pack(f"<{len(y)}h", *(int(max(-1.0, min(1.0, v)) * 32767) for v in y)))


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "..", "Sounds")
    sfx = os.path.join(out, "sfx")
    os.makedirs(sfx, exist_ok=True)
    bats, catches, credits = [], [], []
    with tempfile.TemporaryDirectory() as work:
        for user, sid, what, use in SOURCES:
            try:
                x = fetch(user, sid, work)
            except Exception as e:  # a missing or changed sound: go on without it
                print(f"skip {sid}: {e}")
                continue
            ons = onsets(x)
            if not ons:
                print(f"skip {sid}: no clear hit")
                continue
            picks = ons if use.endswith("_multi") else ons[:1]
            for k, o in enumerate(picks):
                y = take(x, o, 0.9 if use.startswith("bat") else 0.45)
                tag = f"{sid}#{k + 1}" if len(picks) > 1 else str(sid)
                (bats if use.startswith("bat") else catches).append((tag, y))
            credits.append(f"{sid}  {what}  by {user}  https://freesound.org/people/{user}/sounds/{sid}/  CC0 1.0")
    # The bat: a sweet-spot hit is heard as the impact alone (bright, short); off the sweet
    # spot the bat rings (Russell 2017). The brighter, shorter-ringing half are the sweet set.
    scored = sorted(bats, key=lambda b: brightness(b[1]) / (0.05 + ring_s(b[1])), reverse=True)
    half = (len(scored) + 1) // 2
    names = []
    for i, (tag, y) in enumerate(scored):
        name = f"bat_sweet_{i + 1}" if i < half else f"bat_off_{i - half + 1}"
        write(os.path.join(sfx, name + ".wav"), y)
        names.append(f"{name}.wav  from {tag}  centroid {brightness(y):.0f} Hz  ring {ring_s(y) * 1000:.0f} ms")
    # Gloves: the brighter half pop like the catcher's mitt; the rest are fielders' gloves. A
    # take with almost nothing above a few hundred hertz is handling or wind, not a catch.
    scored = sorted([c for c in catches if brightness(c[1]) >= 450.0], key=lambda c: brightness(c[1]), reverse=True)
    half = (len(scored) + 1) // 2
    for i, (tag, y) in enumerate(scored):
        name = f"mitt_{i + 1}" if i < half else f"glove_{i - half + 1}"
        write(os.path.join(sfx, name + ".wav"), y)
        names.append(f"{name}.wav  from {tag}  centroid {brightness(y):.0f} Hz")
    with open(os.path.join(out, "CREDITS.txt"), "w") as f:
        f.write("Recorded sounds in sfx/: public domain (CC0 1.0), from Freesound; credit is not required.\n\n")
        f.write("\n".join(credits) + "\n\nTakes:\n" + "\n".join(names) + "\n")
    print(f"{len(bats)} bat takes, {len(catches)} catch takes written to {sfx}")


if __name__ == "__main__":
    main()
