# Notes saved from old branches (2026-12-14)

Nathan asked to clean up old branches that were never merged (2026-12-14). Before each one was deleted:

- Every new note, review and analysis script it added was copied into its normal place on main (`docs/calibration/`, `analysis/`, `docs/threejs-spec.md`). Notes already on main in a newer form were left alone.
- Three calibration notes had sections that main's copy lacks. The branch copies are saved here whole, named `<branch>--<note>.md`:
  - `project-thread-72o8a1`: air drag on a ball rolling on the ground (first-to-third note).
  - `project-thread-91q595`: section 41, edge swings re-measured (plate-discipline note).
  - `project-thread-pk3clp`: sections 14-15, the throw to third with runners on first and second (double-plays note).
- Each branch is kept as a git tag, `archive/<branch>`, so its code (including unfinished work) can be brought back with `git checkout -b <new-branch> archive/<branch>`.

Unfinished code worth a look later: `project-thread-72o8a1` (air drag on rolling balls, a physics change), `project-thread-7c6jbi` (stealing as a runner-vs-pitcher game, marked "not for main"), `work/pitcher-fielding` and `work/integrate-agy-calib` (pitcher follow-through and reaction-gated fielding, Nov 14).

| Branch | Tag | Last change | Last commit |
|---|---|---|---|
| `claude/project-thread-1shyw7` | `archive/claude/project-thread-1shyw7` | 2026-12-06 | Review: the rundown (Q11) and the runner stopped short of his bag (Opus) |
| `claude/project-thread-3swtoy` | `archive/claude/project-thread-3swtoy` | 2026-12-09 | Review: first game sounds (Sonnet) |
| `claude/project-thread-72o8a1` | `archive/claude/project-thread-72o8a1` | 2026-12-10 | Ledger: roll air drag tests pass |
| `claude/project-thread-7c6jbi` | `archive/claude/project-thread-7c6jbi` | 2026-12-14 | WIP (not for main): steal as runner-pitcher game with quick delivery (Thorburn 0.15 s, control loss); success  |
| `claude/project-thread-7jcs4x` | `archive/claude/project-thread-7jcs4x` | 2026-12-02 | Review: runners rounding a base (Opus); Resolution open |
| `claude/project-thread-91q595` | `archive/claude/project-thread-91q595` | 2026-12-10 | Plate-discipline note §41: edge swings re-measured on main; blur, delay and type-read trials; MLB edge swings  |
| `claude/project-thread-bnh7a1` | `archive/claude/project-thread-bnh7a1` | 2026-12-06 | Caught-runners review: no P1; P2: the front-ball rule holds the runner on third too, outs become holds on the  |
| `claude/project-thread-gnvdcd` | `archive/claude/project-thread-gnvdcd` | 2026-12-07 | Race home on doubles (Q121 A): the mix of doubles, not the race; double_race_probe; note §4 |
| `claude/project-thread-kgrmt3` | `archive/claude/project-thread-kgrmt3` | 2026-12-07 | Review: old play simulator removal (Sonnet) |
| `claude/project-thread-pk3clp` | `archive/claude/project-thread-pk3clp` | 2026-12-08 | Note §15: third baseman on video (seldom in frame; one wide replay) |
| `claude/project-thread-rutt51` | `archive/claude/project-thread-rutt51` | 2026-12-01 | Review of Q86 (a tag at home takes 0.55 s), Opus |
| `claude/project-thread-rwrn61` | `archive/claude/project-thread-rwrn61` | 2026-12-01 | Review of D24/D25 (owner Q76-Q80, Q84): findings, open |
| `claude/project-thread-s2xlue` | `archive/claude/project-thread-s2xlue` | 2026-12-02 | Review: the measured ground bounce (Q88) |
| `claude/project-thread-sek11d` | `archive/claude/project-thread-sek11d` | 2026-12-11 | Note: runner from first on corner doubles, gap found, parked (Q125) |
| `claude/project-thread-u4ggw8` | `archive/claude/project-thread-u4ggw8` | 2026-12-07 | Review: runner on second counts on the batter running to first (Opus) |
| `threejs` | `archive/threejs` | 2026-12-14 | Plan the Three.js browser client around recorded Rust plays |
| `work/integrate-agy-calib` | `archive/work/integrate-agy-calib` | 2026-11-14 | Merge work/pitcher-fielding: pitcher follow-through, recovery delay, reaction-gated fielding (integration bran |
| `work/pitcher-fielding` | `archive/work/pitcher-fielding` | 2026-11-14 | Model pitcher follow-through, recovery delay, and reaction-gated fielding |
| `work/swing-chores` | `archive/work/swing-chores` | 2026-11-14 | Swing note check: links, cited figures against spec and code, literals to name |
