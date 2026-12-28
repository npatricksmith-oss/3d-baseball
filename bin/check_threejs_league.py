"""Opt-in real launcher check. Requires Python Playwright, Chromium and npm ci."""
import fcntl
import hashlib
import json
import os
import shutil
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

import threejs_launcher as app
from threejs_files import directory


def playback(page):
    if not page.locator("#play-tools").is_visible():
        page.locator("#hud-more").click()
    expect(page.locator("#time")).to_be_visible()


def check_day(before, after):
    staff = before["pitching"]
    turns = [staff["rotation"][(staff["turn"] + k) % 5] for k in range(5)]
    starter = next(p for p in turns if p["rested"])
    assert after["day"] == before["nextDay"] and after["myClub"] == before["myClub"]
    assert before["nextGames"] and before["nextGames"] == [dict(g, runs=None) for g in after["games"]]
    clubs = {c["id"]: c for c in after["clubs"]}
    for game in after["games"]:
        for side, team in enumerate((game["away"], game["home"])):
            runs, allowed = game["runs"][side], game["runs"][1 - side]
            line = clubs[team]
            assert (line["rs"], line["ra"]) == (runs, allowed)
            assert (line["w"], line["l"]) == (int(runs > allowed), int(runs < allowed))
    assert sum(c["w"] for c in clubs.values()) == sum(c["l"] for c in clubs.values()) == len(after["games"])
    result, = [g for g in after["games"] if after["myClub"] in (g["home"], g["away"])]
    box = after["box"][int(result["home"] == after["myClub"])]
    batters = {p["id"]: p for p in box["batters"]}
    assert box["pitchers"][0]["id"] == starter["id"]
    # scouting() delegates the morning call-ups. The box has the starters
    # after those moves and any days off. The saved orders are for next time.
    def hitters(view, level):
        return {p["id"] for p in view["roster"][level] if not p["pitcher"]}

    active = hitters(after, "active")
    available = hitters(before, "active")
    if before["office"]["autoMoves"]:
        available |= hitters(before, "farm")
    assert active <= available
    starters = {}
    for batter in box["batters"]:
        starters.setdefault(batter["slot"], batter["id"])
    assert set(starters) == set(range(1, 10)) and len(set(starters.values())) == 9
    assert set(batters) <= active
    for hand in ("vsRight", "vsLeft"):
        order = after["lineup"][hand]
        assert len(order) == len({p["id"] for p in order}) == 9
        assert {p["id"] for p in order + after["lineup"]["bench"]} == active
    for order in after["lineup"].values():
        for player in order:
            line = batters.get(player["id"], {})
            assert all(player[key] == line.get(key, 0) for key in ("ab", "h", "hr", "rbi"))
    return result


def read_history(page, capture, click, screenshot, league):
    """The new league shows its hundred years. Read a front page and an interview, and save the history."""
    content = page.locator("#hub-content")
    assert league["past"] and len(league["years"]) == 100
    expect(content.locator(".past-log li").first).to_be_visible()
    screenshot("history-making")

    def follow(link):
        with capture("past") as opened:
            link.click()
        return opened.value.json()

    follow(content.get_by_role("button", name="Skip", exact=True))
    screenshot("history")
    follow(content.get_by_role("button", name="Newspapers", exact=True))
    paper = follow(content.locator(".past-list a[href^='#papere']").first)
    expect(content.locator(".paper h2")).to_have_text(paper["blocks"][0]["paper"]["head"])
    screenshot("history-newspaper")
    follow(content.get_by_role("button", name="Interviews", exact=True))
    talk = follow(content.locator(".past-list a[href^='#talk']").first)
    expect(content.locator(".past-question")).to_have_count(len(next(b for b in talk["blocks"] if b["t"] == "interview")["talk"]["lines"]))
    follow(content.get_by_role("button", name="The story", exact=True))
    page.get_by_label("Name of the history").fill("Old times")
    with capture("keep") as kept:
        click("Save this history")
    assert kept.value.json()["histories"] == ["Old times"]
    click("Hub")
    print("Read the history of the league and saved it.")


def read_news(page, capture, click, screenshot, result):
    """The day that was played has a front page. A player's name in it opens his card."""
    content = page.locator("#hub-content")
    page.locator("#hub-tabs button", has_text="News").click()  # It can count the new items too.
    with capture("past") as opened:
        click("Read the newspapers")
    month = opened.value.json()
    assert month["key"] == "news1-0" and "issue1-1" in [i["open"] for i in month["blocks"][1]["items"]]
    expect(content.get_by_role("button", name="Latest news", exact=True)).to_have_attribute("aria-pressed", "true")
    screenshot("news")
    with capture("past") as opened:
        content.locator(".past-list a[href='#issue1-1']").click()
    paper = opened.value.json()["blocks"][0]["paper"]
    expect(content.locator(".paper h2")).to_have_text(paper["head"])
    # The scores are those of the day, the watched game with them.
    best, least = max(result["runs"]), min(result["runs"])
    assert len(paper["scores"]) == 15 and any(f" {best}, " in s and f" {least}" in s for s in paper["scores"])
    screenshot("news-front-page")
    with capture("player"):
        content.locator(".paper-story a[href^='#card']").first.click()
    expect(content.locator("[data-player-card]")).to_be_visible()
    screenshot("news-player")
    click("Close")
    print("Read the front page of the day.")


