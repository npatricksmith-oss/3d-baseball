"""Focused Playback checks for the viewer controls. Needs npm ci, Playwright and Chromium."""
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from playwright.sync_api import expect, sync_playwright

import threejs_launcher as app


WIDE = {"width": 1366, "height": 768}
PHONE = {"width": 390, "height": 844}


class Playback(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        work = tempfile.TemporaryDirectory()
        cls.addClassCleanup(work.cleanup)
        app.STATE = Path(work.name)
        app.SAVED = app.STATE / "saved-games"
        session = app.Session(open_browser=False)
        cls.addClassCleanup(session.stop)
        # Test the real controls and game clock without compiling WebGL shaders
        # on every reload. Only the renderer is replaced in this temporary build.
        source = app.STATE / "viewer"
        source.mkdir()
        for item in app.THREE.iterdir():
            if item.name not in ("scene.js", "main.js", "index.html"):
                (source / item.name).symlink_to(item)
        for name in ("main.js", "index.html"):
            shutil.copyfile(app.THREE / name, source / name)
        (source / "scene.js").write_text("export const createViewer = () => () => () => {}")
        with patch.object(app, "THREE", source):
            cls.url = session.new_game("", mode=app.WHOLE)
        pw = sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.page = self.browser.new_page(viewport=WIDE, has_touch=True)
        self.addCleanup(self.page.close)
        self.page.set_default_timeout(120000)
        self.find = self.page.locator
        self.playback = self.find("#hud-more")
        self.panel = self.find("#play-tools")
        self.page.goto(self.url)
        self.find("#replay-alert").wait_for(state="hidden")

    def test_wide(self):
        self.find("#toggle").click()
        self.playback.click()
        expect(self.find("#toggle")).to_have_text("Play")
        expect(self.find("#time")).to_be_focused()
        self.page.keyboard.press("Space")
        expect(self.find("#toggle")).to_have_text("Pause")
        expect(self.panel).to_be_visible()
        self.page.keyboard.press("Space")
        self.find('[data-move="next"]').click()
        expect(self.panel).to_be_visible()
        self.find("#view").select_option("action")
        expect(self.panel).to_be_visible()
        self.find("#cues button").first.click()
        expect(self.panel).to_be_visible()
        self.find("#ratings-toggle").click()
        expect(self.panel).to_be_visible()
        expect(self.find("#ratings")).to_be_visible()
        field = self.find("body > canvas").bounding_box()
        ratings = self.find("#ratings").bounding_box()
        self.assertLess(ratings["y"] + ratings["height"], field["y"] + field["height"] * 2 / 3)
        self.find("#settings").click()
        self.page.keyboard.press("Escape")
        expect(self.find("#settings-dialog")).to_be_hidden()
        expect(self.panel).to_be_visible()
        self.page.keyboard.press("Escape")
        expect(self.panel).to_be_hidden()
        expect(self.playback).to_be_focused()

    def test_next_pitch(self):
        self.playback.click()
        self.find("#speed").select_option("4")
        plays = self.find("#plays")
        before = plays.input_value()
        self.find("#toggle").click()
        expect(plays).not_to_have_value(before, timeout=60000)
        expect(self.panel).to_be_visible()

    def test_reload(self):
        self.playback.click()
        self.page.reload()
        self.find("#replay-alert").wait_for(state="hidden")
        expect(self.panel).to_be_visible()
        expect(self.find("#play-tools :focus")).to_have_count(0)
        self.playback.click()
        self.page.reload()
        self.find("#replay-alert").wait_for(state="hidden")
        expect(self.panel).to_be_hidden()

    def test_phone(self):
        self.page.set_viewport_size(PHONE)
        for action in (self.find("#toggle").tap, self.find('[data-move="next"]').tap,
                       lambda: self.find("#view").select_option("birds-eye")):
            self.playback.tap()
            expect(self.panel).to_be_visible()
            action()
            expect(self.panel).to_be_hidden()

    def test_resize(self):
        self.playback.click()
        self.find("#toggle").click()
        self.page.set_viewport_size({"width": 1100, "height": 500})
        expect(self.panel).to_be_hidden()
        self.playback.tap()
        self.find("#toggle").tap()
        expect(self.panel).to_be_hidden()
        self.page.set_viewport_size(WIDE)
        expect(self.panel).to_be_visible()
        expect(self.find("#toggle")).to_have_text("Pause")
        expect(self.find("#toggle")).to_be_focused()


if __name__ == "__main__":
    unittest.main()
