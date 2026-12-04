"""Tests for bin/recall. Run with: python3 -m unittest discover -s tests

Each test gets a fresh, empty memory store (a temporary git repository) through MEMORY_DIR, so the project's
own memory is never touched. Pure functions are tested by importing bin/recall as a module.
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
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


class CommandLineTests(Store):
    def test_unknown_command(self):
        """Defect 10: an unknown command is reported as such, not looked up as an ID."""
        r = self.run_recall("foo", ok=False)
        self.assertIn("unknown command 'foo'", r.stderr)
        r = self.run_recall("--version", ok=False)
        self.assertIn("unrecognized arguments: --version", r.stderr)

    def test_default_tree(self):
        a = self.thought("Root")
        self.assertIn(a[-8:], self.out())
        self.assertIn(a[-8:], self.out(a[-8:]))
        self.assertIn(a[-8:], self.out("--depth", "1", "--no-color"))
        self.assertIn("usage: recall", self.out("--help"))


class SearchTests(Store):
    def test_author_filter_is_exact(self):
        """Smaller items: --author matches the kind, the full author, or the name, never a substring."""
        h = self.out("new", "--author", "human:aiden", "--title", "H", "--body", "x")
        a = self.out("new", "--author", "ai:claude", "--title", "A", "--body", "x")
        ids = lambda *f: [x["id"] for x in json.loads(self.out("search", "--json", "--oldest-first", *f))]
        self.assertEqual(ids("--author", "ai"), [a])
        self.assertEqual(ids("--author", "human"), [h])
        self.assertEqual(ids("--author", "aiden"), [h])
        self.assertEqual(ids("--author", "ai:claude"), [a])
        self.assertEqual(ids("--author", "aid"), [])

    def test_browse_is_newest_first(self):
        """A3: search with no terms lists the newest items first; --oldest-first restores the old order."""
        ids = [self.thought(f"T{i}") for i in range(3)]
        got = [h["id"] for h in json.loads(self.out("search", "--json"))]
        self.assertEqual(got, ids[::-1])
        got = [h["id"] for h in json.loads(self.out("search", "--json", "--oldest-first", "--limit", "2"))]
        self.assertEqual(got, ids[:2])


class JsonTests(Store):
    """A2: tree, engrams, ancestry, and check have machine-readable output."""

    def test_json_outputs(self):
        a = self.thought("Root")
        self.topic("meta", a)
        e = self.engram("E", a, topic="meta")
        b = self.thought("Reply", parent=e)
        tree = json.loads(self.out("tree", "--json"))
        self.assertEqual(tree[0]["id"], a)
        kids = {k["id"]: k for k in tree[0]["children"]}
        self.assertIn(e, kids)
        self.assertEqual(kids[e]["children"][0]["id"], b)
        shallow = json.loads(self.out("tree", "--json", "--depth", "0"))
        self.assertNotIn("children", shallow[0])
        self.assertGreater(shallow[0]["children_hidden"], 0)
        topo = json.loads(self.out("engrams", "--json"))
        self.assertEqual(topo["subtopics"][0]["topic"], "meta")
        self.assertEqual(topo["subtopics"][0]["engrams"][0]["id"], e)
        anc = json.loads(self.out("ancestry", b, "--json"))
        self.assertEqual([x["id"] for x in anc["chain"]], [a, e, b])
        chk = json.loads(self.out("check", "--json"))
        self.assertTrue(chk["ok"])
        self.assertEqual(chk["errors"], [])


class OrientTests(Store):
    def test_orient_is_bounded_and_hides_superseded(self):
        """A1: the orientation output does not grow with memory, and superseded versions are hidden."""
        ids = [self.thought(f"Input {i}") for i in range(8)]
        e = self.engram("Old", ids[-1], extra=("--status", "decided"))
        e2 = self.out("engram", "supersede", e, "--from", ids[-1], "--author", "ai:test", "--body", "v2")
        o = json.loads(self.out("orient", "--json", "--recent", "3"))
        self.assertEqual([r["id"] for r in o["recent_inputs"]], ids[::-1][:3])
        self.assertEqual(o["recent_inputs"][0]["engrams"], [e2])
        self.assertEqual([x["id"] for x in o["in_flight"]], [e2])
        self.assertEqual(o["counts"]["superseded_engrams"], 1)
        text = self.out("orient", "--no-color")
        self.assertNotIn(e[-8:], text)
        self.assertIn("Recent inputs", text)


class TopicIdentityTests(Store):
    def test_topology_thoughts_carry_from_and_to(self):
        """M3: topology thoughts record the topic paths they act on as fields, not only in their titles."""
        inp = self.thought("Input")
        made = self.out("topic", "new", "a/b", "--parents", "--description", "d", "--parent", inp,
                        "--author", "ai:test").splitlines()
        self.assertEqual([self.show(x)["to"] for x in made], ["a/", "a/b/"])
        r = self.out("topic", "rename", "a/b", "c", "--parent", inp, "--author", "ai:test")
        self.assertEqual((self.show(r)["from"], self.show(r)["to"]), ("a/b/", "a/c/"))
        m = self.out("topic", "move", "a/c", "--root", "--parent", inp, "--author", "ai:test")
        self.assertEqual((self.show(m)["from"], self.show(m)["to"]), ("a/c/", "c/"))
        e = self.engram("E", inp, topic="c")
        mv = self.out("engram", "move", e, "--root", "--parent", inp, "--author", "ai:test")
        self.assertEqual(self.show(mv)["to"], "/")
        self.out("check")


class TopologyFailureTests(Store):
    """Defect 2: a topology command that fails must change nothing, and record nothing."""

    def setUp(self):
        super().setUp()
        self.inp = self.thought("Input")
        self.topic("tooling", self.inp)
        self.before = sorted(p.relative_to(self.dir) for p in self.dir.rglob("*") if ".git" not in p.parts)

    def assert_unchanged(self):
        after = sorted(p.relative_to(self.dir) for p in self.dir.rglob("*") if ".git" not in p.parts)
        self.assertEqual(self.before, after)

    def test_rename_without_author(self):
        self.run_recall("topic", "rename", "tooling", "toolz", "--parent", self.inp, ok=False, CLAUDECODE="1")
        self.assert_unchanged()

    def test_new_without_author(self):
        self.run_recall("topic", "new", "zzz", "--description", "d", "--parent", self.inp, ok=False, CLAUDECODE="1")
        self.assert_unchanged()

    def test_move_without_author(self):
        self.topic("other", self.inp)
        self.before = sorted(p.relative_to(self.dir) for p in self.dir.rglob("*") if ".git" not in p.parts)
        self.run_recall("topic", "move", "other", "--under", "tooling", "--parent", self.inp, ok=False,
                        CLAUDECODE="1")
        self.assert_unchanged()

    def test_rename_onto_existing(self):
        self.topic("other", self.inp)
        self.before = sorted(p.relative_to(self.dir) for p in self.dir.rglob("*") if ".git" not in p.parts)
        self.run_recall("topic", "rename", "tooling", "other", "--parent", self.inp, "--author", "ai:test", ok=False)
        self.assert_unchanged()

    def test_engram_move_blocked_records_nothing(self):
        e = self.engram("E", self.inp)
        self.topic("other", self.inp)
        name = next(p.name for p in self.files("engrams"))
        (self.dir / "engrams" / "other" / name).mkdir()  # something already occupies the destination
        self.before = sorted(p.relative_to(self.dir) for p in self.dir.rglob("*") if ".git" not in p.parts)
        self.run_recall("engram", "move", e, "--topic", "other", "--parent", self.inp, "--author", "ai:test", ok=False)
        self.assert_unchanged()

    def test_successful_rename_and_move(self):
        self.topic("other", self.inp)
        self.out("topic", "rename", "tooling", "tools", "--parent", self.inp, "--author", "ai:test")
        self.out("topic", "move", "other", "--under", "tools", "--parent", self.inp, "--author", "ai:test")
        self.assertTrue((self.dir / "engrams" / "tools" / "other" / "README.md").exists())
        self.assertIn("# tools", (self.dir / "engrams" / "tools" / "README.md").read_text())
        self.out("check")


class SummaryTests(Store):
    def test_resolution_makes_summary_stale(self):
        """Defect 3: resolving a question in a source changes the view's content, so the summary is stale."""
        inp = self.thought("Input")
        e = self.engram("E", inp, body="Text.\n\n## Open questions\n\n- Is it blue?\n")
        self.out("summarize", "--author", "ai:test", "--title", "P", "--view", f"--id {e}", "--parent", inp)
        self.assertIn("fresh", self.out("summaries", "--no-color"))
        key = json.loads(self.out("questions", "--json"))[0]["key"]
        self.out("resolve", key, "--answer", "yes", "--parent", inp, "--author", "ai:test")
        self.assertIn("stale", self.out("summaries", "--no-color"))
        self.out("refresh", "--author", "ai:test")
        self.assertIn("fresh", self.out("summaries", "--no-color"))

    def test_synthesis_with_headings_survives_refresh(self):
        """Smaller items: a synthesis may contain its own `## ` headings, even `## Digest`."""
        inp = self.thought("Input")
        e = self.engram("E", inp)
        synth = "Intro.\n\n## Findings\n\nOne.\n\n## Digest\n\nNot the generated one."
        s1 = self.out("summarize", "--author", "ai:test", "--title", "S", "--view", f"--id {e}", "--parent", inp,
                      "--body", synth)
        self.assertIn("Not the generated one.", self.show(s1)["body"])
        self.out("refresh", s1, "--force", "--author", "ai:test")
        newest = json.loads(self.out("summaries", "--json"))[0]["id"]
        self.assertNotEqual(newest, s1)
        body = self.show(newest)["body"]
        self.assertIn("## Findings\n\nOne.", body)
        self.assertIn("Not the generated one.", body)
        self.assertEqual(body.count(recall.DIGEST_MARK), 1)

    def test_refresh_force_or_body_needs_ids(self):
        """Defect 9: --force/--body without IDs must fail, not silently discard the input."""
        self.run_recall("refresh", "--author", "ai:test", "--force", "--body", "-", stdin="text", ok=False)
        self.run_recall("refresh", "--author", "ai:test", "--force", ok=False)

    def test_refresh_body_reaches_every_target(self):
        """Defect 9: with several IDs and --body -, every new version gets the synthesis."""
        inp = self.thought("Input")
        a = self.engram("A", inp)
        b = self.engram("B", inp)
        s1 = self.out("summarize", "--author", "ai:test", "--title", "S1", "--view", f"--id {a}", "--parent", inp)
        s2 = self.out("summarize", "--author", "ai:test", "--title", "S2", "--view", f"--id {b}", "--parent", inp)
        self.out("refresh", s1, s2, "--author", "ai:test", "--body", "-", stdin="The shared synthesis.")
        current = json.loads(self.out("summaries", "--json"))
        self.assertEqual(len(current), 2)
        for rec in current:
            self.assertIn("The shared synthesis.", self.show(rec["id"])["body"])