def statistics(page, capture, click, screenshot, after):
    """Look at every table of the Stats screen, sort and export one, and open a player's card."""
    content = page.locator("#hub-content")

    def choose(name):
        content.get_by_role("button", name=name, exact=True).click()

    click("Stats")
    expect(content.locator(".leader-boards table").first).to_be_visible()
    screenshot("stats-leaders")
    choose("Pitch movement")  # Reads the log of every game.
    for table in ("Pitch movement", "Streaks", "Advanced pitching", "Pitching", "Advanced batting",
                  "Fielding", "Measurements", "League", "Clubs"):
        choose(table)
        expect(content.get_by_role("button", name=table, exact=True)).to_have_attribute("aria-pressed", "true")
        expect(content.locator("table").first).to_be_visible()
    expect(content.locator("tbody tr")).to_have_count(len(after["clubs"]))
    choose("Batting")
    content.get_by_label("Players").select_option(label="Everyone")
    headings = content.locator("thead th")
    hits = headings.all_inner_texts().index("H")
    headings.nth(hits).get_by_role("button").click()
    counts = [int(text) for text in content.locator(f"tbody td:nth-child({hits + 1})").all_inner_texts()]
    assert counts and counts == sorted(counts, reverse=True)
    screenshot("stats-batting")
    with page.expect_download() as download:
        click("Export CSV")
    lines = Path(download.value.path()).read_text(encoding="utf-8-sig").splitlines()
    assert len(lines) == len(counts) + 1
    leader = content.locator("tbody tr").first.get_by_role("button")
    name = leader.inner_text()
    with capture("player") as answer:
        leader.click()
    player = answer.value.json()
    assert player["name"] == name
    line, = player["detail"]["log"]  # One day has been played.
    assert line["batting"]["h"] == counts[0] and line["day"] == after["day"]
    card = page.locator("[data-player-card]")
    expect(card).to_contain_text("Batting, game by game")
    screenshot("player-card")
    card.get_by_role("button", name="Close", exact=True).click()
    expect(card).to_have_count(0)
    print("Read every statistics table, exported one and opened a player card.")


def scouting(page, capture, click, screenshot, before):
    """Read the scouts' lists and a report, order the draft board and change how well the scouts see."""
    content, status = page.locator("#hub-content"), page.locator("#hub-status")
    with capture("scouting") as answer:
        page.locator("#hub-tabs").get_by_text("Scouting", exact=True).click()
    reports = answer.value.json()
    expect(content.locator("tbody tr")).to_have_count(sum(not p["pitcher"] for p in reports["players"]))
    grades = [int(text.split()[0]) for text in content.locator("tbody td:nth-child(6)").all_inner_texts()]
    assert grades == sorted(grades, reverse=True) and grades[0] > grades[-1]
    screenshot("scouting-hitters")
    with capture("player") as answer:
        content.locator("tbody tr").first.get_by_role("button").click()
    ranges = [skill[0] for skill in answer.value.json()["scouting"]["skills"].values()]
    assert {len(r) for r in ranges} == {1, 3}  # Measured skills are exact, and the others are ranges.
    card = page.locator("[data-player-card]")
    expect(card).to_contain_text("Scouting report")
    screenshot("scouting-report")
    card.get_by_role("button", name="Close", exact=True).click()

    click("Pitchers")
    content.locator("[data-control=level]").select_option(label="Farm")
    content.locator("[data-control=age]").select_option(label="21 or younger")
    young = sum(p["pitcher"] and p["level"] == "Farm" and p["age"] <= 21 for p in reports["players"])
    expect(content.locator("tbody tr")).to_have_count(young)
    screenshot("scouting-pitchers")

    click("Draft prospects")
    content.locator("[data-control=age]").select_option(label="Any age")
    ids = [p["id"] for p in reports["prospects"]]
    expect(content.locator("tbody tr")).to_have_count(len(ids))
    for place in (0, 4, 9):
        content.locator(f"[data-control=mark{ids[place]}]").click()
    content.locator(f"[data-control=board{ids[9]}up]").click()
    content.locator(f"[data-control=board{ids[0]}off]").click()
    with capture("office") as ordered:
        click("Save draft board")
    assert ordered.value.json()["office"]["board"] == [ids[9], ids[4]]
    expect(status).to_have_text("Saved your draft board.")
    screenshot("draft-board")
    content.locator("tbody tr").first.get_by_role("button").first.click()
    expect(card).to_contain_text("Draft prospect")
    screenshot("prospect")

    click("Assistant and difficulty")
    content.get_by_label("Trades").select_option(label="I trade, and I want no offers")
    content.get_by_label("Call-ups").select_option(label="My assistant does it each day")
    content.get_by_label("Last cuts").select_option(label="My assistant does it")
    content.get_by_label("Scouting difficulty").select_option("Hard")
    screenshot("assistant")
    with capture("office") as ordered:
        click("Save")
    view = ordered.value.json()
    office = view["office"]
    assert (office["board"], office["autoTrades"], office["scouting"]) == ([ids[9], ids[4]], False, "Hard")
    assert office["autoMoves"] is True and office["offers"] is False
    assert (office["autoContracts"], office["autoSignings"], office["autoCuts"]) == (False, False, True)
    # The scouts of a harder league are less sure: the prospect's card closes, and their reports are read again.
    page.locator("#hub-tabs").get_by_text("Roster", exact=True).click()
    expect(content).to_contain_text("Active hitters")
    expect(card).to_have_count(0)
    page.locator("#hub-tabs").get_by_text("Scouting", exact=True).click()
    with capture("scouting") as answer:
        click("Hitters")
    width = lambda rows: sum(p["overall"][2] - p["overall"][1] for p in rows["players"])
    assert width(answer.value.json()) > 1.3 * width(reports)
    changed = {key for key in view.keys() | before.keys() if view.get(key) != before.get(key)}
    # An assistant who makes the call-ups tells of this week's.
    assert changed <= {"revision", "office", "roster", "alerts"}, changed
    print("Read the scouts' reports, ordered the draft board and changed the scouting difficulty.")
    return view


