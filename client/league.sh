#!/bin/bash
# client/league.sh [screen] [Unreal options...]
# Use BB_LEAGUE_FILE=/absolute/path/to/file.bbl to browse a different save.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
screen="${1:-hub}"
if (( $# )); then shift; fi
file="${BB_LEAGUE_FILE:-$here/Saved/Leagues/b9-sample.bbl}"
if [[ -z "${BB_LEAGUE_FILE:-}" && ! -e "$file" ]]; then
    mkdir -p "$here/Saved/Leagues"
    work="$(mktemp -d "$here/Saved/Leagues/sample.XXXXXX")"
    sample="$work/sample.bbl"
    echo "Creating the ten-club sample. The first season takes a few minutes."
    (
        cd "$here/../sim"
        cargo build --release -p bb_cli --no-default-features
        cli=target/release/sim-cli
        "$cli" league new --seed 4 --teams 10 --games 24 --file "$sample"
        "$cli" league advance --threads 6 --file "$sample"
        "$cli" league advance --threads 6 --file "$sample" --days 8
        # The CLI also prints some errors with exit status zero.
        "$cli" league status --file "$sample" > "$work/status"
        grep -F 'season 2, league day 8 of 27' "$work/status"
    )
    mv -n "$sample" "$file"
fi
exec "$here/run.sh" "-BbLeague=$file" "-BbScreen=$screen" "$@"