ALPHABET = "abc XYZ09-_.:,#'\"\\[]{}@&*!|>%`?/é→ "


def random_text(rng: random.Random, n: int) -> str:
    return "".join(rng.choice(ALPHABET) for _ in range(rng.randint(0, n)))


class TimeFilterTests(unittest.TestCase):
    def test_since_until_compare_instants(self):
        """Smaller items: --since/--until compare instants, not strings, across UTC offsets."""
        a = recall.Item(Path("a.md"), {"id": "a", "created": "2026-12-04T23:30:00-06:00"}, "", "thought")  # 05:30Z
        b = recall.Item(Path("b.md"), {"id": "b", "created": "2026-12-05T01:00:00+05:00"}, "", "thought")  # 20:00Z
        store = recall.Store([a, b])

        def sel(*flags):
            args = recall.parse_selection(" ".join(flags))
            return [t.id for t in (a, b) if recall.matches_filters(store, t, args)]
        self.assertEqual(sel("--since", "2026-12-04T21:00:00+00:00"), ["a"])
        self.assertEqual(sel("--until", "2026-12-04T21:00:00+00:00"), ["b"])
        self.assertEqual(sel("--since", "2026-12-05T05:30:00+00:00", "--until", "2026-12-05T05:30:00Z"), ["a"])
        self.assertEqual(sel("--since", "2026", "--until", "2026"), ["a", "b"])
        with self.assertRaises(SystemExit):
            sel("--since", "yesterday")


