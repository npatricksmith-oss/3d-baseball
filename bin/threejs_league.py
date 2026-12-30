"""Local league saves for a freshly built Three.js viewer."""

import fcntl
import json
import os
import re
import secrets
import signal
import stat
import subprocess
from threading import Condition, Lock

from threejs_files import directory


class LeagueError(Exception):
    pass


class Stopped(LeagueError):
    """The simulator that should answer has gone."""


NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9 _-]{0,39}")
POINT = re.compile(r"season-([1-9][0-9]{0,4})-(start|end)\.bbl")
PICK = re.compile(r"[0-9]{1,2}-[0-9]")  # A draft pick in a trade: the club whose turn it is, and the round from 0.
NEWS = "news.json"  # How far the news of each league has been read, beside the leagues.
HISTORY = ".history"  # A saved league history, in the folder of the leagues.


def revision(folder, filename):
    # SQLite can leave sidecars behind if the computer loses power.
    # Refuse links and non-files before passing a path to the league.
    stamp = None
    for suffix in ("", "-wal", "-shm", "-journal"):
        try:
            info = os.stat(filename + suffix, dir_fd=folder, follow_symlinks=False)
        except FileNotFoundError:
            continue
        if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
            raise LeagueError("This league has an unexpected file. Choose another name.")
        if not suffix:
            stamp = str(info.st_mtime_ns)
        elif stamp is None:
            raise LeagueError("There are leftover files for that name. Choose another name.")
        elif suffix == "-wal" and info.st_size:
            # While another window reads the save, new days can stay in here for a time.
            stamp += "-%d" % info.st_mtime_ns
    return stamp


