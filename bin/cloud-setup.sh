#!/usr/bin/env bash
# Prepare a cloud session (claude.ai/code) to build and test the sim. See docs/cloud.md.
# Does nothing on the owner's laptop. Safe to run again.
#
#   bin/cloud-setup.sh            in a cloud session: make sure rustc is the laptop's version, print the machine
#   bin/cloud-setup.sh --force    the same, outside a cloud session
#
# BB_RUST_VERSION overrides the version. Keep the default equal to the laptop's `rustc --version`.
set -euo pipefail
WANT="${BB_RUST_VERSION:-1.99.1}"

if [ "${CLAUDE_CODE_REMOTE:-}" != true ] && [ "${1:-}" != --force ]; then
  echo "cloud-setup: not a cloud session (CLAUDE_CODE_REMOTE is not 'true'); nothing to do"
  exit 0
fi

export PATH="$HOME/.cargo/bin:$PATH"
have=$(rustc --version 2>/dev/null | awk '{print $2}' || true)
if [ "$have" != "$WANT" ]; then
  echo "cloud-setup: rustc is '${have:-missing}', want $WANT"
  if ! command -v rustup >/dev/null 2>&1; then
    # rustup's installer from the Rust project's own download host.
    init=$(mktemp)
    curl --proto '=https' --tlsv1.2 -sSf -o "$init" \
      https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init
    chmod +x "$init"
    "$init" -y --default-toolchain none --no-modify-path
    rm -f "$init"
  fi
  rustup toolchain install "$WANT" --profile minimal --component clippy --component rustfmt
  rustup default "$WANT"
fi

echo "cloud-setup: $(rustc --version) at $(command -v rustc)"
echo "cloud-setup: $(cargo --version)"
echo "cloud-setup: $(nproc) CPUs, $(awk '/MemTotal/ {printf "%.0f GB RAM", $2/1048576}' /proc/meminfo), $(df -h --output=avail . | tail -1 | tr -d ' ') free disk here"
echo "cloud-setup: put ~/.cargo/bin first on PATH in every shell:  export PATH=\$HOME/.cargo/bin:\$PATH"
