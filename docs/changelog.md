# How the changelog works

## Before merging

Put one plain-English sentence under the **Change-log line** heading in the PR description. Describe what someone will notice. For example,

```markdown
## Change-log line

Runners now slide through close plays at second base.
```

GitHub lets a draft PR leave the sentence blank, but agents write it when they open the draft ([rule 8](../AGENTS.md)). **Changelog tests (draft)** runs only the offline tests. Marking the PR ready for review starts the required **Changelog line** check, even if the commit hasn't changed. A draft result can't satisfy that check.

For PRs to main that are ready for review, **Changelog line** also runs when the PR opens, reopens, changes description or receives commits. It uses the first paragraph under that heading, joins wrapped lines and ignores template comments. Reviewers check the wording. Leave the date and PR number to GitHub.

Once ready, only a PR changing `CHANGELOG.md` alone may omit the sentence. A PR touching both the log and other files fails the check. If an older PR has no check, edit its description after the workflow is on main to start it.

## After merging

Each push to `main` runs **Collect changelog**, which rebuilds `CHANGELOG.md` from the published log and merged PR descriptions and commits the update straight to `main` (with `[skip ci]`). It uses the US Eastern merge date and lists new entries newest first. Once a day it checks again in case a merge was missed. Merging a `CHANGELOG.md`-only commit creates no new entry, and if `CHANGELOG.md` has no new entries the run skips pushing.

To correct a sentence, edit the original PR description and run **Actions → Collect changelog → Run workflow** on `main` (or update `CHANGELOG.md` directly in a PR). If a merged PR has no usable sentence, the run names that PR and stops before publishing a partial update.

## Repository settings and tests

- When `ruleset 30041927` is active, `main` requires the checks it lists, from GitHub Actions: **Changelog line** and **Tests** ([Rust testing](rust-testing.md)). Keep the job names in sync with the rule.
- The collector pushes straight to `main`, so its commit needs those checks too. It first pushes the commit to the temporary branch `bot/changelog`, confirms that only `CHANGELOG.md` changed, reports the checks as passed, then pushes to `main`. If you add a required check to the rule, add its name to the list in `.github/workflows/changelog.yml`.
- Run `python3 bin/test_changelog.py` from the repository root to test the check and collector offline.
