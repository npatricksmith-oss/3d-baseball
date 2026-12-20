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

GitHub keeps one PR open from `automation/changelog` while entries are pending. Each push to main rebuilds it from the published log and merged PR descriptions. It uses the US Eastern merge date and lists new entries newest first. Once a day it checks again in case a merge was missed.

Review the accumulated lines and merge that PR when convenient, following the [usual merge permissions](../AGENTS.md). If GitHub displays **Approve workflows to run** on this automated PR, approve the check before merging. The workflow never approves or merges PRs. Merging the log alone creates no new entry.

To correct a pending sentence, edit the original PR description and run **Actions → Collect changelog → Run workflow** on main. The next push or daily run also picks up the correction. Avoid editing the automation branch directly because it gets rebuilt. If a merged PR has no usable sentence, the run names that PR and stops before publishing a partial update.

## Repository settings and tests

- The main branch requires **Changelog line** from GitHub Actions. Keep the job name in sync with the repository rule.
- Under **Settings → Actions → General**, allow GitHub Actions to create and approve pull requests. GitHub bundles these permissions. Default workflow permissions stay read-only. Only the collector requests write access to repository contents and PRs for this automation.
- Run `python3 bin/test_changelog.py` from the repository root to test the check and collector offline.