def front_office(page, capture, click, screenshot, before):
    """Read the contracts, ask for a trade until the other club says yes, make it, then sign a free agent."""
    content, status = page.locator("#hub-content"), page.locator("#hub-status")
    mine = before["myClub"]
    with capture("market") as answer:
        page.locator("#hub-tabs").get_by_text("Front office", exact=True).click()
    market = answer.value.json()
    club = next(c for c in market["clubs"] if c["id"] == mine)
    left = market["cap"] - club["payroll"][0]
    room = f"${left / 100:.{2 if left % 10 else 1}f}M"
    expect(content.locator(".scout-sum")).to_contain_text(room)
    expect(content.locator(".stat-table tbody tr")).to_have_count(sum(p["club"] == mine for p in market["players"]))
    screenshot("front-contracts")
    click("General managers")
    expect(content.locator(".stat-table tbody tr")).to_have_count(len(market["clubs"]))
    screenshot("front-managers")
    click("Managers")
    expect(content.locator(".stat-table tbody tr")).to_have_count(len(market["clubs"]))
    screenshot("front-field-managers")
    with capture("market") as answer:  # The screen reads the clubs again after the change.
        content.locator("[data-control=manager]").select_option(
            "Balanced" if club["manager"] == "Old school" else "Old school")
    changed = next(c for c in answer.value.json()["clubs"] if c["id"] == mine)["manager"]
    assert changed != club["manager"]
    expect(status).to_contain_text("Your club has a new manager: " + changed)
    expect(content.locator("[data-control=manager]")).to_have_value(changed)
    screenshot("front-free-managers")
    with capture("market") as answer:  # The man who had to go is free, and comes back.
        content.locator("[data-control^=hire]").first.click()
    back = next(c for c in answer.value.json()["clubs"] if c["id"] == mine)
    assert back["skipper"]["name"] == club["skipper"]["name"]
    expect(status).to_contain_text("Your club has a new manager: " + back["skipper"]["name"])

    click("Trades")
    own = sorted((p for p in market["players"] if p["club"] == mine), key=lambda p: p["salary"])
    for player in own:  # A cheap player always has some value to somebody.
        with capture("shop") as answer:
            content.locator("[data-control=shop]").select_option(str(player["id"]))
        if offers := answer.value.json()["offers"]:
            break
    offer = offers[0]
    with capture("deal") as answer:
        content.locator(".front-box").first.locator(".hub-actions button").first.click()
    deal = answer.value.json()
    assert deal["answer"] == "yes"
    expect(content.locator(".front-answer")).to_contain_text("We have a deal")
    screenshot("front-trade")
    content.get_by_role("button", name="Take " + player["name"] + " out of the trade", exact=True).click()
    best = max((p for p in market["players"] if p["club"] == offer["club"] and p["id"] not in offer["get"]),
               key=lambda p: p["overall"][0])
    content.locator("[data-control=get]").select_option(str(best["id"]))
    with capture("deal") as answer:
        click("Ask their general manager")
    assert answer.value.json()["answer"] != "yes"  # Nobody gives his best player away.
    screenshot("front-refusal")
    content.get_by_role("button", name="Take " + best["name"] + " out of the trade", exact=True).click()
    content.locator("[data-control=give]").select_option(str(player["id"]))
    with capture("deal"):
        click("Ask their general manager")
    with capture("trade") as answer:
        click("Make the trade")
    after = answer.value.json()
    roster = {p["id"] for level in after["roster"].values() for p in level}
    assert set(offer["get"]) <= roster and player["id"] not in roster
    expect(status).to_contain_text("Trade made")

    click("Free agents")
    free = content.locator(".stat-table tbody tr")
    expect(free.first).to_be_visible()
    name = free.first.get_by_role("button").first.inner_text()
    kind = "P" if free.first.locator("td").nth(1).inner_text() in ("SP", "RP") else "H"
    free.first.get_by_role("button", name="Sign " + name, exact=True).click()
    out = next(p for p in own if p["id"] in roster and p["pitcher"] == (kind == "P"))
    with capture("signing") as answer:
        content.locator("[data-control=cut]").select_option(str(out["id"]))
    assert answer.value.json()["salary"] > 0
    screenshot("front-signing")
    with capture("contract") as answer:
        click("Sign him")
    after = answer.value.json()
    roster = {p["name"]: p["id"] for level in after["roster"].values() for p in level}
    assert name in roster and out["id"] not in roster.values()
    expect(status).to_contain_text("Signed " + name)
    expect(content.get_by_role("button", name="Sign him")).to_have_count(0)
    print("Read the contracts, chose a manager, made a trade and signed a free agent.")
    return after


def skip_through(page, screenshot):
    """Skip through a practice game while the computer manages, and watch only the big moments of a part."""
    menu, skip, plays = page.locator("#manager-panel"), page.locator("#skip"), page.locator("#plays option")

    def skip_to(name):
        count = plays.count()
        playback(page)
        skip.select_option(label=name)
        expect(page.locator("#manager-open")).to_have_text("Stop here")
        return count

    before = skip_to("Inning 2")
    expect(menu).to_be_visible(timeout=60000)
    expect(menu).to_contain_text("Inning 2: your club is")
    expect(menu).to_contain_text("Computer manages")  # The club is his again.
    assert plays.count() > before
    expect(skip.locator("option").nth(1)).to_have_text("Bottom 2")
    before = skip_to("Inning 9")
    page.locator("#manager-open").click()  # Stop here.
    expect(menu).to_be_visible(timeout=60000)
    assert plays.count() >= before
    playback(page)
    page.locator("#show").select_option("big")
    page.locator("#speed").select_option("10")
    page.locator("#hud-more").click()
    menu.get_by_role("button", name="Play ball", exact=True).click()
    page.wait_for_function("n => document.querySelector('#plays').selectedIndex > n + 1", arg=plays.count(), timeout=120000)
    skip_to("End of the game")
    screenshot("skipping")
    expect(page.locator("#stats-dialog")).to_be_visible(timeout=180000)
    expect(page.locator("#stats-body")).to_contain_text("FINAL")
    screenshot("skipped")
    print("Skipped through a practice game to its box score.")