def _kill_group(pid):
    try:
        os.killpg(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


class Live:
    """A simulator that stays open and answers, one JSON line each way."""

    def __init__(self, process, gone):
        self.process = process
        self.gone = gone  # What to say when it has stopped.
        self.token = secrets.token_hex(8)
        self.lock = Lock()

    def read(self):
        line = self.process.stdout.readline()
        return json.loads(line) if line.endswith(b"\n") else None

    def ask(self, order):
        with self.lock:
            try:
                self.process.stdin.write(json.dumps(order).encode() + b"\n")
                self.process.stdin.flush()
                answer = self.read()
            except (OSError, ValueError):
                answer = None
        if answer is None:
            raise Stopped(self.gone)
        if "error" in answer:
            raise LeagueError(answer["error"])
        return answer

    def close(self):
        # A reader may still hold the pipes, so wait for the process first.
        self.process.wait()
        with self.lock:
            self.process.stdout.close()
            try:
                self.process.stdin.close()
            except OSError:
                pass


class Jobs:
    """One launcher's league requests, including Cargo's child processes."""

    def __init__(self):
        self._condition = Condition()
        self._closed = False
        self._active = 0
        self._groups = set()
        self.practice = None  # The live game: a practice game, or a league game that its manager plays.
        self.reader = None    # A league held open for its statistics, and the save it read.
        self.reading = None

    def cancel(self):
        with self._condition:
            self._closed = True
            for pid in self._groups:
                _kill_group(pid)

    def wait(self):
        with self._condition:
            self._condition.wait_for(lambda: not self._active)
        self.end("practice")
        self.end("reader")

    def start(self, kind, gone, command, root, env):
        """Start a simulator that stays open and keep it. Only one of each kind runs at a time."""
        self.end(kind)
        with self._condition:
            if self._closed:
                raise OSError("Launcher closed")
            process = subprocess.Popen(command, cwd=root, env=env, start_new_session=True,
                                       stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                       stderr=subprocess.DEVNULL)
            self._groups.add(process.pid)
            live = Live(process, gone)
            setattr(self, kind, live)
        live.opening = live.process.stdout.readline()
        if not live.opening.endswith(b"\n"):
            self.end(kind)
            return None
        return live

    def start_game(self, name, command, root, env, practice=False):
        gone = ("The practice game has stopped. Start a new one from the Hub." if practice else
                "The game has stopped. It is saved: go back to the Hub to go on with it.")
        game = self.start("practice", gone, command, root, env)
        if not game:
            raise LeagueError("Could not open the game. Reopen the league and try again.")
        snapshot = json.loads(game.opening)
        if snapshot.get("changed"):
            self.end("practice")
            return snapshot
        game.name = name
        game.states = [*snapshot.get("earlier", []), snapshot["before"], snapshot["state"]]
        snapshot.update(token=game.token, pitch=pitch(snapshot, shown=snapshot.pop("resumed", False)))
        game.snapshot = snapshot
        return json.dumps(snapshot).encode()

    def end(self, kind):
        with self._condition:
            live = getattr(self, kind)
            if not live:
                return
            setattr(self, kind, None)
            # The process is reaped only below, so its number is still its own.
            _kill_group(live.process.pid)
            self._groups.discard(live.process.pid)
        live.close()

    def request(self, saves, root, env, data):
        # Count only the work inside the server. A slow client reading a
        # reply or still sending a POST must never hold shutdown open.
        with self._condition:
            if self._closed:
                raise OSError("Launcher closed")
            self._active += 1
        try:
            return request(saves, root, env, data, self)
        finally:
            # The save directory lock has now been released.
            with self._condition:
                self._active -= 1
                self._condition.notify_all()

    def run(self, command, root, env):
        # Admission and registration must be atomic with respect to cancel.
        with self._condition:
            if self._closed:
                raise OSError("Launcher closed")
            process = subprocess.Popen(command, cwd=root, env=env, start_new_session=True,
                                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                       stderr=subprocess.DEVNULL)
            self._groups.add(process.pid)
        try:
            with process.stdout as output:
                data = output.read()
            # Reserve the leader's PID until its group is retired. Even a
            # child that closed stdout can still be working on the save.
            os.waitid(os.P_PID, process.pid, os.WEXITED | os.WNOWAIT)
        finally:
            with self._condition:
                _kill_group(process.pid)
                self._groups.remove(process.pid)
            process.wait()
        return subprocess.CompletedProcess(command, process.returncode, data)


def simulator(root, args):
    return ["cargo", "run", "--quiet", "--manifest-path", str(root / "sim/Cargo.toml"),
            "--release", "--locked", "-p", "bb_league", "--example", "three_league", "--", *args]


def restore_points(folder):
    """What each league kept of itself at the start and end of its seasons, the newest first. The
    simulator writes them (bb_league::restore). A deleted league keeps its points."""
    points = []
    try:
        with directory("backups", folder) as backups:
            for name in filter(NAME.fullmatch, sorted(os.listdir(backups), key=str.casefold)):
                try:
                    with directory(name, backups) as kept:
                        found = [(match, os.stat(match[0], dir_fd=kept, follow_symlinks=False))
                                 for match in map(POINT.fullmatch, os.listdir(kept)) if match]
                except OSError:
                    continue
                found = [(info.st_mtime_ns, int(match[1]), match[2] == "end") for match, info in found
                         if stat.S_ISREG(info.st_mode)]
                points += [{"name": name, "season": season, "end": end} for _, season, end in sorted(found, reverse=True)]
    except OSError:
        pass  # No league has a point yet.
    return points


def copy_league(saves, folder, filename, to, root, env, jobs):
    """Write the last saved day of a league to a new file. The new name appears only when the copy is whole."""
    if revision(folder, to) is not None:
        raise LeagueError("A league with that name already exists. Choose a different name.")
    part = ".copy.part"  # The list never shows this name. An interrupted copy leaves it behind.

    def clear():
        for suffix in ("", "-wal", "-shm", "-journal"):
            try:
                os.unlink(part + suffix, dir_fd=folder)
            except FileNotFoundError:
                pass

    clear()
    try:
        execute(root, env, ["copy", str(saves / filename), str(saves / part)], jobs)
        os.rename(part, to, src_dir_fd=folder, dst_dir_fd=folder)
    finally:
        clear()


def keep_history(saves, folder, filename, to, root, env, jobs):
    """Write a league's history to a file of its own, so that a new league can start with it."""
    if revision(folder, to) is not None:
        raise LeagueError("A saved history with that name already exists. Choose a different name.")
    part = ".history.part"  # The list never shows this name. An interrupted save leaves it behind.
    try:
        execute(root, env, ["keep", str(saves / filename), str(saves / part)], jobs)
        os.rename(part, to, src_dir_fd=folder, dst_dir_fd=folder)
    finally:
        try:
            os.unlink(part, dir_fd=folder)
        except FileNotFoundError:
            pass


def history_source(saves, folder, data):
    """Where a league's history comes from: a new one, one that was saved, or none."""
    kind = data.get("history", "none")
    if kind in ("new", "none"):
        return kind
    if kind != "saved":
        raise LeagueError("Choose a new history, a saved history or none.")
    filename = check_name(data.get("from")) + HISTORY
    if revision(folder, filename) is None:
        raise LeagueError("That saved history is no longer available.")
    return str(saves / filename)


def names_of(folder, ending):
    names = []
    for filename in os.listdir(folder):
        name = filename.removesuffix(ending)
        if name == filename or not NAME.fullmatch(name) or name != name.strip():
            continue
        try:
            if revision(folder, filename):
                names.append(name)
        except LeagueError:
            continue
    return sorted(names, key=str.casefold)


def list_leagues(folder):
    return {"saves": names_of(folder, ".bbl"), "histories": names_of(folder, HISTORY),
            "points": restore_points(folder)}


def check_name(name):
    if not isinstance(name, str) or not NAME.fullmatch(name) or name != name.strip():
        raise LeagueError("Use 1–40 letters, numbers, spaces, underscores or dashes. Start with a letter or number.")
    return name


def news_read(folder):
    """How far the news of each league has been read. It is no part of a league: a save does not
    change when he reads, and a lost file only makes old news new."""
    try:
        file = os.open(NEWS, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=folder)
        with open(file, encoding="ascii") as opened:
            read = json.load(opened)
    except (OSError, ValueError, RecursionError):
        return {}
    good = type(read) is dict and all(type(stamp) is int for stamp in read.values())
    return read if good else {}


def read_news(folder, data):
    """He has read the news of a league up to this one."""
    name, stamp, seed = check_name(data.get("name")), data.get("stamp"), data.get("seed")
    if type(stamp) is not int or not 0 < stamp < 2**53 or type(seed) is not str or not re.fullmatch(r"[0-9]{1,20}", seed):
        raise LeagueError("Unknown news.")
    # The seed too: a new league can get the name of an old one.
    key, read = name + " " + seed, news_read(folder)
    if stamp > read.get(key, 0):
        part = ".%s.%s.part" % (NEWS, secrets.token_hex(8))
        try:
            file = os.open(part, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600, dir_fd=folder)
            with open(file, "w", encoding="ascii") as opened:
                json.dump({**read, key: stamp}, opened)
            os.replace(part, NEWS, src_dir_fd=folder, dst_dir_fd=folder)
        finally:
            try:
                os.unlink(part, dir_fd=folder)
            except FileNotFoundError:
                pass
    return {}


def execute(root, env, args, jobs):
    result = jobs.run(simulator(root, args), root, env)
    if args[0] == "replay":
        if result.returncode:
            raise LeagueError("Could not verify this replay against the saved result. Reopen the league to check the day.")
        # Pass the whole-game recording straight through. Rebuilding the
        # timeline as Python objects would take many times its size.
        return result.stdout
    if result.returncode:
        raise LeagueError("The league could not be loaded or saved. Reopen it to check its last saved day.")
    return json.loads(result.stdout)


# What each order to a practice game carries, besides the pitch it was made for.
ORDERS = {"next": (), "pitcher": ("player",), "hitter": ("player",), "runner": ("base", "player"),
          "walk": ("batter",), "sign": ("sign",), "tactic": ("about", "tell"), "throw": ("base",), "warm": ("player",),
          "sit": ("player",), "visit": (), "fielder": ("player", "position"),
          "switch": ("player", "position"), "auto": ("until",), "look": (), "release": (), "show": (), "end": ()}
# The orders that carry a word in place of a number.
WORDS = {"sign": ("free", "steal", "hitrun", "hold"), "until": ("off", "inning", "end"),
         "about": ("pitching", "batting", "infield", "outfield", "running"),
         "tell": ("normal", "attack", "around", "take", "patient", "protect", "in", "corners", "lines", "shift",
                  "shallow", "deep", "careful", "bold")}


def pitch(snapshot, shown=False):
    """One publication boundary for every viewer. A replacement can reuse the same number."""
    state = snapshot["state"]
    at = state["at"]
    withdrawn = at < len(snapshot["recording"]["plays"])
    return dict(at=at, shown=shown, takenBack=withdrawn, canTakeBack=not (shown or withdrawn),
                over=state.get("over", False), stamp=secrets.token_hex(8))


def order(data, jobs):
    """Pass one order to the live game. The simulator itself keeps a league game in its save."""
    game = jobs.practice
    if data["action"] == "end" and not game and data.get("token"):
        return {}  # The previous Leave succeeded but its reply was lost.
    if not game or data.get("token") != game.token:
        raise LeagueError("This game is not open here any more. Open a game from the Hub.")
    if data["action"] == "end":
        jobs.end("practice")
        return {}
    fields = {key: data.get(key) for key in ("at", *ORDERS[data["action"]])}
    for key, value in fields.items():
        if key in WORDS:
            if value not in WORDS[key]:
                raise LeagueError("Unknown order.")
        elif type(value) is not int or not 0 <= value < 2**31:
            raise LeagueError("Unknown pitch." if key == "at" else "Choose a player.")
    snapshot = game.snapshot
    current = snapshot["pitch"]
    if data["action"] in ("release", "show"):
        if data.get("stamp") != current["stamp"] or current["takenBack"] or fields["at"] != current["at"]:
            raise LeagueError("That pitch has changed. Reload the game.")
        # Lock before playback. Publish the result to Watch only when it reaches the board.
        shown = current["shown"] or data["action"] == "show"
        snapshot["pitch"] = dict(current, shown=shown, canTakeBack=False)
        return {"pitch": snapshot["pitch"]}
    if data.get("takeBack") is True:
        if fields["at"] < current["at"] and not current["canTakeBack"]:
            raise LeagueError("That pitch cannot be taken back.")
        fields["takeBack"] = True  # The pitch it was made for is computed, but nobody has seen it.
    try:
        answer = game.ask({"do": data["action"], **fields})
    except Stopped:
        jobs.end("practice")
        raise
    # Mirror the viewer's history in memory. A repeated next can return the
    # same play, and an early order can retract it until the next pitch.
    if "state" in answer:
        plays = snapshot["recording"]["plays"]
        state = answer["state"]
        at = state["at"]
        if "play" in answer and at != current["at"]:
            plays[at - 1:] = [answer["play"]]
        states = game.states
        states[at:] = [state]
        snapshot.update(earlier=states[:-2],
                        before=states[-2] if len(states) > 1 else state, state=state)
        if at != current["at"]:
            current = pitch(snapshot)
        elif data["action"] not in ("look", "next") and not current["takenBack"]:
            current = dict(current, canTakeBack=False)
        snapshot["pitch"] = answer["pitch"] = current
    return answer


# What each question about the statistics carries, besides the season and the level (0 the regular
# season, 1 the playoffs, 2 the farm league). A page of the league's history carries only its key.
QUESTIONS = {"stats": (), "logs": (), "player": ("player",), "scouting": (), "past": ()}


def player_ids(ids, count):
    """Is this a list of `count` different player numbers?"""
    return (type(ids) is list and len(ids) == count and all(type(i) is int and 0 <= i < 2**32 for i in ids)
            and len(set(ids)) == count)


def is_side(side):
    """What a club gives in a trade: up to three different players and draft picks."""
    if type(side) is not list or len(side) > 3:
        return False
    picks = [good for good in side if type(good) is str]
    players = [good for good in side if type(good) is not str]
    return (player_ids(players, len(players)) and all(PICK.fullmatch(pick) for pick in picks)
            and len(set(picks)) == len(picks))


def is_deal(deal):
    """Another club, what it gets and what it gives."""
    return (type(deal) is list and len(deal) == 3 and type(deal[0]) is int and deal[0] in range(30)
            and all(is_side(side) for side in deal[1:])
            and bool(deal[1] or deal[2]))


def is_choice(choice):
    """A step of the winter, players with a salary and a number of seasons, and if it is the last step."""
    if type(choice) is not list or len(choice) != 3 or type(choice[0]) is not int or choice[0] not in range(16):
        return False
    step, terms, last = choice
    return (type(last) is bool and type(terms) is list and len(terms) <= 51
            and all(type(t) is list and len(t) == 3 and all(type(n) is int for n in t)
                    and 0 <= t[1] < 2**24 and 0 < t[2] <= 5 for t in terms)
            and player_ids([t[0] for t in terms], len(terms)))


# The Front office screen: what each question carries, with its check. The reader answers them too.
FRONT = {"market": (None, None), "winter": (None, None), "deal": ("deal", is_deal),
         "shop": ("player", lambda player: player_ids([player], 1)),
         "signing": ("players", lambda players: player_ids(players, 2)), "check": ("choice", is_choice)}
# The styles a club's manager can have.
MANAGERS = ("Balanced", "Quick hook", "Trusts his starters", "Uses his bench", "Bold on the bases",
            "By the numbers", "Old school")
# What the front office saves. Each has the same card as the question that looks at it first.
DEEDS = {"trade": "deal", "contract": "signing", "choose": "check"}


def front_card(data, question):
    key, good = FRONT[question]
    if key is None:
        return {}
    if not good(data.get(key)):
        raise LeagueError("Choose players or picks of this league and their terms.")
    return {key: data[key]}


def ask(saves, filename, stamp, root, env, data, jobs):
    """Answer a question about a league's statistics. The first one opens the save, which takes a
    while late in a season, and the simulator then holds it open until the save changes."""
    if data["action"] in FRONT:
        fields = front_card(data, data["action"])
    elif data["action"] == "past":
        fields = {"page": data.get("page")}
        if type(fields["page"]) is not str or not 0 < len(fields["page"]) <= 60:
            raise LeagueError("Choose a page of the league's history.")
    else:
        fields = {key: data.get(key) for key in ("season", "level", *QUESTIONS[data["action"]])}
        if any(type(value) is not int or not 0 <= value < 2**31 for value in fields.values()):
            raise LeagueError("Choose a season and a player of this league.")
    reader = jobs.reader
    if not reader or jobs.reading != (filename, stamp):
        gone = "Could not read the league. Try again, or reopen it."
        reader = jobs.start("reader", gone, simulator(root, ["browse", str(saves / filename)]), root, env)
        if not reader:
            raise LeagueError(gone)
        jobs.reading = (filename, stamp)
    try:
        return reader.ask({"do": data["action"], **fields})
    except Stopped:
        jobs.end("reader")
        raise


def request(saves, root, env, data, jobs):
    if type(data) is dict and type(data.get("action")) is str and data["action"] in ORDERS:
        return order(data, jobs)
    if isinstance(data, dict) and data.get("action") == "resume":
        if not jobs.practice or jobs.practice.name != data.get("name"):
            raise LeagueError("The live game has ended.")
        return json.dumps(jobs.practice.snapshot).encode()
    if type(data) is not dict or data.get("action") not in (
            "list", "create", "open", "day", "season", "club", "lineup", "pitching", "move", "automatic", "office", "manager", "answer",
            "watch", "manage", "finish", "abandon", "replay", "box", "copy", "restore", "practice", "history", "keep", "seen", *QUESTIONS,
            *FRONT, *DEEDS):
        raise LeagueError("Unknown league action.")
    action = data["action"]
    saves.mkdir(mode=0o700, exist_ok=True)
    with directory(saves) as folder:
        if action == "seen":
            return read_news(folder, data)  # It waits for nothing: days may be playing.
        try:
            # Also serialize two launcher windows or processes.
            fcntl.flock(folder, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise LeagueError("Another window is saving a league. Try again shortly.") from None
        if action == "list":
            library = list_leagues(folder)
            if jobs.practice:
                library["live"] = jobs.practice.name
            return library
        if (action in ("practice", "manage", "finish", "abandon") and jobs.practice
                and jobs.practice.snapshot["recording"].get("practice")):
            raise LeagueError("Leave the practice game first.")
        name = check_name(data.get("name"))
        if action == "restore":
            # A new league from a point. The league it comes from is not touched, and need not exist.
            point = {key: data.get(key) for key in ("name", "season", "end")}
            if point not in restore_points(folder):
                raise LeagueError("The league no longer keeps that point. Open Leagues again.")
            kept = "season-%d-%s.bbl" % (point["season"], "end" if point["end"] else "start")
            copy_league(saves, folder, os.path.join("backups", name, kept), check_name(data.get("to")) + ".bbl",
                        root, env, jobs)
            return list_leagues(folder)
        filename = name + ".bbl"
        stamp = revision(folder, filename)
        args = [action, str(saves / filename)]
        if action == "create":
            if stamp is not None:
                raise LeagueError("That league already exists. Open it or choose a different name.")
            seed = data.get("seed")
            if not isinstance(seed, str) or not re.fullmatch(r"[0-9]{1,20}", seed) or int(seed) >= 2**64:
                raise LeagueError("Use a whole number from 0 through 18446744073709551615.")
            source = history_source(saves, folder, data)
            args.append(seed if source == "none" else seed + " " + source)
        elif stamp is None:
            raise LeagueError("This league is no longer available.")
        elif action == "copy":
            copy_league(saves, folder, filename, check_name(data.get("to")) + ".bbl", root, env, jobs)
            return list_leagues(folder)
        elif action == "keep":
            keep_history(saves, folder, filename, check_name(data.get("to")) + HISTORY, root, env, jobs)
            return list_leagues(folder)
        elif action != "open":
            if data.get("revision") != stamp:
                raise LeagueError("This league has changed. Open it again before saving.")
            if action in QUESTIONS or action in FRONT:
                return ask(saves, filename, stamp, root, env, data, jobs)
            if action not in ("replay", "box", "practice"):
                jobs.end("reader")  # Nothing reads a save while it is written.
            if action in ("finish", "abandon"):
                jobs.end("practice")  # The game is not played any further.
            if action == "club":
                club = data.get("club")
                if type(club) is not int or club not in range(30):
                    raise LeagueError("Choose a club in this league.")
                args.append(str(club))
            elif action == "lineup":
                card = [data.get(key) for key in ("defense", "vsRight", "vsLeft")]
                for ids in card:
                    if not player_ids(ids, 9):
                        raise LeagueError("Choose nine different hitters for the lineup.")
                args.append(json.dumps(card, separators=(",", ":")))
            elif action == "pitching":
                rotation, pen = data.get("rotation"), data.get("bullpen")
                if (not player_ids(rotation, 5) or type(pen) is not list or len(pen) > 26
                        or not all(type(job) is list and len(job) == 2 and player_ids(job[:1], 1)
                                   and job[1] in ("Closer", "Setup", "Middle", "Long") for job in pen)):
                    raise LeagueError("Choose five starters and a role for each other pitcher.")
                args.append(json.dumps([rotation, pen], separators=(",", ":")))
            elif action == "move":
                card = [data.get("up"), data.get("down")]
                if not player_ids(card, 2):
                    raise LeagueError("Choose a player to call up and a player to send down.")
                args.append(json.dumps(card, separators=(",", ":")))
            elif action == "history":
                source = history_source(saves, folder, data)
                if source == "none":
                    raise LeagueError("Choose a new history or a saved history.")
                args.append(source)
            elif action == "office":
                board, scouting = data.get("board"), data.get("scouting")
                switches = [data.get(job) for job in ("autoDraft", "autoTrades", "autoMoves", "offers",
                                                      "autoContracts", "autoSignings", "autoCuts")]
                if (type(board) is not list or len(board) > 15 or not player_ids(board, len(board))
                        or any(type(job) is not bool for job in switches)
                        or scouting not in (None, "Easy", "Normal", "Hard")):
                    raise LeagueError("Choose up to 15 prospects, and what your assistant does.")
                args.append(json.dumps([board, switches, scouting], separators=(",", ":")))
            elif action in DEEDS:
                card, = front_card(data, DEEDS[action]).values()
                args.append(json.dumps(card, separators=(",", ":")))
            elif action == "answer":
                if type(data.get("yes")) is not bool:
                    raise LeagueError("Take the trade or refuse it.")
                args.append(json.dumps(data["yes"]))
            elif action == "manager":
                man = data.get("man")  # One who has no club; else the best of a style.
                if type(man) is int and 0 <= man < 2**31:
                    args.append(str(man))
                elif man is None and data.get("style") in MANAGERS:
                    args.append(data["style"])
                else:
                    raise LeagueError("Choose a manager from the list.")
            elif action == "automatic":
                pass  # It needs nothing but the league.
            elif action == "practice":
                club = data.get("opponent")
                if type(club) is not int or club not in range(30) or data.get("place") not in ("home", "away"):
                    raise LeagueError("Choose another club and where to play.")
                args += [str(club), data["place"], str(secrets.randbits(32))]
                return jobs.start_game(name, simulator(root, args), root, env, practice=True)
            elif action == "day":
                day = data.get("day")
                if type(day) is not int or not 0 < day < 2**16:
                    raise LeagueError("Choose the next day on the schedule.")
                args.append(str(day))
            elif action == "season":
                season = data.get("season")
                if type(season) is not int or not 0 < season < 2**16:
                    raise LeagueError("Choose the next season.")
                args.append(str(season))
            else:
                game = data.get("game")
                if type(game) is not int or not 0 < game < 2**32:
                    raise LeagueError("Choose a game on the schedule.")
                args.append(str(game))
                if action == "manage":
                    # The save knows the newest window by this name and takes no pitch from an older one.
                    args.append(secrets.token_hex(8))
                    return jobs.start_game(name, simulator(root, args), root, env)
        view = execute(root, env, args, jobs)
        if action in ("replay", "box"):
            return view
        # The day can have begun or ended a season.
        read = news_read(folder).get("%s %s" % (name, view.get("seed")), 0)
        return {**view, "name": name, "revision": revision(folder, filename), "points": restore_points(folder),
                "newsRead": read}
