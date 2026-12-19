"""Exercise the feedback protocol with local, synthetic transcripts."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock

from neon_feedback import OVERSIZE, digest, interview

MODEL = "gemini-4-neon"


class FeedbackTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "SKILL.md").write_text("guide")
        for arm in ("full", "review"):
            folder = self.root / arm / "runs" / "docs-skill"
            folder.mkdir(parents=True)
            (folder / "tools.json").write_text("[]")
            (folder / "1.txt").write_text("x" * 6800 + "omitted")
            (folder / "1-1.png").write_bytes(b"fixture")
            event = {
                "name": "inspect",
                "args": {},
                "turn": 0,
                "error": False,
                "truncated": True,
                "images": [{"hash": digest(b"fixture")}, {"oversize": True}],
            }
            log = {
                "site": "docs",
                "url": "about:blank",
                "seed": 42,
                "system": "policy",
                "task": "Review this page.",
                "answer": arm,
                "exhausted": False,
                "events": [event],
                "turns": [{"version": MODEL}],
                "skillHash": digest(b"guide"),
            }
            (folder / "run.json").write_text(json.dumps(log))
        self.output = self.root / "feedback" / "docs.json"
        self.ask = Mock(
            return_value={
                "modelVersion": MODEL,
                "candidates": [
                    {
                        "finishReason": "STOP",
                        "content": {
                            "parts": [
                                {"thought": True, "text": "excluded"},
                                {"text": "feedback"},
                            ]
                        },
                    }
                ],
            }
        )

    def test_exact_input_and_one_interview_per_pair(self):
        for _ in range(2):
            interview(self.root, "docs", MODEL, self.ask)
        self.ask.assert_called_once()
        body = self.ask.call_args.args[0]
        self.assertNotIn("tools", body)
        parts = body["contents"][0]["parts"]
        self.assertEqual(
            json.loads(parts[3]["text"])["result"],
            "x" * 6800 + " … [truncated]" + OVERSIZE,
        )
        saved = json.loads(self.output.read_text())
        self.assertEqual(saved["answer"], "feedback")
        self.assertEqual(saved["images"], 2)

    def test_invalid_images_stop_before_submission(self):
        (self.root / "review/runs/docs-skill/1-1.png").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            interview(self.root, "docs", MODEL, self.ask)
        self.ask.assert_not_called()

    def test_reject_incomplete_or_wrong_model(self):
        self.ask.return_value["candidates"][0]["finishReason"] = "MAX_TOKENS"
        with self.assertRaises(RuntimeError):
            interview(self.root, "docs", MODEL, self.ask)
        self.ask.return_value["modelVersion"] = "other"
        with self.assertRaises(RuntimeError):
            interview(self.root, "docs", MODEL, self.ask)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
