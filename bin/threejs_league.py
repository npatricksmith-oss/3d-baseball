"""Local league saves for a freshly built Three.js viewer."""

import fcntl
import json
import os
import re
import signal
import stat
import subprocess
from threading import Condition

from threejs_files import directory


class LeagueError(Exception):
    pass


NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9 _-]{0,39}")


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
    return stamp


def _kill_group(pid):
    try:
        os.killpg(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


class Jobs:
    """One launcher's league requests, including Cargo's child processes."""

    def __init__(self):
        self._condition = Condition()
        self._closed = False
        self._active = 0
        self._groups = set()

    def cancel(self):
        with self._condition:
            self._closed = True
            for pid in self._groups:
                _kill_group(pid)

    def wait(self):
        with self._condition:
            self._condition.wait_for(lambda: not self._active)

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


def execute(root, env, args, jobs):
    command = ["cargo", "run", "--quiet", "--manifest-path", str(root / "sim/Cargo.toml"),
               "--release", "--locked", "-p", "bb_league", "--example", "three_league", "--"]
    result = jobs.run(command + args, root, env)
    if args[0] == "replay":
        if result.returncode:
            raise LeagueError("Could not verify this replay against the saved result. Reopen the league to check the day.")
        # Pass the whole-game recording straight through. Rebuilding the
        # timeline as Python objects would take many times its size.
        return result.stdout
    if result.returncode:
        raise LeagueError("The league could not be loaded or saved. Reopen it to check its last saved day.")
    return json.loads(result.stdout)


def request(saves, root, env, data, jobs):
    if type(data) is not dict or data.get("action") not in ("list", "create", "open", "day", "club", "watch", "replay"):
        raise LeagueError("Unknown league action.")
    action = data["action"]
    saves.mkdir(mode=0o700, exist_ok=True)
    with directory(saves) as folder:
        try:
            # Also serialize two launcher windows or processes.
            fcntl.flock(folder, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise LeagueError("Another window is saving a league. Try again shortly.") from None
        if action == "list":
            names = []
            for filename in os.listdir(folder):
                name = filename[:-4]
                if not filename.endswith(".bbl") or not NAME.fullmatch(name) or name != name.strip():
                    continue
                try:
                    if revision(folder, filename):
                        names.append(name)
                except LeagueError:
                    continue
            return {"saves": sorted(names, key=str.casefold)}
        name = data.get("name")
        if not isinstance(name, str) or not NAME.fullmatch(name) or name != name.strip():
            raise LeagueError("Use 1–40 letters, numbers, spaces, underscores or dashes. Start with a letter or number.")
        filename = name + ".bbl"
        stamp = revision(folder, filename)
        args = [action, str(saves / filename)]
        if action == "create":
            if stamp is not None:
                raise LeagueError("That league already exists. Open it or choose a different name.")
            seed = data.get("seed")
            if not isinstance(seed, str) or not re.fullmatch(r"[0-9]{1,20}", seed) or int(seed) >= 2**64:
                raise LeagueError("Use a whole number from 0 through 18446744073709551615.")
            args.append(seed)
        elif stamp is None:
            raise LeagueError("This league is no longer available.")
        elif action != "open":
            if data.get("revision") != stamp:
                raise LeagueError("This league has changed. Open it again before saving.")
            if action == "club":
                club = data.get("club")
                if type(club) is not int or club not in range(30):
                    raise LeagueError("Choose a club in this league.")
                args.append(str(club))
            elif action == "day":
                day = data.get("day")
                if type(day) is not int or not 0 < day < 2**16:
                    raise LeagueError("Choose the next day on the schedule.")
                args.append(str(day))
            else:
                game = data.get("game")
                if type(game) is not int or not 0 < game < 2**32:
                    raise LeagueError("Choose a scheduled game for My club.")
                args.append(str(game))
        view = execute(root, env, args, jobs)
        if action == "replay":
            return view
        return {**view, "name": name, "revision": revision(folder, filename)}


def respond(handler, saves, root, env):
    host = "127.0.0.1:%d" % handler.server.server_port
    headers = handler.headers
    if (headers.get("Host") != host or headers.get("Origin") != "http://" + host
            or headers.get_content_type() != "application/json" or "Transfer-Encoding" in headers):
        handler.send_error(403)
        return
    try:
        length = int(headers.get("Content-Length", "0"))
        if not 0 < length <= 1024:
            raise ValueError()
        data = json.loads(handler.rfile.read(length))
        result = handler.server.leagues.request(saves, root, env, data)
        status = 200
    except LeagueError as error:
        result, status = {"error": str(error)}, 409
    except (ValueError, RecursionError):
        result, status = {"error": "Invalid league data."}, 400
    except OSError:
        result, status = {"error": "Could not access the local league folder or simulator."}, 500
    payload = result if isinstance(result, bytes) else json.dumps(result).encode()
    handler.send_response(status)
    handler.send_header("Content-Type", "application/json")
    handler.send_header("Content-Length", str(len(payload)))
    handler.end_headers()
    handler.wfile.write(payload)
