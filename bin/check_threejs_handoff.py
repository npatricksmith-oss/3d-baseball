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
        page.set_default_timeout(90000)
        self.addCleanup(page.close)
        page.on("dialog", lambda dialog: dialog.accept())
        page.goto(self.launcher.url)
        page.wait_for_selector("#window-choice[open], #league:not([hidden])", state="attached")
        return page

    def game(self, practice=True):
        self.addCleanup(self.launcher.league_jobs.end, "practice")
        a = self.a
        a.click("#league")
        button(a, "Open league").click()
        button(a, "Manage in 3D" if practice else "Manage this game").click()
        a.wait_for_selector("#manager-open")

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

    def test_windup(self):
        self.game()
        a = self.a
        a.click("#hud-more")
        a.select_option("#speed", ".25")
        a.click("#toggle")
        a.wait_for_function("document.querySelector('#time').valueAsNumber > -4.85")
        a.click("#manager-open")
        self.assertLess(float(a.input_value("#time")), 0)
        a.locator('[aria-label^="Warm up "]').first.click()
        expect(a.locator('[aria-label^="Stop the warm-up "]').first).to_be_visible()
        self.assertEqual(self.launcher.league_jobs.practice.snapshot["state"]["at"], 0)
        a.reload()
        a.wait_for_selector("#manager-open")
        finish(a)
        expect(a.locator(".bug-pitches")).to_have_text("P: 0")

    def test_skip(self):
        self.game()
        a = self.a
        b = self.page(True)
        a.click("#hud-more")
        held = []
        a.route("**/league", lambda r: held.append(r) if r.request.post_data_json["action"] == "next" else r.continue_())
        with a.expect_request(lambda r: r.url.endswith("/league") and r.post_data_json["action"] == "next"):
            a.select_option("#skip", index=1)
        button(a, "Stop here").wait_for()
        game = self.launcher.league_jobs.practice
        self.assertEqual(game.snapshot["state"]["auto"], "end")
        b.click("#take-over")
        b.wait_for_selector("#manager-open")
        self.assertEqual(game.snapshot["state"]["auto"], "off")
        held[0].abort()
        button(a, "Take back").wait_for()
        self.assertEqual(a.locator("#plays option").count(), 0)

    def test_retry(self):
        self.game()
        b = self.page(True)
        self.assertEqual(b.locator("#plays option").count(), 0)
        expect(b.locator("#window-title")).to_have_text("Game is open in another window")
        b.route("**/league", lambda route: route.abort(), times=1)
        b.click("#take-over")
        button(b, "Retry").wait_for()
        # A slow first draw must not run ahead of the launcher lookup or hide Retry.
        b.evaluate("() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))")
        expect(b.locator("#clock")).to_have_text("")
        button(b, "Retry").click()
        b.wait_for_selector("#manager-open")
        b.wait_for_selector("#window-choice", state="hidden")
        expect(b.locator("#league")).to_have_text("Back to Hub")
        b.click("#hud-more")
        b.click("#league")
        b.wait_for_selector("#hub[open]")
        self.assertIsNone(self.launcher.league_jobs.practice)

    def test_reconnect_during_retry(self):
        a = self.a
        a.route("**/league", lambda route: route.abort(), times=1)
        a.reload()
        button(a, "Retry").wait_for()
        a.route("**/control", lambda route: route.abort(), times=3)
        for _ in range(3):
            a.wait_for_event("requestfailed", predicate=lambda r: r.url.endswith("/control"))
        with a.expect_response(lambda r: r.url.endswith("/control") and r.ok):
            pass
        expect(button(a, "Retry")).to_be_visible()
        button(a, "Retry").click()
        expect(a.locator("#clock")).not_to_have_text("")

    def test_lost_comment_reply(self):
        a = self.a
        report = dict(number=12, title="Report", note="Note", moment="", pictures=[], comments=[])
        def reports(route):
            request = route.request.post_data_json
            if request["action"] == "comment":
                report["comments"].append(dict(body=request["text"], author="Player"))
                return route.abort()
            route.fulfill(json={"reports": [report]} if request["action"] == "list" else report)
        a.route("**/reports", reports)
        if not a.is_visible("#reports"):
            a.click("#hud-more")
        a.click("#reports")
        a.click(".report-row")
        a.fill("#report-comment", "Check the throw")
        button(a, "Add comment").click()
        expect(a.locator(".report-comment")).to_contain_text("Check the throw")
        expect(a.locator("#report-comment")).to_have_value("")
        self.assertEqual(len(report["comments"]), 1)

    def test_reports(self):
        a = self.a
        report = dict(number=12, title="Report", note="Note", moment="", pictures=[], comments=[])
        def reports(route):
            request = route.request.post_data_json
            route.fulfill(json={"reports": [report]} if request["action"] == "list" else report)
        a.route("**/reports", reports)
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
        button(a, "Take back").click()
        a.wait_for_selector("#league")
        edit()
        for field, saved in zip(fields, ("", "Report", "Note", "")):
            expect(a.locator("#report-" + field)).to_have_value(saved)

    def test_note(self):
        a = self.a
        a.keyboard.press("f")
        a.fill("#flag-note", "Unsent")
        b = self.page(True)
        b.click("#take-over")
        b.wait_for_selector("#window-choice", state="hidden")
        button(a, "Take back").click()
        a.wait_for_selector("#league")
        a.keyboard.press("f")
        expect(a.locator("#flag-note")).to_have_value("")

    def test_copied_note(self):
        a = self.a
        a.keyboard.press("f")
        a.fill("#flag-note", "Old note")
        with a.expect_popup() as popup:
            a.evaluate("window.open(location.href); void 0")
        b = popup.value
        self.addCleanup(b.close)
        a.click("#flag-cancel")
        b.click("#take-over")
        b.wait_for_selector("#league")
        b.keyboard.press("f")
        expect(b.locator("#flag-note")).to_have_value("")

    def test_sent_flag(self):
        a = self.a
        a.keyboard.press("f")
        a.fill("#flag-note", "Queued note")
        a.locator("#flag-picture").uncheck()
        attempts = []
        def send(route):
            attempts.append(route)
            response = route.fetch()
            self.assertTrue(response.ok)
            if len(attempts) == 1:
                # Reload while the launcher has it but the page is still waiting.
                a.evaluate("window.flagAccepted = true")
            else:
                route.fulfill(response=response)
        a.route("**/flag", send)
        a.click("#flag-send")
        a.wait_for_function("window.flagAccepted")
        with a.expect_response(lambda r: r.url.endswith("/flag") and r.ok):
            a.reload()
        a.wait_for_selector("#league")
        attempts[0].abort()
        self.assertEqual(len(attempts), 2)
        self.assertEqual(len({r.request.post_data_json["id"] for r in attempts}), 1)
        self.assertEqual(sum(p["note"] == "Queued note" for p in app.list_saved_plays()), 1)
        a.keyboard.press("f")
        expect(a.locator("#flag-note")).to_have_value("")

    def test_lineup(self):
        a = self.a
        def lineup():
            a.click("#league")
            button(a, "Open league").click()
            a.locator("#hub-tabs").get_by_text("Lineups", exact=True).click()
            button(a, "Edit lineups").click()
            return a.locator(".lineup-order li").first
        first = lineup()
        original = first.text_content()
        first.locator('[data-control$="down"]').click()
        expect(first).not_to_have_text(original)
        b = self.page(True)
        warning = "Anything unsaved in the other window will be lost."
        expect(b.locator("#window-choice")).to_contain_text(warning)
        b.click("#take-over")
        button(a, "Take back").wait_for()
        expect(a.locator("#window-choice")).to_contain_text(warning)
        button(a, "Take back").click()
        expect(lineup()).to_have_text(original)

    def test_lost_practice_reply(self):
        a = self.a
        def drop(route):
            if route.request.post_data_json["action"] != "practice":
                return route.continue_()
            self.assertTrue(route.fetch(timeout=90000).ok)
            route.abort()
        a.route("**/league", drop)
        self.game()
        expect(a.locator("#league")).to_have_text("Back to Hub")
        a.click("#league")
        a.wait_for_selector("#hub[open]")
        self.assertIsNone(self.launcher.league_jobs.practice)

    def test_disconnect(self):
        a = self.a
        a.keyboard.press("f")
        a.fill("#flag-note", "Still editing")
        with a.expect_event("requestfailed", predicate=lambda r: r.url.endswith("/control")):
            a.route("**/control", lambda r: r.abort(), times=1)
        with a.expect_response(lambda r: r.url.endswith("/control") and r.ok):
            pass
        expect(a.locator("#window-choice")).not_to_be_visible()
        expect(a.locator("#flag-note")).to_have_value("Still editing")
        a.click("#flag-cancel")
        a.click("#toggle")
        a.route("**/control", lambda r: r.abort())
        button(a, "Try again").wait_for(timeout=12000)
        expect(a.locator("#window-title")).to_have_text("Lost connection to the launcher")
        expect(a.locator("#toggle")).to_have_attribute("data-state", "paused")
        a.unroute("**/control")
        a.wait_for_selector("#window-choice", state="hidden")
        expect(a.locator("#toggle")).to_have_attribute("data-state", "playing")
        a.route("**/control", lambda r: r.abort())
        b = self.page(True)
        b.click("#take-over")
        button(a, "Try again").wait_for(timeout=12000)
        a.unroute("**/control")
        button(a, "Take back").wait_for()
        self.assertEqual(a.locator("#plays option").count(), 0)

    def test_restart(self):
        with self.launcher.save_lock:
            self.launcher.controller = None
            self.launcher.window_id = secrets.token_hex(8)
        button(self.a, "Open game").wait_for(timeout=15000)
        expect(self.a.locator("#window-title")).to_have_text("The launcher restarted")
        button(self.a, "Open game").click()
        self.a.wait_for_selector("#league")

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