class AmbiguityTests(unittest.TestCase):
    def test_colliding_short_ids_are_shown_in_full(self):
        """Smaller items: when candidates share a short ID, the message gives full IDs."""
        ids = ["01a24179-7cfe-76d5-9e48-aaaa4e4c5e86", "01a24179-7cff-76d5-9e48-bbbb4e4c5e86"]
        items = [recall.Item(Path(f"{i}.md"), {"id": x, "title": f"T{i}"}, "", "thought") for i, x in enumerate(ids)]
        store = recall.Store(items)
        with self.assertRaises(SystemExit) as cm:
            store.resolve("4e4c5e86")
        self.assertIn(ids[0], str(cm.exception))
        self.assertIn(ids[1], str(cm.exception))


class FrontMatterTests(unittest.TestCase):
    def test_round_trip_property(self):
        """Defect 4 / B2: whatever dump_front_matter writes, parse_front_matter reads back unchanged."""
        rng = random.Random(1234)
        for _ in range(2000):
            meta = {"id": "01a24179-7cfe-76d5-9e48-d8bd4e4c5e86", "title": random_text(rng, 30).strip() or "t",
                    "agent": random_text(rng, 10).strip(),
                    "tags": [x for x in (random_text(rng, 8).strip() for _ in range(rng.randint(0, 4))) if x]}
            text = recall.dump_front_matter(meta) + "\nbody\n"
            parsed, body = recall.parse_front_matter(text)
            for k in meta:
                self.assertEqual(parsed[k], meta[k], f"{k!r} did not round-trip through:\n{text}")
            self.assertEqual(body, "\nbody\n")

    def test_quoted_list_with_commas(self):
        meta, _ = recall.parse_front_matter('---\nid: x\ntags: ["a,b", c, \'d, e\']\n---\n')
        self.assertEqual(meta["tags"], ["a,b", "c", "d, e"])

    def test_comment_after_quoted_value(self):
        meta, _ = recall.parse_front_matter('---\nid: x\ntitle: "a \\" # b"  # comment\n---\n')
        self.assertEqual(meta["title"], 'a " # b')

    @unittest.skipUnless(shutil.which("ruby"), "needs ruby for a real YAML parser")
    def test_dump_is_valid_yaml(self):
        """B2: every front matter block written must be valid YAML that reads back as the same strings."""
        rng = random.Random(99)
        alphabet = "ab Y0912-_.:,#'\"\\[]{}@&*!|>%`?/é "
        cases = []
        for _ in range(1500):
            meta = {"title": "".join(rng.choice(alphabet) for _ in range(rng.randint(1, 25))).strip() or "t",
                    "tags": ["".join(rng.choice(alphabet) for _ in range(rng.randint(1, 6))).strip() or "x"
                             for _ in range(rng.randint(0, 3))]}
            cases.append((meta, recall.dump_front_matter(meta)[4:-4]))
        cases += [({"title": t, "tags": []}, recall.dump_front_matter({"title": t, "tags": []})[4:-4])
                  for t in ("Input: the tree is", "yes", "No", "null", "~", "12", "1.5", "10:30", "2026-12-04",
                            "a #b", "a:", "-a", "@x", ":x", "0x1F", ".inf")]
        script = ("require 'yaml'; require 'json'; out = JSON.parse(STDIN.read).map { |d| "
                  "begin; YAML.safe_load(d, permitted_classes: [Date, Time]); rescue => e; {'error' => e.message}; "
                  "end }; puts JSON.generate(out, allow_nan: true)")
        r = subprocess.run(["ruby", "-e", script], input=json.dumps([d for _, d in cases]), capture_output=True,
                           text=True, check=True)
        for (meta, doc), got in zip(cases, json.loads(r.stdout)):
            self.assertEqual(got, meta, f"YAML reads this differently:\n{doc}")


