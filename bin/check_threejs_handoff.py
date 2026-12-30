"""Opt-in two-window checks with Chromium, temporary games and the real launcher.

The controls, playback clock and scoreboard run normally. Skip drawing the 3D field
so these checks also run on machines without a GPU.
"""
import secrets
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from playwright.sync_api import expect, sync_playwright

import threejs_launcher as app


def button(page, text):
    return page.get_by_role("button", name=text, exact=True)


def finish(page):
    page.locator("#time").evaluate("e => { e.value = e.max; e.dispatchEvent(new Event('input')) }")


class Handoff(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root = Path(cls.enterClassContext(tempfile.TemporaryDirectory()))
        cls.enterClassContext(patch.multiple(app, STATE=root / "state", SAVED=root / "saved"))
        cls.enterClassContext(patch.object(app.threejs_flags, "send_record", return_value=None))
        cls.enterClassContext(patch.object(app.threejs_reports, "gh", side_effect=AssertionError))
        cls.launcher = app.Session(print, open_browser=False)
        cls.addClassCleanup(cls.launcher.stop)
        viewer = shutil.copytree(app.THREE, root / "viewer", ignore=shutil.ignore_patterns("node_modules", "dist"))
        (viewer / "node_modules").symlink_to(app.THREE / "node_modules", target_is_directory=True)
        (viewer / "scene.js").write_text("export const createViewer = () => () => () => {}")
        with patch.object(app, "THREE", viewer):
            cls.launcher.new_game("42")
        key = cls.launcher.controller = secrets.token_hex(16)
        view = cls.launcher.league(dict(action="create", name="Ballpark", seed="21", history="none"), key)
        cls.launcher.league(dict(action="club", name="Ballpark", revision=view["revision"],
                                 club=view["nextGames"][0]["away"]), key)
        pw = cls.enterClassContext(sync_playwright())
        cls.browser = pw.chromium.launch(executable_path=shutil.which("chromium"), headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.launcher.controller = None
        self.a = self.page()
        self.a.wait_for_selector("#league")

    def page(self, phone=False):
        size = (390, 844) if phone else (1440, 900)
        page = self.browser.new_page(viewport=dict(zip(("width", "height"), size)))
        page.set_default_timeout(150000)
        self.addCleanup(page.close)
        page.on("dialog", lambda dialog: dialog.accept())
        page.goto(self.launcher.url)
        page.wait_for_selector("#plays option", state="attached")
        return page

    def game(self, practice=True):
        self.addCleanup(self.launcher.league_jobs.end, "practice")
        a = self.a
        a.click("#league")
        button(a, "Open league").click()
        button(a, "Manage in 3D" if practice else "Manage this game").click()
        a.wait_for_selector("#manager-open")

    def watch(self):
        b = self.page(True)
        button(b, "Watch").click()
        expect(b.locator("#league")).to_have_text("Back to Hub", timeout=90000)
        return b

    def test_league(self):
        # Use a copy so the practice checks always open the untouched league.
        path = app.STATE / "threejs-leagues" / "Ballpark.bbl"
        backup = path.read_bytes()
        self.addCleanup(path.write_bytes, backup)
        self.game(False)
        a = self.a
        finish(a)
        expect(a.locator(".bug-pitches")).not_to_have_text("P: 0")
        a.click("#manager-open")
        button(a, "Careful").click()
        expect(button(a, "Careful")).to_have_attribute("aria-pressed", "true")
        b = self.page()
        b.click("#take-over")
        b.click("#manager-open")
        button(b, "Take").click()
        expect(button(b, "Take")).to_have_attribute("aria-pressed", "true")
        b.click("#league")
        with b.expect_response(lambda r: r.url.endswith("/league") and r.request.post_data_json["action"] == "manage") as result:
            button(b, "Go on in 3D").click()
        saved = result.value.json()
        self.assertNotIn("changed", saved)
        self.assertEqual(saved["state"]["at"], 1)
        self.assertEqual(saved["state"]["tactics"]["running"], "careful")
        self.assertEqual(saved["state"]["tactics"]["batting"], "take")
        expect(b.locator("#manager-open")).to_be_visible()

    def test_withdrawn(self):
        self.game()
        self.a.click("#manager-open")
        self.a.locator('[aria-label^="Warm up "]').first.click()
        expect(self.a.locator('[aria-label^="Stop the warm-up "]').first).to_be_visible()
        b = self.watch()
        finish(b)
        b.evaluate("() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))")
        self.assertEqual(b.locator(".bug-pitches").text_content(), "P: 0")

    def test_watch(self):
        self.game()
        finish(self.a)
        expect(self.a.locator(".bug-pitches")).not_to_have_text("P: 0")
        b = self.watch()
        finish(b)
        expect(b.locator(".bug-pitches")).not_to_have_text("P: 0")
        self.assertEqual(b.locator(".inning-number").text_content(), self.a.locator(".inning-number").text_content())
        self.assertNotIn("Final", b.locator(".bug-sr-score").text_content())
        expect(b.locator("#toggle")).to_have_text("Latest pitch")
        self.assertTrue(b.locator("#toggle").evaluate("e => e.getBoundingClientRect().right <= innerWidth"))

    def test_retry(self):
        self.game()
        b = self.watch()
        b.route("**/league", lambda route: route.abort(), times=1)
        b.locator("#take-control").evaluate("e => e.click()")
        button(b, "Retry").click(timeout=15000)
        b.wait_for_selector("#window-choice", state="hidden")
        expect(b.locator("#league")).to_have_text("Back to Hub")
        expect(b.locator("#manager")).not_to_have_attribute("hidden", "")
        self.assertIsNotNone(self.launcher.league_jobs.practice)
        b.click("#hud-more")
        b.click("#league")
        b.wait_for_selector("#hub[open]")
        self.assertIsNone(self.launcher.league_jobs.practice)

    def test_reports(self):
        a = self.a
        report = dict(number=12, title="Report", note="Note", moment="", pictures=[], comments=[])
        a.route("**/reports", lambda r: r.fulfill(json={"reports": [report]} if
                r.request.post_data_json["action"] == "list" else report))
        def edit():
            if not a.is_visible("#reports"):
                a.click("#hud-more")
            a.click("#reports")
            a.click(".report-row")
        edit()
        fields = ("comment", "title", "note", "caption")
        for field in fields:
            a.fill("#report-" + field, "draft " + field)
        b = self.page()
        b.click("#take-over")
        button(a, "Watch").click()
        with a.expect_navigation():
            self.launcher.id = secrets.token_hex(8)
        a.wait_for_selector("#plays option", state="attached")
        if a.locator("#window-choice").is_visible():
            button(a, "Watch").click()
        edit()
        for field in fields:
            expect(a.locator("#report-" + field)).to_have_value("draft " + field)

    def test_flag(self):
        a = self.a
        a.evaluate("() => { Object.defineProperty(window, 'sessionStorage', { get() { throw Error('blocked') } }) }")
        a.keyboard.press("f")
        a.fill("#flag-note", "Unsent")
        where = a.inner_text("#flag-where")
        a.reload()
        a.wait_for_selector("#league")
        a.keyboard.press("f")
        expect(a.locator("#flag-note")).to_have_value("Unsent")
        self.assertEqual(a.inner_text("#flag-where"), where)

    def test_reconnect(self):
        a = self.a
        a.evaluate("""() => { for (const key of ['sessionStorage','localStorage','indexedDB'])
            Object.defineProperty(window, key, { get() { throw Error('blocked') } }) }""")
        a.keyboard.press("f")
        a.fill("#flag-note", "Keep me")
        a.locator("#flag-picture").uncheck()
        self.launcher.window_id = self.launcher.id = secrets.token_hex(8)
        self.launcher.controller = None
        button(a, "Keep watching").click()
        a.click("#flag-send")
        expect(a.locator("#flag-toast")).to_contain_text("control")
        a.locator("#take-control").evaluate("e => e.click()")
        a.wait_for_function("document.querySelector('#take-control').hidden", timeout=30000)
        self.assertTrue(any(item["note"] == "Keep me" for item in app.list_saved_plays()))

    def test_loading(self):
        a = self.a
        a.click("#league")
        button(a, "Open league").wait_for()
        held = []
        a.route("**/league", lambda route: held.append(route))
        button(a, "Open league").click()
        a.click("#hub-close")
        a.click("#settings")
        selects = a.locator("#settings-body select")
        for index in range(2):
            selects.nth(index).select_option(index=index + 1)
        a.click(".settings-start")
        self.assertTrue(held)
        expect(a.locator(".settings-status")).to_contain_text("loading the league")
        held[0].continue_()


if __name__ == "__main__":
    unittest.main()
