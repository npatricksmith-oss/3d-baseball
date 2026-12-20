"""Offline checks for the two changelog workflows."""

import unittest
from unittest.mock import patch

import changelog

CURRENT = "# Change log\n\nOriginal intro.\n\n- 2026-12-20 · #91 · Existing line.\n"


def pull(number, merged, line="New change."):
    return {
        "number": number,
        "merged_at": merged,
        "updated_at": merged or "2026-12-22T00:00:00Z",
        "body": f"## Change-log line\n{line}",
    }


class CheckTests(unittest.TestCase):
    def test_template_and_placeholders_fail(self):
        for body in [None, "Some text", "## Change-log line\n<!-- example -->\n## Next\nText here",
                     "## Change-log line\nTBD", "## Changelog line\n🤖 Generated with an agent"]:
            with self.subTest(body=body), self.assertRaisesRegex(SystemExit, "plain-English"):
                changelog.check_pr(body, ["game.py"])

    def test_sentence_ignores_comments_wrapping_and_footer(self):
        body = ("## Why\r\nExample\r\n## Change-log line  \r\n<!-- Hint\r\nhere -->\r\n"
                "Players can now\r\n  slide.\r\n\r\n🤖 Generated with an agent")
        self.assertEqual(changelog.sentence(body), "Players can now slide.")
        changelog.check_pr(body, ["game.py"])

    def test_log_only_exemption(self):
        changelog.check_pr(None, ["CHANGELOG.md"])
        with self.assertRaisesRegex(SystemExit, "Leave CHANGELOG"):
            changelog.check_pr("## Change-log line\nNew feature.", ["game.py", "CHANGELOG.md"])


@patch("changelog.github")
class CollectTests(unittest.TestCase):
    def test_batch_sorted_by_merge_time_with_eastern_dates_and_no_duplicates(self, api):
        old_branch = pull(10, "2026-12-21T04:59:00Z", "Earlier change.")
        old_branch["updated_at"] = "2026-12-22T12:00:00Z"
        batch = [old_branch, pull(95, None), pull(94, "2026-12-21T05:00:00Z"),
                 old_branch, pull(91, "2026-12-20T10:00:00Z")]
        api.side_effect = [batch, [{"filename": "a"}], [{"filename": "b"}]]
        result = changelog.collect(CURRENT)
        self.assertTrue(result.endswith(
            "- 2026-12-21 · #94 · New change.\n"
            "- 2026-12-20 · #10 · Earlier change.\n"
            "- 2026-12-20 · #91 · Existing line.\n"
        ))
        api.side_effect = [batch]
        self.assertEqual(changelog.collect(result), result)

    def test_no_recursive_log_or_historical_backfill(self, api):
        old = pull(80, "2026-12-19T22:00:00Z")
        old["updated_at"] = "2026-12-21T01:00:00Z"
        api.side_effect = [[old, pull(95, "2026-12-20T16:00:00Z", "")],
                           [{"filename": "CHANGELOG.md"}]]
        self.assertEqual(changelog.collect(CURRENT), CURRENT)

    def test_paging_and_daylight_time(self, api):
        api.side_effect = [[pull(n, None) for n in range(100)],
                           [pull(101, "2026-07-02T04:15:00Z")], [{"filename": "a"}]]
        result = changelog.collect(CURRENT.replace("2026-12-20", "2026-07-01"))
        self.assertIn("2026-07-02 · #101", result)
        self.assertIn("&page=2", api.call_args_list[1].args[0])

    def test_missing_sentence_cannot_silently_disappear(self, api):
        api.side_effect = [[pull(97, "2026-12-20T05:10:00Z", "")], [{"filename": "a"}]]
        with self.assertRaisesRegex(SystemExit, "PR #97"):
            changelog.collect(CURRENT)


if __name__ == "__main__":
    unittest.main()