def manage_league_game(page, capture, click, screenshot, view):
    """Manage My club's next league game, stop, go on with it, let the computer finish it and find it in the books."""
    content, status, plays = page.locator("#hub-content"), page.locator("#hub-status"), page.locator("#plays option")
    menu, mine = page.locator("#manager-panel"), view["myClub"]
    playing = lambda v: next((g for g in v["nextGames"] if mine in (g["away"], g["home"])), None)
    while not playing(view):
        with capture("day") as played:
            click(f"Play day {view['nextDay']}")
        view = played.value.json()
    game, day = playing(view), view["nextDay"]
    codes = {c["id"]: c["code"] for c in view["clubs"]}
    screenshot("manage-hub")
    with capture("manage"):
        click("Manage this game")
    expect(page.locator("#league")).to_have_text("Back to Hub")
    expect(page.locator("#seed")).to_have_text(f"Day {day} · {codes[game['away']]} @ {codes[game['home']]}")
    page.locator("#manager-open").click()
    expect(menu).to_be_visible()
    screenshot("manage-menu")
    playback(page)
    page.locator("#skip").select_option(label="Inning 3")
    expect(page.locator("#manager-open")).to_have_text("Stop here")
    expect(menu).to_contain_text("Inning 3: your club is", timeout=120000)
    seen, score = plays.count(), page.locator("#scoreboard").inner_text()
    with capture("open") as opened:
        click("Back to Hub")
    waiting = opened.value.json()
    assert waiting["live"] | {"score": 0} == {"game": game["id"], "inning": 3, "top": True, "score": 0,
                                              "over": False, "changed": False}
    expect(content).to_contain_text("Your game in progress")
    screenshot("manage-in-progress")
    # Everything else waits for the game, a new page too.
    click("Schedule")
    expect(content.get_by_role("button", name="Play through day")).to_have_count(0)
    with capture("open"):
        page.reload()
    with capture("manage"):
        click("Go on in 3D")
    expect(page.locator("#league")).to_have_text("Back to Hub")
    expect(plays).to_have_count(seen)
    assert page.locator("#plays").evaluate("list => list.selectedIndex") == seen - 1
    playback(page)
    page.locator("#time").press("End")
    expect(page.locator("#scoreboard")).to_have_text(score, use_inner_text=True)
    screenshot("manage-again")
    page.locator("#skip").select_option(label="End of the game")
    expect(page.locator("#stats-body")).to_contain_text("FINAL", timeout=180000)
    screenshot("manage-final")
    with capture("finish") as finished:
        page.locator("#stats-hub").click()
    done = finished.value.json()
    result = next(g for g in done["games"] if g["id"] == game["id"])
    assert "live" not in done and done["day"] == day
    expect(status).to_have_text(f"Saved day {day} with your game.")
    screenshot("manage-saved")
    with capture("replay"):
        click("Replay in 3D")
    expect(page.locator("#league")).to_have_text("Back to Hub")
    total = plays.count()
    assert total > seen
    with capture("open"):
        click("Back to Hub")
    # The computer finishes the next one, and one that he forgets leaves the day as it was.
    view = done
    while not playing(view):
        with capture("day") as played:
            click(f"Play day {view['nextDay']}")
        view = played.value.json()
    for leave in ("Start over", "Let the computer finish it"):
        with capture("manage"):
            click("Manage this game")
        expect(page.locator("#league")).to_have_text("Back to Hub")
        with capture("open"):
            click("Back to Hub")
        with capture("abandon" if leave == "Start over" else "finish") as answer:
            click(leave)
        after = answer.value.json()
        assert "live" not in after and after["day"] == view["day"] + (leave != "Start over")
        expect(status).to_be_empty()
    print(f"Managed a league game, stopped, went on and found its {result['runs']} in the books.")


def play_ahead(page, capture, click, screenshot, after, result, saves):
    """Start a run of days, stop it after the first, open an older box score and copy the league."""
    status, content = page.locator("#hub-status"), page.locator("#hub-content")
    with capture("open") as home:
        page.locator("#stats-hub").click()
    assert home.value.json() == after
    with capture("day") as day:
        click("Play a week")
        expect(status).to_contain_text(f"Playing day {after['nextDay']} (through day {after['day'] + 7})")
        click("Standings")  # Reading goes on while the day plays.
        expect(content.locator("table").first).to_be_visible()
        click("Stop after this day")
        screenshot("playing-ahead")
    later = day.value.json()
    assert later["day"] == after["nextDay"]
    expect(status).to_contain_text(f"Saved through day {later['day']}.")
    expect(page.get_by_role("button", name="Play a week", exact=True)).to_be_visible()
    click("Schedule")
    screenshot("calendar")
    content.locator(f"[data-control=day{after['day']}]").click()
    with capture("box") as opened:
        content.locator("tr.mine").get_by_role("button", name="Box score").click()
    assert opened.value.json() == {"id": result["id"], "teams": after["box"]}
    expect(content.locator("table").nth(1).locator("tbody tr")).to_have_count(len(after["box"][0]["batters"]))
    screenshot("older-box")
    # The tab goes back to My club's last game.
    click("Back to the schedule")
    page.locator("#hub-tabs").get_by_text("Box score", exact=True).click()
    expect(content.locator("h2").first).to_have_text(f"Box score · Day {later['day']}")
    click("Leagues")
    page.get_by_label("Name of the copy").fill("Second try")
    with capture("copy") as copied:
        click("Save a copy")
    assert copied.value.json()["saves"] == ["Ballpark", "Second try"]
    page.get_by_label("Saved leagues").select_option("Second try")
    with capture("open") as twin:
        click("Open league")
    # News reading progress is keyed by league name and seed, outside the save.
    assert twin.value.json()["newsRead"] == 0
    different = {"name", "revision", "newsRead"}
    assert {k: v for k, v in twin.value.json().items() if k not in different} == \
        {k: v for k, v in later.items() if k not in different}
    assert not list(saves.glob(".copy*"))
    print("Played ahead, stopped after one day, opened an older box score and copied the league.")
    return twin.value.json()


