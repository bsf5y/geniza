"""Tests for bin/recall. Run with: python3 -m unittest discover -s tests

Each test gets a fresh, empty memory store (a temporary git repository) through MEMORY_DIR, so the project's
own memory is never touched. Pure functions are tested by importing bin/recall as a module.
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RECALL = ROOT / "bin" / "recall"


def load_module():
    loader = importlib.machinery.SourceFileLoader("recall_mod", str(RECALL))
    spec = importlib.util.spec_from_loader("recall_mod", loader)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["recall_mod"] = mod
    loader.exec_module(mod)
    return mod


recall = load_module()


class Store(unittest.TestCase):
    """Base class: a fresh memory store in a temporary git repository."""

    def setUp(self):
        self.dir = Path(tempfile.mkdtemp(prefix="recall-test-"))
        (self.dir / "thoughts").mkdir()
        (self.dir / "engrams").mkdir()
        self.git("init", "-q")
        self.git("config", "user.name", "Test User")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "commit.gpgsign", "false")

    def tearDown(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def git(self, *a, check=True) -> subprocess.CompletedProcess:
        return subprocess.run(["git", "-C", str(self.dir), *a], capture_output=True, text=True, check=check)

    def env(self, **extra) -> dict:
        env = {k: v for k, v in os.environ.items()
               if k not in ("CLAUDECODE", "AI_AGENT", "THOUGHT_AUTHOR", "THOUGHT_PARENT", "THOUGHT_AGENT",
                            "CLAUDE_CODE_SESSION_ID", "NO_COLOR")}
        env["MEMORY_DIR"] = str(self.dir)
        env.update(extra)
        return env

    def run_recall(self, *args, stdin: str | None = None, ok: bool = True, **env) -> subprocess.CompletedProcess:
        r = subprocess.run([sys.executable, str(RECALL), *args], capture_output=True, text=True, input=stdin,
                           env=self.env(**env))
        if ok and r.returncode != 0:
            self.fail(f"recall {' '.join(args)} failed ({r.returncode}):\n{r.stdout}\n{r.stderr}")
        if ok is False and r.returncode == 0:
            self.fail(f"recall {' '.join(args)} unexpectedly succeeded:\n{r.stdout}\n{r.stderr}")
        return r

    def out(self, *args, **kw) -> str:
        return self.run_recall(*args, **kw).stdout.strip()

    def commit(self, msg="commit"):
        self.git("add", "-A")
        self.git("commit", "-q", "--no-verify", "-m", msg)

    # builders
    def thought(self, title="T", kind="input", parent=None, body="body", **kw) -> str:
        args = ["new", "--author", "ai:test", "--kind", kind, "--title", title, "--body", body]
        if parent:
            args += ["--parent", parent]
        for k, v in kw.items():
            args += [f"--{k.replace('_', '-')}", v]
        return self.out(*args)

    def topic(self, path, parent, **kw) -> str:
        return self.out("topic", "new", path, "--description", f"About {path}.", "--parent", parent,
                        "--author", "ai:test", **kw)

    def engram(self, title="E", src=None, topic=None, body="Body.", kind="decision", extra=()) -> str:
        args = ["engram", "new", "--author", "ai:test", "--kind", kind, "--title", title, "--from", src,
                "--body", body, *extra]
        if topic:
            args += ["--topic", topic]
        return self.out(*args)

    def show(self, ref) -> dict:
        return json.loads(self.out("show", ref, "--json", "--body"))

    def files(self, realm="") -> list[Path]:
        return sorted(p for p in (self.dir / realm).rglob("*.md")
                      if p.name not in ("README.md", "INDEX.md", "TEMPLATE.md") and ".git" not in p.parts)


class TreeTests(Store):
    def test_no_engrams_keeps_thoughts_below_engrams(self):
        """Defect 1: a thought whose first parent is an engram must still be drawn when engrams are hidden."""
        a = self.thought("Root input")
        e = self.engram("An engram", a)
        b = self.thought("Reply to the engram", parent=e)
        c = self.thought("Child of the reply", parent=b)
        full = self.out("tree", "--no-color")
        hidden = self.out("tree", "--no-color", "--no-engrams")
        for x in (a, b, c):
            self.assertIn(x[-8:], full)
            self.assertIn(x[-8:], hidden)
        self.assertNotIn(e[-8:], hidden)
        # the reply hangs under the engram's source thought
        lines = hidden.splitlines()
        self.assertTrue(lines[0].startswith(a.replace("-", "")[-8:]))
        self.assertTrue(any(b[-8:] in ln and ln.startswith("└── ") for ln in lines), hidden)


if __name__ == "__main__":
    unittest.main()
