"""Private Linux launcher files. No recursive removal, including on failures."""
from contextlib import contextmanager, ExitStack
import ctypes
import fcntl
import json
import os
from pathlib import Path
import stat
import tempfile


@contextmanager
def directory(name, parent=None):
    fd = os.open(name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def create(parent, name):
    """Only a single new file in an already opened directory."""
    if not name or "/" in name:
        raise ValueError("Invalid file name")
    flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW
    return os.fdopen(os.open(name, flags, 0o600, dir_fd=parent), "wb")


def read_file(parent, name):
    with os.fdopen(os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent), "rb") as file:
        if not stat.S_ISREG(os.fstat(file.fileno()).st_mode):
            raise ValueError("Expected a regular file")
        return file.read()


def publish(parent, temporary, name):
    # rename() alone can silently replace even a pre-existing empty directory.
    rename = ctypes.CDLL(None, use_errno=True).renameat2
    if rename(parent, os.fsencode(temporary), parent, os.fsencode(name), 1):  # RENAME_NOREPLACE
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), name)


def _start_time(pid):
    # /proc/PID/stat field 22, after the parenthesized name (which can contain spaces).
    try:
        return int(Path(f"/proc/{pid}/stat").read_bytes().rsplit(b")", 1)[1].split()[19])
    except FileNotFoundError:
        return None


def _identity(fd):
    info = os.fstat(fd)
    return [info.st_dev, info.st_ino]


def _still_here(parent, name, fd):
    return os.path.samestat(os.fstat(fd), os.stat(name, dir_fd=parent, follow_symlinks=False))


def _stamp(info):
    if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
        raise ValueError("Unexpected session entry")
    return [info.st_dev, info.st_ino, info.st_ctime_ns, info.st_size]


MANIFEST = "session.jsonl"


def _cleanup(parent, name):
    with directory(name, parent) as root:
        # Serialize concurrent sweeps. Never trust path names from a manifest
        # for removal: compare it to the entire directory before unlinking.
        fcntl.flock(root, fcntl.LOCK_EX | fcntl.LOCK_NB)
        rows = read_file(root, MANIFEST).splitlines()
        header = json.loads(rows[0])
        pid, start = header["pid"], header["start"]
        if type(pid) is not int or type(start) is not int or min(pid, start) <= 0:
            return
        if _start_time(pid) == start:
            return
        with directory("public", root) as public:
            manifest = os.stat(MANIFEST, dir_fd=root, follow_symlinks=False)
            if (header["name"] != name or header["root"] != _identity(root)
                    or header["public"] != _identity(public)
                    or header["manifest"] != _stamp(manifest)[:2]):
                return
            files = {}
            for folder, fd in ((".", root), ("public", public)):
                for entry in os.listdir(fd):
                    if fd == root and entry in (MANIFEST, "public"):
                        continue
                    files[folder, entry] = _stamp(os.stat(entry, dir_fd=fd, follow_symlinks=False))
            recorded = {(d, n): stamp for d, n, stamp in map(json.loads, rows[1:])}
            if files != recorded or len(files) != len(rows) - 1:
                return
            if not _still_here(parent, name, root) or not _still_here(root, "public", public):
                return
            for (folder, entry), stamp in files.items():
                fd = public if folder == "public" else root
                if _stamp(os.stat(entry, dir_fd=fd, follow_symlinks=False)) != stamp:
                    return
                os.unlink(entry, dir_fd=fd)
            if _still_here(root, "public", public):
                os.rmdir("public", dir_fd=root)
            if _stamp(os.stat(MANIFEST, dir_fd=root, follow_symlinks=False)) == _stamp(manifest):
                os.unlink(MANIFEST, dir_fd=root)
            if _still_here(parent, name, root):
                os.rmdir(name, dir_fd=parent)


def cleanup_sessions(folder):
    with directory(folder) as parent:
        for name in os.listdir(parent):
            if name.startswith("threejs-"):
                try:
                    _cleanup(parent, name)
                except (OSError, ValueError, KeyError, IndexError, TypeError, RecursionError):
                    continue  # Unknown, incomplete, locked or inaccessible. Leave it alone.


class Workspace:
    """Pin both directories and journal each exclusive creation from its open file."""
    def __init__(self, folder):
        folder.mkdir(parents=True, exist_ok=True)
        cleanup_sessions(folder)
        self.path = Path(tempfile.mkdtemp(prefix="threejs-", dir=folder.resolve()))
        with ExitStack() as stack:
            self.root = stack.enter_context(directory(self.path))
            fcntl.flock(self.root, fcntl.LOCK_EX)
            os.mkdir("public", dir_fd=self.root)
            self.public = stack.enter_context(directory("public", self.root))
            self.manifest = stack.enter_context(create(self.root, MANIFEST))
            self.journal = []
            self._record(dict(name=self.path.name, pid=os.getpid(), start=_start_time(os.getpid()),
                              root=_identity(self.root), public=_identity(self.public),
                              manifest=_identity(self.manifest.fileno())))
            self.handles = stack.pop_all()

    def _record(self, row):
        self.journal.append(row)
        self.manifest.write(json.dumps(row).encode() + b"\n")
        self.manifest.flush()

    def verify(self):
        for path, fd in ((self.path, self.root), (self.path / "public", self.public)):
            if path.resolve(strict=True) != path or not os.path.samestat(path.lstat(), os.fstat(fd)):
                raise OSError("The game folder was moved or replaced.")

    @contextmanager
    def output(self, name, *, public=True):
        self.verify()
        with create(self.public if public else self.root, name) as file:
            try:
                yield file
            finally:
                file.flush()
                self._record(["public" if public else ".", name, _stamp(os.fstat(file.fileno()))])

    def discard(self, path):
        """Retire one recording we created, using the same checks as session cleanup."""
        self.verify()
        folder, fd = ("public", self.public) if path.parent == self.path / "public" else (".", self.root)
        if path.parent != (self.path / folder) or not _still_here(self.root, MANIFEST, self.manifest.fileno()):
            raise OSError("The recording or session journal was moved.")
        _stamp(os.fstat(self.manifest.fileno()))  # Refuse hard links before rewriting the journal.
        rows = [json.loads(line) for line in read_file(self.root, MANIFEST).splitlines()]
        entry = [folder, path.name, _stamp(os.stat(path.name, dir_fd=fd, follow_symlinks=False))]
        if rows != self.journal or entry not in rows:
            raise OSError("The recording or session journal changed.")
        os.unlink(path.name, dir_fd=fd)
        self.journal.remove(entry)
        self.manifest.seek(0)
        self.manifest.writelines(json.dumps(row).encode() + b"\n" for row in self.journal)
        self.manifest.truncate()
        self.manifest.flush()

    def close(self):
        self.handles.close()