def go_back(page, capture, click, screenshot, start):
    """The league kept a copy of itself before its first day. Going back to it makes another league."""
    with capture("open"):
        click("Back to Hub")
    click("Leagues")
    choice = page.get_by_label("Go back to")
    choice.select_option(label="Season 1 start · Ballpark")
    expect(page.get_by_label("Name of the new league")).to_have_value("Ballpark season 1")
    page.get_by_role("button", name="Go back", exact=True).scroll_into_view_if_needed()
    screenshot("go-back")
    with capture("restore") as restored, capture("open") as opened:
        click("Go back")
    assert "Ballpark season 1" in restored.value.json()["saves"]
    again = opened.value.json()
    assert (again["day"], again["myClub"]) == (0, start["myClub"]) and again["nextGames"] == start["nextGames"]
    expect(page.locator("#hub-status")).to_have_text("You are at the start of season 1 again, in the new league Ballpark season 1.")
    screenshot("back-at-the-start")
    print("Went back to the start of the season as a new league.")


def watch_highlights(page, click, screenshot, after, result, plays):
    """The finished game offers its highlights, and the launcher keeps them for later."""
    names = {c["id"]: c["nickname"] for c in after["clubs"]}
    final = "{} {}, {} {}".format(names[result["away"]], result["runs"][0], names[result["home"]], result["runs"][1])
    window, where = page.locator("#highlights-dialog"), page.locator("#reel-where")
    place = page.input_value("#plays"), page.locator("#clock").inner_text()
    expect(page.locator("#speed")).to_have_value("2")
    page.keyboard.press("b")
    click("Watch the highlights")
    expect(where).to_contain_text("Highlight 1 of")
    expect(page.locator("#toggle")).to_have_text("Pause")
    screenshot("highlights-playing")
    page.keyboard.press("h")
    expect(window.locator("h2")).to_have_text(final)
    shown = window.locator("ol li").count()
    assert 5 <= shown <= 8
    screenshot("highlights")
    window.locator("ol button").last.click()
    expect(where).to_contain_text(f"Highlight {shown} of {shown}")
    # At the end of the reel the viewer pauses and reopens the list.
    # Check this path instead of racing the last play to the exit button.
    expect(window).to_be_visible()
    expect(page.locator("#toggle")).to_have_attribute("data-state", "paused")
    window.get_by_role("button", name="Back to game").click()
    click("Leave highlights")
    expect(page.locator("#clock")).to_have_text(place[1])
    assert page.input_value("#plays") == place[0]
    page.keyboard.press("h")
    click("Earlier games")
    game = window.locator(".highlights-game")
    expect(game).to_have_count(1)
    expect(game).to_contain_text(final)
    expect(game).to_contain_text(f"Day {after['day']}")
    screenshot("highlights-earlier")
    click("Watch")
    expect(page.locator("#seed")).to_contain_text("Highlights")
    expect(where).to_contain_text(f"Highlight 1 of {shown}")
    assert page.locator("#plays option").count() <= 3 * shown
    click("Back to your game")
    expect(page.locator("#plays option")).to_have_count(plays)
    expect(page.locator("#clock")).to_have_text(place[1])
    expect(page.locator("#league")).to_have_text("Back to Hub")
    expect(page.locator("#speed")).to_have_value("2")
    print("Watched the highlights and opened them again from the launcher.")


def flag_a_play(page, comment, screenshot=lambda name: None):
    """Flag the play on screen with the F key. main() keeps the report away from GitHub."""
    page.locator("#toggle").focus()
    page.keyboard.press("f")
    page.locator("#flag-note").fill(comment)
    screenshot("flag-play")
    page.locator("#flag-note").press("Control+Enter")
    expect(page.locator("#flag-toast")).to_contain_text("This is only a check.")


