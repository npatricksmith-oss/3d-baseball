# Rust checks before merging

A change to the simulator can break a replay, scoring or a saved league even when the
edited crate passes its own tests. Use this checklist for changes under `sim/`, the
[reference data](../analysis/oracle/golden/) or the Rust checks themselves.

## Run the checks

Use the Rust version in [cloud setup](../bin/cloud-setup.sh) with Clippy and rustfmt.
On a fresh Linux x86-64 cloud machine, `bin/cloud-setup.sh --force` installs that
toolchain and sets it as the rustup default. Add Cargo to your shell's PATH as
printed by the script. On the owner's laptop, use the [job queue](job-queue.md).

While you work, run only the focused tests for the crates and modules you changed,
for example `cargo test --locked -p bb_game --lib running`. GitHub runs everything
below on every pull request that touches the simulator, on your change merged with
`main`, so don't run the full set yourself
([rule 10](../AGENTS.md#tests)). To reproduce a failed GitHub check, run only the
test or module that failed. These are the commands behind the checks:

```bash
(cd sim && cargo test --workspace --locked --no-fail-fast)
(cd sim && cargo test --locked --no-fail-fast -p bb_game --example three_replay --example throw_choice_probe)
(cd sim && cargo test --locked --no-fail-fast -p bb_league --example three_league)
python3 bin/check-rust-quality.py origin/main
```

1. **Workspace** covers unit, integration and documentation tests with the locked
   dependencies and default features. It checks physics against reference data,
   baseball rules and scoring, player information boundaries, same-seed replay
   across threads, recording parity and old saves.
2. **Examples** cover the Three.js exporter, throw choices and the league save and
   scheduled replay. The workspace command builds examples but skips their tests.
   Add new example targets here, in the
   workflow and in the repository checklist.
3. **Quality** compares the working tree with the named Git revision using Python
   3.12 or newer. Each revision gets a fresh temporary Cargo target directory
   so older file timestamps cannot hide new warnings. This rebuilds dependencies
   for each revision. For each file, the count of lines rustfmt would add or remove
   and the count of warnings for each lint must stay level or fall. This lets
   existing code improve in small steps. Review diagnostics too, since a fix and
   a new warning of the same kind in one file can offset each other. Compilation
   failures fail the check. To see the full details, run these from `sim/`.

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked
```

The [Rust workflow](../.github/workflows/rust.yml) runs **Tests** and **Quality**
on every pull request to main and on matching pushes to main. A pull request that
leaves the simulator files alone passes both in under a minute without running them,
so that **Tests** can be required before a merge. The tests run in two parts side by
side, **League tests** (`bb_league`) and **Game tests** (every other crate). **Tests**
passes only when both do. On other pull requests it checks
the proposed merge against the base. On pushes it compares with the first parent.
Use **Actions → Rust → Run workflow** to rerun on a selected branch.

The [Viewer workflow](../.github/workflows/viewer.yml) also plays games of the
changed simulator through the viewer and runs its tests. See the
[viewer's checks](../threejs/README.md#reproduce-the-checks).

In the PR, give the tested revision, the focused tests you ran with their totals,
including ignored tests, and reasons for any skipped checks. For a reported play, test
every matching event and fail if none were found, as described in
[rule 9](../AGENTS.md#tests). A fixed seed can test repeatability within one build.
Allow a new version to produce different plays and scores.

## When gameplay can change

Compare the starting build and the final build using the same two sets. Follow the
[metrics ledger](metrics-ledger.md) for existing measurements, identical game
digests and which numbers to record. In `sim/`, run the following on each build.

```bash
cargo run --release --locked -p bb_cli -- games --n 300 --seed 0
cargo run --release --locked -p bb_cli -- games --n 300 --seed 1000
```

Alternatively, select the calibration option in **Run workflow** for each branch.
Each run puts both reports and its commit in the run summary. Compare like seed
sets, record any rules warnings and explain shifts in scoring, strikeouts, walks,
home runs and hits. Check [calibration targets](calibration-targets.md) for both
sets. Finishing the run alone doesn't establish that the changes make sense.

## Longer checks

Choose the relevant checks in `sim/`. The isolation test can take about an hour
on one core. The next three commands produce measurements. Two deferred popup
coverage cases also carry `#[ignore]` and remain open.

```bash
cargo test --locked -p bb_game --lib isolation_many_seeds -- --ignored
cargo test --locked -p bb_game --lib tag_up_race_table -- --ignored --nocapture
cargo test --locked -p bb_game --test weather weather_report -- --ignored --nocapture
cargo test --locked -p bb_league --lib measure_trades -- --ignored --nocapture
```

For performance work, compare `cargo run --release --locked -p bb_game --example perf`
on the same machine before and after the change. For league persistence work, include
a save, reload and verification of a representative league and check older saves.