class EngramTests(Store):
    def test_engram_new_requires_body(self):
        """Defect 6: no engram may be written with the template's placeholder text."""
        inp = self.thought("Input")
        self.run_recall("engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--from", inp,
                        ok=False)
        self.assertEqual(self.files("engrams"), [])

    def test_derived_statuses_cannot_be_set(self):
        """Defect 11: superseded and resolved are derived; recorded is for thoughts."""
        inp = self.thought("Input")
        for st in ("superseded", "resolved", "recorded"):
            self.run_recall("engram", "new", "--author", "ai:test", "--kind", "note", "--title", "X", "--from", inp,
                            "--body", "b", "--status", st, ok=False)


class QuestionTests(Store):
    def test_resolution_carries_to_new_version(self):
        """D4 / defect 5: a resolved question stays resolved in a later version that asks the same thing."""
        inp = self.thought("Input")
        body = "Text.\n\n## Open questions\n\n- Is it blue?\n- Is it red?\n"
        e = self.engram("E", inp, body=body)
        qs = {q["question"]: q["key"] for q in json.loads(self.out("questions", "--json"))}
        self.out("resolve", qs["Is it blue?"], "--answer", "yes", "--parent", inp, "--author", "ai:test")
        e2 = self.out("engram", "supersede", e, "--from", inp, "--author", "ai:test", "--body",
                      "Text v2.\n\n## Open questions\n\n- Is it blue?\n- Is it red?\n- Is it new?\n")
        e3 = self.out("engram", "supersede", e2, "--from", inp, "--author", "ai:test", "--body", body)
        for v in (e2, e3):
            got = {q["question"]: q["open"] for q in self.show(v)["questions"]}
            self.assertFalse(got["Is it blue?"], v)
            self.assertTrue(got["Is it red?"], v)
        self.run_recall("resolve", f"{e3}#{recall.question_hash('Is it blue?')}", "--answer", "again",
                        "--parent", inp, "--author", "ai:test", ok=False)

    def test_bullet_styles(self):
        """Smaller items: `* `, `+ `, and numbered lists are questions too; continuation lines join."""
        item = recall.Item(Path("x.md"), {"id": "x"}, "\n## Open questions\n\n- One?\n* Two?\n+ Three?\n"
                           "1. Four?\n2) Five,\n   continued?\n\n## Next\n\n- Not a question\n", "engram")
        self.assertEqual([q["text"] for q in recall.question_items(item)],
                         ["One?", "Two?", "Three?", "Four?", "Five, continued?"])

    def test_changed_question_text_does_not_carry(self):
        inp = self.thought("Input")
        e = self.engram("E", inp, body="## Open questions\n\n- Is it blue?\n")
        key = json.loads(self.out("questions", "--json"))[0]["key"]
        self.out("resolve", key, "--answer", "yes", "--parent", inp, "--author", "ai:test")
        e2 = self.out("engram", "supersede", e, "--from", inp, "--author", "ai:test", "--body",
                      "## Open questions\n\n- Is it really blue?\n")
        self.assertEqual(len(json.loads(self.out("questions", "--json", "--id", e2))), 1)


