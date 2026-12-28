"""Opt-in real check of the Saved plays window. Requires Python Playwright, Chromium and npm ci."""
import json
import os
import shutil
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

import threejs_launcher as app

PAIRS = app.ROOT / "saved-plays"


def walkthrough(page, session, errors):
    folder = os.getenv("BB_SAVED_PLAY_SCREENSHOTS")
    window, note, where = (page.locator(name) for name in ("#saved-plays-dialog", "#saved-note", "#reel-where"))
    rows, find = window.locator("ol button"), page.locator("#saved-plays-find")

    def screenshot(name):
        if folder:
            page.wait_for_timeout(400)
            page.screenshot(path=str(Path(folder) / f"{name}.png"))

    def playback():
        if not page.locator("#play-tools").is_visible():
            page.locator("#hud-more").click()
        expect(page.locator("#time")).to_be_visible()

    def open_window():
        playback()
        page.locator("#saved-plays").click()
        expect(window).to_be_visible()

    page.goto(session.url)
    expect(page.locator("#toggle")).to_be_enabled(timeout=60000)
    page.locator("#view").select_option("action")
    playback()
    # A real movement away from the initial selection, independent of the play.
    page.locator("#plays").press("End")
    page.locator("#speed").select_option(".5")
    if page.locator("#toggle").inner_text() == "Pause":
        page.locator("#toggle").click()
    expect(page.locator("#toggle")).to_have_text("Play")

    # The fielder of the close-up is a part of the place too.
    page.locator("#fielder-toggle").click()
    page.locator("#fielder-pick").select_option(index=3)

    def place():
        return [page.input_value(name) for name in ("#plays", "#view", "#fielder-pick", "#speed")] + [
            page.locator(name).inner_text() for name in ("#clock", "#seed")]

    game = place()
    # Flag this moment, so that the list has a play of the newer kind too.
    playback()
    page.locator("#flag").click()
    page.locator("#flag-note").fill("A play flagged by the check.")
    page.locator("#flag-send").click()
    expect(page.locator("#flag-toast")).not_to_contain_text("Sending", timeout=60000)

    recorded = sorted(path.stem for path in PAIRS.glob("*.timeline") if path.with_suffix(".toml").is_file())
    assert recorded, "There are no saved plays to check."
    open_window()
    expect(rows).to_have_count(len(recorded) + 1)
    expect(rows.first).to_contain_text("A play flagged by the check.")
    screenshot("list")
    words = rows.last.locator("span").inner_text().split()[:2]
    find.fill(" ".join(words))
    assert 1 <= rows.count() <= len(recorded)
    screenshot("find")
    find.fill("no play has these words at all")
    expect(rows).to_have_count(0)
    find.fill("")

    # From one play directly to the next. Nothing of the last one may stay. A software-drawn page
    # takes about 8 seconds for a play, so only some are opened unless all are asked for.
    # saved-play.test.js reads every one.
    step = 1 if os.getenv("BB_ALL_SAVED_PLAYS") else len(recorded) // 6 + 1
    seen = []
    for number in range(1, len(recorded) + 1, step):
        if not window.is_visible():
            open_window()
            expect(rows).to_have_count(len(recorded) + 1)
        row = rows.nth(number)
        about, row_note = row.locator("small").inner_text(), row.locator("span").inner_text()
        row.click(timeout=90000)  # Loading the park can take several seconds in software.
        expect(window).to_be_hidden(timeout=30000)
        expect(where).to_have_text("Saved play")
        assert note.locator("#saved-about").inner_text().split(" · ")[:2] == about.split(" · ")[:2]
        assert note.locator("#saved-words").inner_text() == row_note
        assert about.split(" · ")[0].upper() in page.locator("#seed").inner_text().upper()
        assert page.input_value("#view") == "broadcast" and page.input_value("#speed") == "1"
        assert page.locator("#plays option").count() == 1
        assert page.locator("#saved-moment").is_hidden() and page.locator("#stats").is_hidden()
        seen.append(note.inner_text())
        screenshot(f"play-{number}")
        assert not errors, errors
    assert len(set(seen)) == len(seen)

    # It stops at its end and can be watched again.
    playback()
    page.locator("#speed").select_option("10")
    if page.locator("#toggle").inner_text() == "Play":
        page.locator("#toggle").click()
    expect(page.locator("#toggle")).to_have_text("Replay", timeout=60000)
    screenshot("end")
    # At 10× the play can finish before the browser returns from the click.
    # Observe the actual transition, then check that playback stops again.
    toggle = page.locator("#toggle")
    started = toggle.evaluate_handle("""button => {
        const state = {}
        button.addEventListener('click', () => {
            state.label = button.textContent
            state.playback = button.dataset.state
        }, { once: true })
        return state
    }""")
    toggle.click()
    assert started.json_value() == {"label": "Pause", "playback": "playing"}
    expect(toggle).to_have_text("Replay", timeout=60000)
    # Replay at normal speed too. The clock must move away from the end.
    toggle.press("1")
    expect(page.locator("#speed")).to_have_value("1")
    end = page.locator("#clock").inner_text()
    toggle.click()
    expect(toggle).to_have_text("Pause")
    expect(page.locator("#clock")).not_to_have_text(end)

    # The flagged play goes to the moment and the camera of the flag.
    open_window()
    rows.first.click()
    expect(page.locator("#saved-moment")).to_be_visible(timeout=30000)
    page.locator("#saved-moment").click()
    expect(page.locator("#clock")).to_have_text(game[4])
    playback()
    expect(page.locator("#fielder-pick")).to_be_visible()
    assert page.input_value("#fielder-pick") == game[2]
    page.locator("#fielder-pick").select_option(index=5)
    screenshot("flagged-moment")

    page.locator("#reel-end").click()
    expect(note).to_be_hidden()
    assert place() == game, (place(), game)

    # The two files of a play, chosen from the disk. One without the other gives the reason.
    open_window()
    pair = PAIRS / recorded[0]
    page.locator("#saved-plays-files").set_input_files([f"{pair}.toml"])
    expect(page.locator("#saved-plays-status")).to_contain_text("Choose both files")
    page.locator("#saved-plays-files").set_input_files([f"{pair}.timeline", f"{pair}.toml"])
    expect(window).to_be_hidden(timeout=30000)
    expect(where).to_have_text("Saved play")
    page.set_viewport_size({"width": 390, "height": 780})
    screenshot("phone")
    page.set_viewport_size({"width": 1180, "height": 780})
    page.locator("#reel-end").click()
    assert place() == game

    # The launcher's own file of a play has the next play too. It stops after the first.
    whole = json.loads(next(app.SAVED.glob("*/replay.json")).read_text())
    kept = app.STATE / "one-play.json"
    kept.write_text(json.dumps(dict(whole, plays=whole["plays"][:2])))
    open_window()
    page.locator("#saved-plays-files").set_input_files([str(kept)])
    expect(window).to_be_hidden(timeout=30000)
    expect(where).to_have_text("Saved play")
    assert page.locator("#plays option:not([hidden])").count() == 1
    playback()
    page.locator("#speed").select_option("10")
    if page.locator("#toggle").inner_text() == "Play":
        page.locator("#toggle").click()
    expect(page.locator("#toggle")).to_have_text("Replay", timeout=60000)
    assert page.input_value("#plays") == "0"
    page.locator("#reel-end").click()
    assert place() == game
    assert not errors, errors
    print(f"Watched {len(seen)} of {len(recorded)} saved plays and one flagged play, and went back to the game.")


def main():
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        app.STATE = Path(tmp)
        app.SAVED = Path(tmp) / "saved-games"
        # The check must not send a report to GitHub.
        app.threejs_flags.file_issue = lambda *_, **__: (None, "This is only a check.")
        session = app.Session(open_browser=False)
        try:
            session.new_game("42")
            browser = pw.chromium.launch(executable_path=shutil.which("chromium"), headless=True,
                                         args=["--enable-unsafe-swiftshader"])
            page = browser.new_page(viewport={"width": 1180, "height": 780},
                                    device_scale_factor=2 if os.getenv("BB_SAVED_PLAY_SCREENSHOTS") else 1)
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            try:
                walkthrough(page, session, errors)
            finally:
                if folder := os.getenv("BB_SAVED_PLAY_SCREENSHOTS"):
                    page.screenshot(path=str(Path(folder) / "last.png"))
                browser.close()
        finally:
            session.stop()


if __name__ == "__main__":
    main()
