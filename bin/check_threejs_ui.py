"""Opt-in keyboard and touch checks on the real launcher. Needs npm ci, Playwright and Chromium."""
import shutil
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

import threejs_launcher as app


def walkthrough(page):
    find = page.locator
    keys = page.keyboard
    errors, prompts = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def confirm(dialog):
        prompts.append(dialog.message)
        if dialog.message.startswith("Make "):
            dialog.accept()
        else:
            dialog.dismiss()

    def button(name, root=page):
        return root.get_by_role("button", name=name, exact=True)

    def destination(name):
        find("#hub-menu").tap()
        button(name, find("#hub-tabs")).tap()
        expect(find("#hub-title")).to_have_text(name)
        expect(find("#hub-menu")).to_have_attribute("aria-expanded", "false")

    def fits(*selectors):
        for selector in selectors:
            assert find(selector).evaluate("e => e.scrollWidth <= e.clientWidth"), selector

    # Compare the text itself. Right-aligned text can shift inside two identical cells.
    def left(selector):
        return find(selector).evaluate("""element => {
            const range = document.createRange()
            range.selectNodeContents(element)
            return range.getBoundingClientRect().left
        }""")

    def fits_vertically(*selectors):
        for selector in selectors:
            ok, detail = find(selector).evaluate("""element => {
                const style = getComputedStyle(element)
                const text = element.textContent?.trim() ?? ''
                if (style.display === 'none' || style.visibility === 'hidden' || !text) {
                    return [true, 'empty/hidden']
                }
                const box = element.getBoundingClientRect()
                const range = document.createRange()
                range.selectNodeContents(element)
                const rect = range.getBoundingClientRect()
                const fontSize = parseFloat(style.fontSize) || 0
                const trim = style.textBoxTrim || 'none'
                const issues = []
                if (element.scrollHeight > element.clientHeight + 0.5) {
                    issues.push(`scrollHeight ${element.scrollHeight} > clientHeight ${element.clientHeight}`)
                }
                if (trim !== 'none') {
                    issues.push(`textBoxTrim=${trim}`)
                }
                if (box.height < fontSize * 1.15) {
                    issues.push(`height ${box.height.toFixed(1)} < 1.15*fontSize ${(fontSize * 1.15).toFixed(1)}`)
                }
                if (rect.bottom > box.bottom + 0.5 || rect.top < box.top - 0.5) {
                    issues.push(`text [${rect.top.toFixed(1)}, ${rect.bottom.toFixed(1)}] outside [${box.top.toFixed(1)}, ${box.bottom.toFixed(1)}]`)
                }
                return [issues.length === 0, issues.join('; ')]
            }""")
            assert ok, f"{selector}: {detail}"

    page.on("dialog", confirm)
    expect(find("#league")).to_be_visible()
    find("#view").select_option("birds-eye")
    for selector in ("#time", "#clock", "#plays", "#cues", "#fielder-toggle", "#flag"):
        expect(find(selector)).to_be_hidden()
    button("Playback").press("Enter")
    expect(find("#time")).to_be_focused()
    keys.press("f")
    expect(find("#flag-note")).to_be_focused()
    keys.press("Escape")
    expect(find("#flag-dialog")).to_be_hidden()
    expect(find("#time")).to_be_visible()
    find("#speed").select_option("1")
    find("#time").press("ArrowRight")
    expect(find("#time")).not_to_have_value("0")
    keys.press("Space")
    expect(find("#toggle")).to_have_text("Pause")
    keys.press("Space")
    expect(find("#toggle")).to_have_text("Play")
    expect(find("#speed")).to_have_value("1")
    restore = {key: find(key).input_value() for key in ("#view", "#speed", "#plays", "#time")}
    print("Paused, played and sought with the keyboard.")

    page.set_viewport_size({"width": 320, "height": 568})
    find("#hud-more").tap()
    fits("#controls", "main")
    expect(find("#time")).to_be_visible()
    expect(find("#fielder-toggle")).to_be_visible()
    keys.press("Escape")
    expect(find("#hud-more")).to_be_focused()
    button("Playback").tap()
    find("#fielder-toggle").tap()
    find("#fielder-pick").select_option(label="Catcher")
    expect(find("#fielder-pick")).to_be_hidden()
    expect(find("#fielder-toggle")).to_have_attribute("aria-pressed", "true")
    find("#toggle").press("c")
    expect(find("#fielder-toggle")).to_have_attribute("aria-pressed", "false")
    button("Playback").tap()
    find("#extra-tools summary").tap()
    fits("#controls", "#play-tools", "main")
    find("#lighting").select_option("night")
    find("#lighting").select_option("day")
    find("#view").select_option("action")
    expect(find("#hud-more")).to_have_attribute("aria-expanded", "false")
    find("#view").select_option(restore["#view"])
    find("#hud-more").tap()
    find("#league").tap()
    page.get_by_label("League name").fill("Touch check")
    page.get_by_label("History before Season 1").select_option("none")
    with page.expect_response(lambda r: r.url.endswith("/league") and r.request.post_data_json["action"] == "create") as created:
        button("Create league").tap()
    # Take the field so the starter must finish his first batter.
    club = min(game["home"] for game in created.value.json()["nextGames"])
    button("Choose My club").tap()
    page.get_by_role("combobox", name="My club", exact=True).select_option(str(club))
    button("Save club").tap()
    expect(button("Manage this game")).to_be_visible()
    find("#hub-menu").tap()
    keys.press("Escape")
    expect(find("#hub-menu")).to_be_focused()
    destination("My club")
    expect(find(".team-overview")).to_contain_text("Cap room")
    destination("Roster")
    page.get_by_label("Show players").select_option("Active pitchers")
    pitchers = find("[data-roster]:visible")
    expect(pitchers).to_have_count(1)
    button("Age", pitchers).tap()
    ages = [int(age) for age in pitchers.locator("tbody td:nth-child(3)").all_inner_texts()]
    assert ages and ages == sorted(ages)
    closer = pitchers.locator("tbody tr").filter(has=page.get_by_role("cell", name="Closer", exact=True))
    name = closer.get_by_role("button")
    name.press("Enter")
    card = find("[data-player-card]")
    expect(card).to_contain_text(name.inner_text())
    expect(find("#hub-content")).not_to_have_attribute("inert", "")
    expect(button("Close", card)).to_be_focused()
    keys.press("Enter")
    expect(card).to_be_hidden()
    expect(name).to_be_focused()
    fits("#hub", "#hub-content")
    button("Call up a player").tap()
    expect(page.get_by_label("Call up from the farm")).to_be_focused()
    expect(button("Make the move")).to_be_disabled()
    print("Opened and closed both menus. Filtered and sorted pitchers, inspected the closer and returned to his row.")

    destination("Hub")
    with page.expect_response(lambda r: r.url.endswith("/league") and r.request.post_data_json["action"] == "manage") as opened:
        button("Manage this game").tap()
    recording = opened.value.json()["recording"]
    weather = recording["park"]["weather"]
    expect(find("#league")).to_have_text("Back to Hub")
    expect(find("#weather")).to_be_hidden()
    assert "#" not in find("#scoreboard").text_content()
    play, = recording["plays"]
    pitch = play["pitch"]
    slot = play["batter"] & 255
    surname = pitch["batter"].split(" ", 1)[-1]
    expect(find(".bug-footer .role")).to_have_text(["Batter", "Pitcher"])
    expect(find(".bug-batter")).to_have_text(f"{slot}. {surname}")
    expect(find(".bug-batter-about")).to_have_text(pitch["batterPosition"])
    page.evaluate("document.fonts.ready")
    fits(".bug-footer div:first-child .role", ".bug-footer div:last-child .role",
         ".bug-batter-about", ".bug-pitcher-count")
    fits_vertically(".bug-footer div:first-child .role", ".bug-footer div:last-child .role",
                    ".bug-batter", ".bug-pitcher", ".bug-batter-about", ".bug-batter-day",
                    ".bug-pitcher-count", ".bug-velocity", ".bug-pitch-type")
    assert abs(left(".bug-batter-about") - left(".bug-pitcher-count")) < 0.5
    expect(find(".bug-pitches")).to_have_text("P: 0")
    page.set_viewport_size({"width": 844, "height": 390})
    find("#manager-open").tap()
    menu = find("#manager-panel")
    expect(menu).to_be_visible()
    hour, minute = divmod(weather["firstPitchMin"], 60)
    opening = f"{hour % 12 or 12}:{minute:02d} {'AM' if hour < 12 else 'PM'} · {weather['tempF']}°F"
    expect(menu.locator(".manager-conditions")).to_contain_text(opening)
    expect(find("#manager-line")).not_to_contain_text("Your pitcher")
    changes = menu.locator('button[aria-label^="Bring in "]')
    assert changes.count() and all(change.is_disabled() for change in changes.all())
    expect(menu.locator(".manager-status")).not_to_be_empty()
    menu.locator('button[aria-label^="Walk "]').tap()
    assert "intentional walk" in prompts[-1]
    button("Tactics", menu).tap()
    button("Throw strikes", menu).tap()
    expect(button("Throw strikes", menu)).to_have_attribute("aria-pressed", "true")
    fits("#manager-panel", ".manager-body", "main")
    print("Saw the pitching restriction, declined an intentional walk and gave a pitching order by touch.")

    page.set_viewport_size({"width": 1366, "height": 768})
    find("#league").click()
    button("Go on in 3D").click()
    expect(find("#league")).to_have_text("Back to Hub")
    page.set_viewport_size({"width": 320, "height": 568})
    find("#hud-more").tap()
    # The opening walk-up can precede the first highlighted moment.
    button("Setup", find("#cues")).tap()
    expect(find("#hud-more")).to_have_attribute("aria-expanded", "false")
    find("#view").select_option("broadcast-panels")
    fits("#viewer-tools", "main")
    page.set_viewport_size({"width": 1366, "height": 768})
    find("#toggle").press("s")
    expect(find("#tracking")).to_be_visible()
    keys.press("s")
    expect(find("#tracking")).to_be_hidden()
    find("#league").click()
    expect(button("Go on in 3D")).to_be_visible()
    find("#hub-close").click()
    for key, value in restore.items():
        expect(find(key)).to_have_value(value)
    assert not errors, errors
    print("Resumed, selected Broadcast · 3 Panel, toggled Tracking and returned to the paused exhibition.")


def main():
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        app.STATE = Path(tmp)
        app.SAVED = app.STATE / "saved-games"
        (app.STATE / "threejs-leagues").mkdir()
        app.threejs_flags.file_issue = lambda *_, **__: (None, "Local check.")
        session = app.Session(open_browser=False)
        try:
            session.new_game("")
            browser = pw.chromium.launch(executable_path=shutil.which("chromium"), headless=True,
                                         args=["--enable-unsafe-swiftshader"])
            try:
                page = browser.new_page(viewport={"width": 1366, "height": 768}, has_touch=True)
                page.set_default_timeout(120000)
                expect.set_options(timeout=120000)
                page.goto(session.url)
                walkthrough(page)
            finally:
                browser.close()
        finally:
            session.stop()


if __name__ == "__main__":
    main()