class StatusTests(Store):
    """D6 / M1: a status change is a thought; the engram is never rewritten or re-versioned."""

    def test_status_act(self):
        inp = self.thought("Input")
        e = self.engram("E", inp, extra=("--status", "decided"))
        before = self.files("engrams")[0].read_bytes()
        t = self.out("engram", "status", e, "implemented", "--parent", inp, "--author", "ai:test")
        self.assertEqual(self.show(e)["status"], "implemented")
        self.assertEqual(self.show(t)["kind"], "status")
        self.assertEqual(self.files("engrams")[0].read_bytes(), before)
        self.assertIn(t, self.show(e)["acted_on_by"])
        self.out("engram", "status", e, "abandoned", "--parent", inp, "--author", "ai:test")
        self.assertEqual(self.show(e)["status"], "abandoned")
        hits = json.loads(self.out("search", "--status", "abandoned", "--json"))
        self.assertEqual([h["id"] for h in hits], [e])
        self.out("check")

    def test_status_rules(self):
        inp = self.thought("Input")
        e = self.engram("E", inp)
        self.run_recall("engram", "status", e, "exploring", "--parent", inp, "--author", "ai:test", ok=False)
        self.run_recall("engram", "status", e, "superseded", "--parent", inp, "--author", "ai:test", ok=False)
        self.run_recall("engram", "status", e, "decided", "--author", "ai:test", ok=False)  # needs --parent
        e2 = self.out("engram", "supersede", e, "--from", inp, "--author", "ai:test", "--body", "v2")
        self.run_recall("engram", "status", e, "decided", "--parent", inp, "--author", "ai:test", ok=False)
        self.out("engram", "status", e2, "decided", "--parent", inp, "--author", "ai:test")
        e3 = self.out("engram", "supersede", e2, "--from", inp, "--author", "ai:test", "--body", "v3")
        self.assertEqual(self.show(e3)["status"], "decided")  # a new version starts from the effective status


class LatestVersionTests(Store):
    """M2: links name a version; show, --rel, and backlinks also resolve the current version."""

    def test_links_follow_supersession(self):
        inp = self.thought("Input")
        b = self.engram("B", inp)
        a = self.engram("A", inp, extra=("--link", f"refines:{b}"))
        b2 = self.out("engram", "supersede", b, "--from", inp, "--author", "ai:test", "--body", "v2")
        rec = self.show(a)
        self.assertEqual(rec["links"], [{"relation": "refines", "target": b, "current": b2}])
        back = self.show(b2)["backlinks"]
        self.assertEqual(back, [{"relation": "refines", "source": a, "via": b}])
        self.assertEqual(self.show(b)["backlinks"], [{"relation": "refines", "source": a},
                                                     {"relation": "supersedes", "source": b2}])
        for target in (b, b2):
            hits = json.loads(self.out("search", "--rel", f"refines:{target[-8:]}", "--json"))
            self.assertEqual([h["id"] for h in hits], [a], target)
        self.assertIn("now", self.out("show", a, "--no-color"))
        # a version's own `supersedes` link is literal, never a backlink to itself
        self.assertEqual([x for x in self.show(b2)["backlinks"] if x["source"] == b2], [])


class CheckTests(Store):
    """Defect 7: check reports files that are not valid memory items."""

    def setUp(self):
        super().setUp()
        self.inp = self.thought("Input")
        self.topic("meta", self.inp)
        self.e = self.engram("E", self.inp, topic="meta")
        self.out("check")

    def test_file_without_id(self):
        (self.dir / "engrams" / "meta" / "stray.md").write_text("---\ntitle: Stray\n---\n\nhello\n")
        r = self.run_recall("check", ok=False)
        self.assertIn("stray.md has no front matter `id`", r.stdout)

    def test_duplicate_id(self):
        src = self.files("engrams")[0]
        (src.parent / "copy.md").write_text(src.read_text())
        r = self.run_recall("check", ok=False)
        self.assertIn("duplicates the id", r.stdout)

    def test_missing_fields_and_bad_id(self):
        (self.dir / "engrams" / "meta" / "bad.md").write_text("---\nid: not-a-uuid\nkind: note\n---\n\nx\n")
        r = self.run_recall("check", ok=False)
        self.assertIn("is not a lowercase UUIDv7", r.stdout)
        self.assertIn("missing required field(s): title, created, author", r.stdout)


