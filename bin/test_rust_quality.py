"""Exercise the comparison with the installed tools and a tiny offline crate."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class RustQuality(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.source = self.root / "sim/src/lib.rs"
        self.source.parent.mkdir(parents=True)
        golden = self.root / "analysis/oracle/golden"
        golden.mkdir(parents=True)
        (golden / "fixture").touch()
        (self.root / "sim/Cargo.toml").write_text(
            '[package]\nname = "quality_probe"\nversion = "0.1.0"\nedition = "2024"\n'
        )
        checker = Path(__file__).with_name("check-rust-quality.py")
        (self.root / "bin").mkdir()
        self.checker = shutil.copy(checker, self.root / "bin")
        self.source.write_text("pub fn probe(n: u32) -> u32 {\n    n\n}\n")
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.root / "sim", check=True)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)

    def snapshot(self):
        subprocess.run(["git", "add", "sim/src", "sim/Cargo.toml", "sim/Cargo.lock", "analysis"],
                       cwd=self.root, check=True)
        return subprocess.check_output(["git", "write-tree"], cwd=self.root, text=True).strip()

    def check(self, base):
        return subprocess.run(
            [sys.executable, self.checker, base], cwd=self.root, text=True,
            env={**os.environ, "CARGO_TARGET_DIR": str(self.root / "target")},
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )

    def test_existing_findings_and_fixes_pass(self):
        clean = self.source.read_text()
        self.source.write_text("pub fn probe(n:u32)->u32{ n.clone() }\n")
        base = self.snapshot()
        for code in (self.source.read_text(), clean):
            self.source.write_text(code)
            result = self.check(base)
            self.assertEqual(result.returncode, 0, result.stdout)

    def test_increases_and_build_errors_fail(self):
        base = self.snapshot()
        for code, expected in [
            ("pub fn probe(n:u32)->u32{ n }\n", "rustfmt increased"),
            ("pub fn probe(n: u32) -> u32 {\n    n.clone()\n}\n", "clippy::clone_on_copy increased"),
            ("pub fn probe() {\n    missing();\n}\n", "cannot find function"),
        ]:
            with self.subTest(expected=expected):
                self.source.write_text(code)
                # Simulate a rewrite that Cargo cannot distinguish by timestamp.
                os.utime(self.source, (1, 1))
                result = self.check(base)
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertIn(expected, result.stdout)


if __name__ == "__main__":
    unittest.main()