def flag_league_plays(page, screenshot, plays, clubs):
    """Every play that ends a half-inning is flagged while the players change sides. The last one is watched
    over the game, and in a page that has no league."""
    clock, note = page.locator("#clock"), page.locator("#saved-words")
    kept = page.input_value("#plays"), clock.inner_text()
    ends = [i for i in range(len(plays) - 1) if plays[i]["pitch"]["before"]["top"] != plays[i + 1]["pitch"]["before"]["top"]]
    assert ends, "The game has no change of sides."
    moments = {}
    for index in ends:
        playback(page)
        page.select_option("#plays", index=index)
        page.locator("#cues button").last.click()
        expect(page.locator("#phase")).to_contain_text("Changing sides")
        # The clock on screen follows on the next frame.
        before = clock.inner_text()
        clock.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("Shift+ArrowRight")
        expect(clock).not_to_have_text(before)
        moments[index] = clock.inner_text()
        flag_a_play(page, f"The walk back after play {index}.", screenshot)
        # A frame later the notice of this play must not be taken for the one of the next.
        page.locator("#flag-toast").evaluate("(toast) => (toast.hidden = true, toast.replaceChildren())")
    saved = {play["play"]: play for play in app.list_saved_plays()}
    assert sorted(saved) == ends
    for index, play in saved.items():
        opened = app.open_flagged_play(play["name"])
        assert play["walk_back"] and play["issue_body"] and f"{play['time']:.3f} s" == moments[index]
        assert opened["recording"]["plays"] == plays[index:index + 2] and opened["recording"]["codes"] == list(clubs)

    title = "Saved play · " + " @ ".join(clubs)
    words = f"The walk back after play {ends[-1]}."
    playback(page)
    page.locator("#saved-plays").click()
    rows = page.locator("#saved-plays-dialog ol button")
    expect(rows.filter(has_text="The walk back after play")).to_have_count(len(ends))
    rows.filter(has_text=words).click()
    expect(page.locator("#seed")).to_have_text(title)
    expect(note).to_have_text(words)
    page.locator("#saved-moment").click()
    expect(clock).to_have_text(moments[ends[-1]])
    screenshot("saved-play")
    page.locator("#reel-end").click()
    expect(clock).to_have_text(moments[ends[-1]])
    assert page.input_value("#plays") == str(ends[-1])
    # The launcher opens it in a page of its own.
    alone = app.Session(open_browser=False)
    try:
        other = page.context.browser.new_page(viewport=page.viewport_size)
        other.goto(alone.open_saved_play(saved[ends[-1]]))
        expect(other.locator("#toggle")).to_be_enabled()
        expect(other.locator("#clock")).to_have_text(moments[ends[-1]])
        expect(other.locator("#phase")).to_contain_text("Changing sides")
        expect(other.locator("#seed")).to_have_text(title)
        expect(other.locator("#saved-words")).to_have_text(words)
        expect(other.locator("#league")).to_be_hidden()
        other.close()
    finally:
        alone.stop()
    playback(page)
    page.select_option("#plays", kept[0])
    page.locator("#time").press("End")
    expect(clock).to_have_text(kept[1])
    print(f"Flagged the {len(ends)} plays before a change of sides, and opened one without the league.")


def staff_and_roster(page, capture, click, screenshot, before):
    """Give a reliever the first start and a new man the last inning, then call up a farm pitcher."""
    click("Pitching")
    screenshot("pitching")
    click("Edit pitching staff")
    old = before["pitching"]
    starter, reliever, closer = old["rotation"][0], old["bullpen"][-1], old["bullpen"][0]
    assert closer["role"] == "Closer"
    page.get_by_label("Starter 1", exact=True).select_option(str(reliever["id"]))
    page.get_by_label("Closer", exact=True).select_option(str(starter["id"]))
    screenshot("edit-pitching")
    with capture("pitching") as edited:
        click("Save pitching staff")
    view = edited.value.json()
    assert view["pitching"]["rotation"][0]["id"] == reliever["id"]
    roles = {p["id"]: p["role"] for p in view["pitching"]["bullpen"]}
    assert roles[starter["id"]] == "Closer" and roles[closer["id"]] == reliever["role"]
    expect(page.locator("#hub-content")).to_contain_text(reliever["name"] + " starts your next game")

    click("Roster")
    up = next(p for p in view["roster"]["farm"] if p["pitcher"])
    move = page.get_by_role("button", name="Make the move")
    expect(move).to_be_disabled()
    page.get_by_label("Call up from the farm").select_option(str(up["id"]))
    page.get_by_label("Send down to the farm").select_option(str(closer["id"]))
    screenshot("call-up")
    with capture("move") as moved:
        move.click()
    view = moved.value.json()
    assert up["id"] in [p["id"] for p in view["roster"]["active"]]
    assert {p["id"]: p["role"] for p in view["pitching"]["bullpen"]}[up["id"]] == reliever["role"]
    expect(page.locator("#hub-status")).to_contain_text(up["name"] + " is on the active roster")
    # He cannot come straight back.
    page.get_by_label("Call up from the farm").select_option(str(closer["id"]))
    page.get_by_label("Send down to the farm").select_option(str(up["id"]))
    expect(move).to_be_disabled()
    expect(page.locator("#hub-content form")).to_contain_text("can come back on day 11")
    screenshot("roster")
    print("Set the rotation and the closer, and called up a pitcher.")
    return view


