# How the changelog works

## Before merging

Put one plain-English sentence under the **Change-log line** heading in the PR description. Describe what someone will notice. For example,

```markdown
## Change-log line

Runners now slide through close plays at second base.
```

The **Changelog line** check runs when a PR to main opens, reopens, changes description, receives commits or becomes ready for review. It uses the first paragraph under that heading, joins wrapped lines and ignores template comments. Reviewers check the wording. Leave the date and PR number to GitHub.

Only a PR changing `CHANGELOG.md` alone may omit the sentence. A PR touching both the log and other files fails the check. If an older PR has no check, edit its description after the workflow is on main to start it.

## After merging

Each push to `main` runs **Collect changelog**, which rebuilds `CHANGELOG.md` from the published log and merged PR descriptions and commits the update straight to `main` (with `[skip ci]`). It uses the US Eastern merge date and lists new entries newest first. Once a day it checks again in case a merge was missed. Merging a `CHANGELOG.md`-only commit creates no new entry, and if `CHANGELOG.md` has no new entries the run skips pushing.

To correct a sentence, edit the original PR description and run **Actions → Collect changelog → Run workflow** on `main` (or update `CHANGELOG.md` directly in a PR). If a merged PR has no usable sentence, the run names that PR and stops before publishing a partial update.

## Repository settings and tests

- The `main` branch requires **Changelog line** from GitHub Actions (`ruleset 30041927`). Keep the job name in sync with the repository rule.
- For the direct push to `main` to succeed under branch rules, the ruleset must allow GitHub Actions (or the configured bot/token) to bypass the **Changelog line** check, or `CHANGELOG.md` commits must be exempted.
- Run `python3 bin/test_changelog.py` from the repository root to test the check and collector offline.
