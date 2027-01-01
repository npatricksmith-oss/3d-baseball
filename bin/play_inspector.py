#!/usr/bin/env python3
"""Build a standalone play inspector from a Rust recording or a saved JSON file."""

import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
SLOT = '<script id="recording" type="application/json"></script>'


def recording(source):
    if source is None:
        raw = subprocess.run(
            ["cargo", "run", "--locked", "-p", "bb_game", "--example", "first_base",
             "--", "--recording"],
            cwd=ROOT / "sim", stdout=subprocess.PIPE, encoding="utf-8", check=True,
        ).stdout
    else:
        raw = source.read_text(encoding="utf-8-sig")

    data = json.loads(raw)
    # The original first-base exporter wrote just the array of plays.
    plays = data
    if isinstance(data, dict):
        if (not data.get("format") and isinstance(data.get("plays"), list)
                and any(isinstance(p, dict) and p.get("physicalFirst") for p in data["plays"])):
            # Retain original pitch metadata and measured samples only.
            data["plays"] = [p for p in data["plays"] if isinstance(p, dict) and p.get("physicalFirst")]
        elif (data.get("format") != "3d-baseball/play-inspector"
                or type(data.get("version")) is not int or data["version"] != 1
                or not isinstance(data.get("title"), str)):
            raise ValueError("Expected a version 1 play inspector recording with a title.")
        plays = data.get("plays")
    if not isinstance(plays, list) or not plays or not all(isinstance(p, dict) for p in plays):
        raise ValueError("The recording must contain a nonempty list of plays.")

    # Even script elements containing JSON can be closed by a literal </script>.
    return json.dumps(data, allow_nan=False, separators=(",", ":")).replace("<", r"\u003c")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, help="Use saved JSON instead of running the Rust example.")
    parser.add_argument("--output", type=Path, default=ROOT / "sim/target/play-inspector.html",
                        help="HTML destination (default sim/target/play-inspector.html).")
    args = parser.parse_args(argv)
    template = ROOT / "analysis/play-inspector/index.html"
    try:
        if args.output.exists() and any(args.output.samefile(path) for path in (template, args.input) if path):
            raise ValueError("Choose an output file separate from the template and input.")
        page = template.read_text(encoding="utf-8")
        if page.count(SLOT) != 1:
            raise ValueError(f"Expected one empty recording slot in {template}.")
        script = SLOT.replace("</script>", recording(args.input) + "</script>")
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(page.replace(SLOT, script), encoding="utf-8")
    except subprocess.CalledProcessError:
        parser.error("Rust could not export the first-base recording. See the Cargo output above.")
    except json.JSONDecodeError as exc:
        parser.error(f"Invalid JSON in {args.input or 'Rust output'} at line {exc.lineno}, column {exc.colno}.")
    except (OSError, ValueError) as exc:
        parser.error(str(exc))
    print(f"Open {args.output.resolve()} in a browser.")


if __name__ == "__main__":
    main()
