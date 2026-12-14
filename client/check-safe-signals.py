"""Check -BbStagingLog from saved 7855/83 and optionally 7855/44 and 7855/113.

    python3 client/check-safe-signals.py play83.log [play44.log play113.log]
"""
import argparse
import re
from pathlib import Path


def check(path):
    log = path.read_text(errors="replace")
    loaded = re.search(r"BB_SAVED_PLAY loaded seed=7855 play=(83|44|113) ", log)
    if not loaded:
        raise SystemExit(f"{path}: expected saved play 7855/83, 44 or 113")
    play = loaded[1]
    signals = re.findall(
        rf"BB_SIGNAL play={play} t=([\d.]+) of [\d.]+ umpire=(\d) (\w+) ", log)
    safe = [(umpire, t) for t, umpire, kind in signals if kind == "safe"]
    if play == "83":
        touch = re.search(
            r"BB_SLIDE play=83 agent=0x107 base=4 t=([\d.]+) .*play_on_him=1 slides=1", log)
        if not touch or safe != [("0", touch[1])]:
            raise SystemExit(f"{path}: expected one safe call at the slide into home, got {safe}")
    elif play == "44":
        if "BB_SLIDE play=44 agent=0x009 base=4 " not in log or safe:
            raise SystemExit(f"{path}: expected an uncontested run with no safe call")
    elif safe or not any(u == "2" and kind == "out" for _, u, kind in signals):
        raise SystemExit(f"{path}: expected an out at second with no safe call")
    print(f"7855/{play} safe signals OK: {safe}")
    return play


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, nargs="+")
    if "83" not in {check(path) for path in parser.parse_args().logs}:
        parser.error("include the log for 7855/83")