def walkthrough(page, session, saves):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("dialog", lambda dialog: dialog.accept())
    page.set_default_timeout(60000)
    expect.set_options(timeout=60000)

    # On first update an already running launcher can build this viewer
    # but still answer POST with the standard Python HTML error.
    page.route("**/league", lambda route: route.fulfill(
        status=501, content_type="text/html", body="Unsupported method POST"), times=1)
    page.goto(session.url)
    notice = page.locator("#league-upgrade")
    expect(notice).to_contain_text("Close the 3D Baseball")
    expect(notice).to_be_visible()
    expect(page.locator("#league")).to_be_hidden()
    notice.get_by_role("button").click()
    expect(notice).to_be_hidden()
    print("The old launcher offers relaunch instructions without granting league access.")

    # Full game timelines exceed Chromium's response inspector cache.
    # Keep the real response while forwarding it unchanged to the page.
    recordings = []

    def observe(route):
        if route.request.post_data_json["action"] != "replay":
            route.continue_()
            return
        response = route.fetch(timeout=180000)
        if response.ok:
            recordings.append(response.body())
        route.fulfill(response=response)
        response.dispose()

    page.route("**/league", observe)

    def capture(action, status=200):
        return page.expect_response(lambda r: r.url.endswith("/league") and r.status == status
                                   and r.request.post_data_json["action"] == action, timeout=600000)

    def click(label):
        page.get_by_role("button", name=label, exact=True).click()

    def screenshot(name):
        if folder := os.getenv("BB_LEAGUE_SCREENSHOTS"):
            page.screenshot(path=str(Path(folder) / (name + ".png")))

    with directory(saves) as folder:
        fcntl.flock(folder, fcntl.LOCK_EX)
        with capture("list", 409):
            page.goto(session.url)
        expect(page.locator("#league")).to_be_hidden()
        with capture("list", 409):
            pass
    expect(page.locator("#league")).to_be_visible()
    assert page.evaluate("performance.getEntriesByType('navigation').length") == 1
    print("League appeared after two real 409 responses and lock release.")
    page.select_option("#view", "birds-eye")
    # The viewer writes the slider from requestAnimationFrame. Wait for
    # the seek to render before recording its exact value for restoration.
    clock = page.locator("#clock")
    previous = clock.inner_text()
    playback(page)
    page.locator("#time").press("ArrowRight")
    expect(clock).not_to_have_text(previous)
    paused = clock.inner_text()
    initial = {key: page.input_value(key) for key in ("#plays", "#time", "#view", "#speed")}
    click("League")
    page.get_by_label("League name").fill("Ballpark")
    page.get_by_label("Seed", exact=True).fill("2026")
    with capture("create") as created:
        click("Create league")
    league = created.value.json()
    club = min(g["away"] for g in league["nextGames"])
    read_history(page, capture, click, screenshot, league)
    click("Choose My club")
    page.locator("#hub select").select_option(str(club))
    with capture("club") as selected:
        click("Save club")
    before = selected.value.json()
    assert before["myClub"] == club
    # Swap the catcher with a bench player and move the leadoff man against each hand.
    click("Lineups")
    click("Edit lineups")
    sub = before["lineup"]["bench"][0]
    catcher, = [p for p in before["lineup"]["vsRight"] if p["position"] == "C"]
    page.get_by_label("C", exact=True).select_option(str(sub["id"]))
    for column in ("vsRight", "vsLeft"):
        page.locator(f"[data-control^={column}][data-control$=down]").first.click()
    screenshot("edit-lineups")
    # The Save button stays in view at the end of the list (#738).
    content = page.locator("#hub-content")
    content.evaluate("(e) => e.scrollTo(0, e.scrollHeight)")
    assert content.evaluate("(e) => e.scrollTop") > 0
    expect(page.get_by_role("button", name="Save lineups")).to_be_in_viewport(ratio=1)
    with capture("lineup") as edited:
        click("Save lineups")
    old, before = before["lineup"], edited.value.json()
    for column in ("vsRight", "vsLeft"):
        wanted = [sub["id"] if p["id"] == catcher["id"] else p["id"] for p in old[column]]
        wanted[:2] = wanted[1::-1]
        assert [p["id"] for p in before["lineup"][column]] == wanted
    assert catcher["id"] in [p["id"] for p in before["lineup"]["bench"]]
    expect(page.get_by_role("button", name="Edit lineups")).to_be_visible()
    screenshot("lineups")
    print("Edited and saved both batting orders.")
    before = staff_and_roster(page, capture, click, screenshot, before)
    before = scouting(page, capture, click, screenshot, before)
    before = front_office(page, capture, click, screenshot, before)
    click("My club")
    screenshot("matchup")
    print("Watching the scheduled game for club", club)
    with capture("replay"):
        with capture("watch") as played:
            click("Watch in 3D")
        after = played.value.json()
        result = check_day(before, after)
        print("Saved day", after["day"], len(after["games"]), "major league games.", result)
    raw = recordings.pop()
    digest = hashlib.sha256(raw).digest()
    recording = json.loads(raw)
    assert recording["game"] == result["id"]
    plays = recording["plays"]
    assert plays and plays[-1]["pitch"]["after"]["score"] == result["runs"]
    for action in plays:
        assert all(a["playerId"] and a["number"] for a in action["actors"])
        pitch = action["pitch"]
        side = int(not pitch["before"]["top"])
        assert any(b["name"] == pitch["batter"] for b in after["box"][side]["batters"])
        assert any(p["name"] == pitch["pitcher"] for p in after["box"][1 - side]["pitchers"])
    print(len(plays), "actions checked against the box. Replay SHA-256", digest.hex())
    expect(page.locator("#league")).to_have_text("Back to Hub")
    expect(page.locator("#plays option")).to_have_count(len(plays))
    playback(page)
    page.select_option("#speed", "2")
    click("Play")
    page.wait_for_function("document.querySelector('#plays').selectedIndex > 0")
    click("Pause")
    screenshot("playing")
    playback(page)
    page.select_option("#plays", index=len(plays) - 1)
    page.locator("#time").press("End")
    teams = {c["id"]: c["code"] for c in after["clubs"]}
    away, home = [teams[result[key]] for key in ("away", "home")]
    runs, allowed = result["runs"]
    expect(page.locator("#scoreboard strong")).to_have_text(f"Final {away} {runs} {home} {allowed}")
    screenshot("final")
    # The Stats screen shows the same box as the League Hub, and no season before the first game.
    page.keyboard.press("b")
    stats = page.locator("#stats-dialog")
    expect(stats.locator("h2").first).to_contain_text("FINAL")
    for side, team in enumerate(after["box"]):
        section = stats.locator(".box-team").nth(side)
        for line, table in ((team["batters"], 0), (team["pitchers"], 1)):
            rows = section.locator("table").nth(table).locator("tbody tr:not(.box-total)")
            expect(rows).to_have_count(len(line))
            for row, man in zip(rows.all_inner_texts(), line):
                assert man["name"] in row and row.split("\t")[-1] == str(man["k" if table == 0 else "pitches"])
    screenshot("stats-box")
    stats.locator("#stats-tabs button").nth(1).click()
    expect(stats).to_contain_text("has not played yet")
    click("Back to game")
    expect(stats).to_be_hidden()
    watch_highlights(page, click, screenshot, after, result, len(plays))
    flag_league_plays(page, screenshot, plays, (away, home))
    # A retry from a tab that missed the response must not advance another day.
    attempt = played.value.request.post_data_json
    retry = page.request.post(session.url + "league", data=attempt, headers={"Origin": session.url.rstrip("/")})
    assert retry.status == 409
    with capture("open") as opened:
        click("Back to Hub")
    assert opened.value.json() == after
    expect(page.locator("#hub-status")).to_be_empty()
    screenshot("hub")
    for screen in ("Standings", "Schedule", "Lineups", "Pitching", "Roster", "Scouting", "Stats", "Box score"):
        page.locator("#hub-tabs").get_by_text(screen, exact=True).click()
        expect(page.locator("#hub-content table").first).to_be_visible()
    screenshot("box")
    statistics(page, capture, click, screenshot, after)
    read_news(page, capture, click, screenshot, result)
    # The News screen marks the latest items as read without changing the save.
    latest = max([after["newsRead"]] + [item["stamp"] for item in after["news"]])
    after = {**after, "newsRead": latest}
    click("Back to game")
    expect(clock).to_have_text(paused)
    for key, value in initial.items():
        expect(page.locator(key)).to_have_value(value)
    expect(page.locator("#scoreboard")).to_be_hidden()
    with capture("open") as read:
        click("League")
    assert read.value.json() == after
    expect(page.locator("#hub-status")).to_be_empty()
    # Losing access after a successful save should offer a read of this
    # league, even if another launcher is still holding the lock.
    with directory(saves) as folder:
        fcntl.flock(folder, fcntl.LOCK_EX)
        with capture("replay", 409):
            click("Replay in 3D")
    with capture("open") as recovered:
        click("Reopen league")
    assert recovered.value.json() == after
    print("Recovered the same league from a busy replay without advancing.")
    with capture("replay"):
        click("Replay in 3D")
    assert hashlib.sha256(recordings.pop()).digest() == digest
    expect(page.locator("#league")).to_have_text("Back to Hub")
    with capture("replay"):
        page.reload()
    assert hashlib.sha256(recordings.pop()).digest() == digest
    expect(page.locator("#league")).to_have_text("Back to Hub")
    with capture("open") as reopened:
        click("Back to Hub")
    assert reopened.value.json() == after
    expect(page.locator("#hub-status")).to_be_empty()
    # A practice game after the first day has a season to show, the day's game included.
    with capture("practice") as opening:
        click("Manage in 3D")
    season = opening.value.json()["recording"]["seasonStats"]["teams"]
    page.locator("#stats").click()
    for side, team in enumerate(season):
        assert team["w"] + team["l"] == 1 and team["batters"] and team["pitchers"]
        stats.locator("#stats-tabs button").nth(side + 1).click()
        expect(stats).to_contain_text(f"{team['w']}–{team['l']} · {team['rs']} runs scored, {team['ra']} allowed")
        batting = stats.locator("table").first
        expect(batting.locator("tbody tr")).to_have_count(len(team["batters"]) + 1)
        batting.get_by_role("button", name="AVG", exact=True).click()
        best = max(b["avg"] for b in team["batters"] if b["avg"] is not None)
        assert f"{best:.3f}".removeprefix("0") in batting.locator("tbody tr").first.inner_text()
    screenshot("stats-season")
    page.keyboard.press("Escape")
    expect(stats).to_be_hidden()
    saves_before = len(app.list_saved_plays())
    flag_a_play(page, "From a practice game.")
    practice = app.list_saved_plays()
    assert len(practice) == saves_before + 1 and practice[0]["has_play_archive"]
    assert practice[0]["league"] == {"day": None, "teams": practice[0]["matchup"], "practice": True}
    opened = app.open_flagged_play(practice[0]["name"])["recording"]
    assert opened["practice"] and "day" not in opened and opened["thrown"][0] >= 0
    skip_through(page, screenshot)
    copied = play_ahead(page, capture, click, screenshot, after, result, saves)
    manage_league_game(page, capture, click, screenshot, copied)
    go_back(page, capture, click, screenshot, before)
    assert not errors, errors
    print("Passed playback, final, statistics, stale retry, Hub, box, exhibition, replay, reload, practice, playing ahead and a managed league game.")


def main():
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        app.STATE = Path(tmp)
        app.SAVED = Path(tmp) / "saved-games"
        saves = app.STATE / "threejs-leagues"
        saves.mkdir()
        # The check must not send a report to GitHub.
        app.threejs_flags.file_issue = lambda *_, **__: (None, "This is only a check.")
        session = app.Session(open_browser=False)
        try:
            session.new_game("42")
            browser = pw.chromium.launch(executable_path=shutil.which("chromium"), headless=True,
                                         args=["--enable-unsafe-swiftshader"])
            page = browser.new_page(viewport={"width": 1180, "height": 780})
            try:
                walkthrough(page, session, saves)
            finally:
                if folder := os.getenv("BB_LEAGUE_SCREENSHOTS"):
                    page.screenshot(path=str(Path(folder) / "last.png"))
                    for save in saves.glob("*.bbl"):
                        shutil.copy(save, folder)
                browser.close()
        finally:
            session.stop()


if __name__ == "__main__":
    main()
