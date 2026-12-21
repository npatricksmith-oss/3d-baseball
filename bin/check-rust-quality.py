"""Compare rustfmt and Clippy findings with a Git revision, normally origin/main."""

import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
from collections import Counter
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def formatting(sim):
    result = subprocess.run(
        ["cargo", "fmt", "--all", "--check", "--", "--color", "never"],
        cwd=sim, stdout=subprocess.PIPE, text=True,
    )
    # Count lines rustfmt would add or remove. Line numbers move between builds.
    counts = Counter()
    path = None
    for line in result.stdout.splitlines():
        header = re.fullmatch(r"Diff in (.+):\d+:", line)
        if header:
            path = Path(header[1]).relative_to(sim)
        elif line.startswith(("+", "-")):
            if path is None:
                raise SystemExit("Unexpected rustfmt output before the first file header.")
            counts[str(path), "rustfmt"] += 1
    if result.returncode != (1 if counts else 0):
        raise SystemExit(f"cargo fmt failed in {sim}. Check the diagnostics above.")
    return counts


def clippy(sim, build):
    result = subprocess.run(
        ["cargo", "clippy", "--target-dir", build, "--workspace", "--all-targets",
         "--locked", "--message-format=json"],
        cwd=sim, stdout=subprocess.PIPE, text=True,
    )
    # Cargo can report the same source location for both a library and its tests.
    warnings = set()
    for line in result.stdout.splitlines():
        record = json.loads(line)
        if record["reason"] != "compiler-message":
            continue
        message = record["message"]
        if message["level"] == "error":
            print(message["rendered"], file=sys.stderr)
        if message["level"] == "warning" and message["code"]:
            for span in message["spans"]:
                if span["is_primary"]:
                    warnings.add((span["file_name"], message["code"]["code"], span["byte_start"]))
    if result.returncode:
        raise SystemExit(f"Clippy failed in {sim}. Check the diagnostics above.")
    return Counter((path, lint) for path, lint, _ in warnings)


def measure(sim, label):
    print(f"Checking {label}", flush=True)
    fmt = formatting(sim)
    # Cargo can reuse another revision's diagnostics when source mtimes
    # predate its last build. Give each measurement a fresh target.
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "sim/target")).resolve()
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as build:
        lints = clippy(sim, build)
    print(f"{label} has {fmt.total()} formatting line changes in {len(fmt)} files"
          f" and {lints.total()} compiler and Clippy warnings.", flush=True)
    return fmt + lints


def main(base):
    archive = subprocess.check_output(
        ["git", "archive", "--format=tar", base, "sim", "analysis/oracle/golden"], cwd=ROOT,
    )
    with tempfile.TemporaryDirectory() as directory:
        with tarfile.open(fileobj=io.BytesIO(archive)) as files:
            files.extractall(directory, filter="data")
        before = measure(Path(directory).resolve() / "sim", base)
    after = measure(ROOT / "sim", "Working tree")
    increases = after - before
    for path, rule in sorted(increases):
        print(f"sim/{path}  {rule} increased from {before[path, rule]} to {after[path, rule]}")
    if increases:
        raise SystemExit("Rust quality checks found increases. Run cargo fmt --all --check"
                         " and cargo clippy --workspace --all-targets --locked in sim/.")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "origin/main")