class IndexTests(Store):
    def test_old_generated_marker_is_replaced(self):
        """B7: a listing under an older marker wording is generated content, not description."""
        inp = self.thought("Input")
        self.topic("meta", inp)
        readme = self.dir / "engrams" / "meta" / "README.md"
        readme.write_text("# meta\n\nAbout meta.\n\n<!-- generated below by `bin/thoughts index`; edit only the "
                          "description above this line -->\n\n## Engrams\n\nSTALE TABLE\n")
        self.out("index")
        text = readme.read_text()
        self.assertNotIn("STALE TABLE", text)
        self.assertEqual(text.count("<!-- generated below by"), 1)
        self.assertIn("About meta.", text)


class ImmutabilityTests(Store):
    """Edits, deletions, and moves of committed memory, in the working tree and the index."""

    def setUp(self):
        super().setUp()
        self.inp = self.thought("Input")
        self.topic("meta", self.inp)
        self.e = self.engram("E", self.inp, topic="meta")
        self.commit()
        self.path = self.files("engrams")[0]

    def check_fails(self, text):
        r = self.run_recall("check", ok=False)
        self.assertIn(text, r.stdout)

    def test_edit_unstaged_and_staged(self):
        self.path.write_text(self.path.read_text() + "more\n")
        self.check_fails("was edited (working tree)")
        self.git("add", "-A")
        self.check_fails("was edited (index)")

    def test_delete(self):
        self.path.unlink()
        self.check_fails("was deleted")
        self.git("add", "-A")
        self.check_fails("is staged for deletion")

    def test_rename_with_new_base_name_is_a_relocation(self):
        """Defect 8: a moved file is matched by id, so a new file-name scheme is not a deletion."""
        self.path.rename(self.path.parent / "renamed.md")
        self.out("check")
        self.git("add", "-A")
        self.out("check")

    def test_rename_with_edit(self):
        dest = self.path.parent / "renamed.md"
        dest.write_text(self.path.read_text() + "more\n")
        self.path.unlink()
        self.check_fails("was edited while being moved")
        self.git("add", "-A")
        self.check_fails("was edited while being moved")


class HistoryTests(Store):
    """D5 / defect 8: `check --history` audits every commit since the baseline."""

    def setUp(self):
        super().setUp()
        self.inp = self.thought("Input")
        self.e = self.engram("E", self.inp)
        self.commit()
        (self.dir / ".memory-baseline").write_text("# baseline\n" + self.git("rev-parse", "HEAD").stdout)
        self.commit("baseline file")
        self.path = self.files("engrams")[0]

    def test_committed_edit_is_caught(self):
        self.path.write_text(self.path.read_text() + "sneaky\n")
        self.commit("edit with --no-verify")
        self.out("check")  # HEAD comparison sees nothing once it is committed
        r = self.run_recall("check", "--history", ok=False)
        self.assertIn("edited " + str(self.path.relative_to(self.dir)), r.stdout)

    def test_committed_delete_is_caught(self):
        self.path.unlink()
        self.commit("delete")
        r = self.run_recall("check", "--history", ok=False)
        self.assertIn("deleted", r.stdout)

    def test_relocation_and_additions_pass(self):
        self.topic("meta", self.inp)
        self.out("engram", "move", self.e, "--topic", "meta", "--parent", self.inp, "--author", "ai:test")
        self.thought("Later", kind="note", parent=self.inp)
        self.commit("move and add")
        self.out("check", "--history")

    def test_edit_in_a_merge_is_caught(self):
        self.git("checkout", "-q", "-b", "side")
        self.thought("Side", kind="note", parent=self.inp)
        self.commit("side work")
        self.git("checkout", "-q", "-")
        self.git("merge", "-q", "--no-ff", "--no-commit", "side")
        self.path.write_text(self.path.read_text() + "evil merge\n")
        self.git("add", "-A")
        self.git("commit", "-q", "--no-verify", "-m", "merge")
        r = self.run_recall("check", "--history", ok=False)
        self.assertIn("edited", r.stdout)

    def test_missing_baseline(self):
        (self.dir / ".memory-baseline").unlink()
        r = self.run_recall("check", "--history", ok=False)
        self.assertIn("needs a baseline", r.stdout)


class MergeTests(Store):
    """M4: generated files never conflict in merges; topic descriptions are merged three ways."""

    def setUp(self):
        super().setUp()
        shutil.copy(ROOT / ".gitattributes", self.dir / ".gitattributes")
        self.git("config", "merge.recall.driver", f"{sys.executable} {RECALL} merge-driver %O %A %B %P")
        self.inp = self.thought("Input")
        self.topic("meta", self.inp)
        self.out("index")
        self.commit("start")
        self.readme = self.dir / "engrams" / "meta" / "README.md"

    def set_description(self, text):
        old = self.readme.read_text()
        self.readme.write_text(old.replace(old.split("\n\n")[1], text, 1))

    def branch_work(self, side_desc=None, main_desc=None):
        self.git("checkout", "-q", "-b", "side")
        self.engram("Side engram", self.inp, topic="meta")
        if side_desc:
            self.set_description(side_desc)
        self.out("index")
        self.commit("side")
        self.git("checkout", "-q", "-")
        self.engram("Main engram", self.inp, topic="meta")
        if main_desc:
            self.set_description(main_desc)
        self.out("index")
        self.commit("main")
        return self.git("merge", "--no-edit", "side", check=False)

    def test_indexes_do_not_conflict(self):
        r = self.branch_work(side_desc="Described on the side branch.")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        text = self.readme.read_text()
        self.assertIn("Described on the side branch.", text)
        self.assertEqual(text.count("<!-- generated below by"), 1)
        self.out("index")
        for name in ("Side engram", "Main engram"):
            self.assertIn(name, (self.dir / "engrams" / "INDEX.md").read_text())
            self.assertIn(name, self.readme.read_text())
        self.out("check")

    def test_conflicting_descriptions_are_left_for_a_human(self):
        r = self.branch_work(side_desc="Side says this.", main_desc="Main says that.")
        self.assertNotEqual(r.returncode, 0)
        text = self.readme.read_text()
        self.assertIn("<<<<<<<", text)
        self.assertIn("Side says this.", text)
        self.assertIn("Main says that.", text)


class ArtifactTests(Store):
    """M5: files of any type are copied under artifacts/, recorded by sha256, and immutable."""

    def setUp(self):
        super().setUp()
        self.inp = self.thought("Input")
        self.src = self.dir.parent / f"{self.dir.name}-diagram.bin"
        self.src.write_bytes(bytes(range(256)))
        self.e = self.engram("Diagram", self.inp, kind="artifact", extra=("--file", str(self.src)))
        self.art = self.dir / "artifacts" / self.e[-8:] / self.src.name

    def tearDown(self):
        self.src.unlink(missing_ok=True)
        super().tearDown()

    def test_copy_record_and_link(self):
        self.assertEqual(self.art.read_bytes(), bytes(range(256)))
        rec = self.show(self.e)
        self.assertEqual(rec["files"], [f"artifacts/{self.e[-8:]}/{self.src.name}:"
                                        f"{recall.hashlib.sha256(bytes(range(256))).hexdigest()}"])
        self.assertIn(f"](../artifacts/{self.e[-8:]}/{self.src.name})", rec["body"])
        self.out("check")
        e2 = self.out("engram", "supersede", self.e, "--from", self.inp, "--author", "ai:test", "--body", "v2")
        self.assertEqual(self.show(e2)["files"], rec["files"])

    def test_tampering_and_deletion_are_errors(self):
        self.commit()
        self.art.write_bytes(b"changed")
        r = self.run_recall("check", ok=False)
        self.assertIn("does not match its recorded sha256", r.stdout)
        self.assertIn("was edited", r.stdout)
        self.art.unlink()
        r = self.run_recall("check", ok=False)
        self.assertIn("is missing", r.stdout)
        self.assertIn("was deleted", r.stdout)

    def test_history_covers_artifacts(self):
        self.commit()
        (self.dir / ".memory-baseline").write_text(self.git("rev-parse", "HEAD").stdout)
        self.commit("baseline")
        self.art.write_bytes(b"changed")
        self.commit("sneaky")
        r = self.run_recall("check", "--history", ok=False)
        self.assertIn(f"edited artifacts/{self.e[-8:]}/", r.stdout)

    def test_symlinked_artifacts_dir_is_refused(self):
        outside = Path(tempfile.mkdtemp(prefix="recall-outside-"))
        try:
            shutil.rmtree(self.dir / "artifacts")
            (self.dir / "artifacts").symlink_to(outside)
            self.run_recall("engram", "new", "--author", "ai:test", "--kind", "artifact", "--title", "X",
                            "--from", self.inp, "--body", "b", "--file", str(self.src), ok=False)
            self.assertEqual(list(outside.iterdir()), [])
        finally:
            shutil.rmtree(outside, ignore_errors=True)

    def test_unreferenced_artifact_warns(self):
        (self.art.parent / "stray.txt").write_text("x")
        self.assertIn("is not referenced by any engram", self.out("check"))


class FileNameTests(Store):
    """D2: thoughts are `<HHMMSS>-<short>-<slug>.md`, engrams `<slug>-<short>.md`."""

    def test_new_names(self):
        inp = self.thought("Hello World")
        e = self.engram("An Engram", inp)
        t = self.files("thoughts")[0].name
        self.assertRegex(t, rf"^\d{{6}}-{inp[-8:]}-hello-world\.md$")
        self.assertEqual(self.files("engrams")[0].name, f"an-engram-{e[-8:]}.md")

    def test_index_renames_legacy_names_without_touching_content(self):
        inp = self.thought("Hello")
        self.engram("Eng", inp)
        self.commit()
        legacy = {}
        for p in self.files():
            meta, _ = recall.parse_front_matter(p.read_text())
            dest = p.parent / f"{meta['id']}-legacy.md"
            p.rename(dest)
            legacy[meta["id"]] = dest.read_bytes()
        self.commit("legacy names")
        self.assertIn("is not named", self.run_recall("check").stdout)
        self.out("index")
        for p in self.files():
            meta, _ = recall.parse_front_matter(p.read_text())
            self.assertEqual(p.read_bytes(), legacy[meta["id"]])
            self.assertNotIn("legacy", p.name)
        self.git("add", "-A")
        self.assertNotIn("error", self.run_recall("check").stdout)


class IdTests(unittest.TestCase):
    def test_fallback_uuid7(self):
        """O3: the UUIDv7 fallback (for Python < 3.14) is well-formed and strictly increasing."""
        real = getattr(recall.uuid, "uuid7", None)
        if real is not None:
            del recall.uuid.uuid7
        try:
            ids = [recall.new_id() for _ in range(2000)]
        finally:
            if real is not None:
                recall.uuid.uuid7 = real
        for x in ids:
            self.assertRegex(x, recall.UUID7)
        self.assertEqual(ids, sorted(ids))
        self.assertEqual(len(set(ids)), len(ids))
        ms = int(ids[0].replace("-", "")[:12], 16)
        self.assertLess(abs(ms - recall.time.time() * 1000), 60_000)


class WriteTests(Store):
    def test_write_items_never_overwrites_and_is_all_or_nothing(self):
        """Smaller items: memory files are created exclusively, and a multi-file write is all or nothing."""
        old = recall.MEM, recall.THOUGHTS, recall.ENGRAMS
        recall.MEM, recall.THOUGHTS, recall.ENGRAMS = self.dir, self.dir / "thoughts", self.dir / "engrams"
        try:
            meta = {"id": "x", "title": "t"}
            a = recall.Item(self.dir / "thoughts" / "a.md", dict(meta), "\nA\n", "thought")
            b = recall.Item(self.dir / "thoughts" / "b.md", dict(meta), "\nB\n", "thought")
            b.path.write_text("existing\n")  # e.g. written by a concurrent writer after validation
            with self.assertRaises(SystemExit):
                recall.write_items([a, b])
            self.assertFalse(a.path.exists())
            self.assertEqual(b.path.read_text(), "existing\n")
            self.assertEqual(sorted(p.name for p in (self.dir / "thoughts").iterdir()), ["b.md"])
        finally:
            recall.MEM, recall.THOUGHTS, recall.ENGRAMS = old


class LockTests(Store):
    def test_writers_wait_for_the_lock(self):
        """Smaller items: a writing command waits while another process holds the memory lock."""
        import fcntl
        inp = self.thought("Input")
        with open(self.dir / ".recall.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            p = subprocess.Popen([sys.executable, str(RECALL), "new", "--author", "ai:test", "--title", "W",
                                  "--parent", inp, "--body", "x"], env=self.env(), stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, text=True)
            with self.assertRaises(subprocess.TimeoutExpired):
                p.wait(timeout=1.5)
            self.assertEqual(len(self.files("thoughts")), 1)
            self.out("search", "--json")  # readers do not wait
        out, err = p.communicate(timeout=30)
        self.assertEqual(p.returncode, 0, err)
        self.assertIn("waiting for another recall process", err)
        self.assertEqual(len(self.files("thoughts")), 2)


class TagTests(Store):
    def test_tag_with_comma_round_trips(self):
        inp = self.thought("Input")
        t = self.thought("t", kind="note", parent=inp, tag="a,b")
        self.assertEqual(self.show(t)["tags"], ["a,b"])


if __name__ == "__main__":
    unittest.main()
