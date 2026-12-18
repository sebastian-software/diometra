"""Exercise the evaluator on check_review.py artifacts without calling a model."""
from contextlib import redirect_stdout
from copy import deepcopy
from io import StringIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import eval_review as review


class Comparison(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dataset = list(review.trials(Path("target/review-cases")))

    def test_only_the_measurements_differ(self):
        self.assertEqual(len(self.dataset), 16)
        for plain, extra in zip(self.dataset[::2], self.dataset[1::2]):
            self.assertEqual(plain["image"], extra["image"])
            self.assertEqual(plain["prompt"], review.PROMPT + review.QUESTIONS[plain["case"]])
            question, measured = extra["prompt"].split("\nBrowser measurements\n")
            self.assertEqual(plain["prompt"], question)
            self.assertNotRegex(measured, r'attention|comparison|verdict|reason|\.png|\.html|\.json')
            facts = json.loads(measured)
            if plain["case"] == "label":
                self.assertEqual(facts["accessibility"]["name"], "" if plain["variant"] == "before" else "Email")
            elif plain["case"] == "tabs":
                self.assertEqual(len(facts["tabStops"]), 3)
            elif plain["case"] == "heading":
                self.assertEqual(facts["lines"], 4 if plain["variant"] == "before" else 2)
            else:
                self.assertEqual(facts["beforeGroup"], 4 if plain["variant"] == "before" else 40)

    def test_local_run_replay_and_invalid_records(self):
        def fake_api(path, body=None):
            if path == "show":
                return {"capabilities": ["vision"]}
            if path == "tags":
                return {"models": [{"name": "fake:latest", "digest": "offline"}]}
            if path == "version":
                return {"version": "test"}
            self.assertEqual(path, "chat")
            message, = body["messages"]
            self.assertEqual(message["role"], "user")
            self.assertEqual(len(message["images"]), 1)
            answer = dict(verdict="unknown", observation="<script>", recommendation="Check")
            return {"done": True, "message": {"content": json.dumps(answer)}}

        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            folder = Path(tmp) / "run"
            with patch.object(review, "ollama", side_effect=fake_api):
                review.run(self.dataset, "fake", 42, folder)
            with patch.object(review, "ollama", side_effect=AssertionError):
                review.report(self.dataset, folder)
            raw = json.loads((folder / "responses.json").read_text())
            self.assertEqual(raw["requests"], 14)
            self.assertIn("&lt;script&gt;", (folder / "index.html").read_text())
            self.assertEqual(json.loads((folder / "scores.json").read_text())["pixels"]["unknown"], 8)
            rows = raw["rows"]
            for key, value in [("prompt", "changed"), ("sha256", "stale"), ("answer", {"verdict": "clear"})]:
                with self.assertRaises(ValueError):
                    review.index(self.dataset, [dict(rows[0], **{key: value})] + rows[1:])
            for broken in (rows[:-1], [rows[1]] + rows[1:]):
                with self.assertRaises(ValueError):
                    review.index(self.dataset, broken)
            conflicting = deepcopy(rows)
            same = next(r for r in conflicting if r["case"] == "label" and r["arm"] == "pixels")
            same["answer"]["verdict"] = "issue"
            with self.assertRaises(ValueError):
                review.index(self.dataset, conflicting)

    def test_abstention_false_alarm_and_pairing(self):
        original = ["issue", "issue", "clear", "unknown"]
        revised = ["clear", "issue", "clear", "unknown"]
        answers = {(case, variant, arm): {"verdict": verdict}
                   for arm in review.ARMS
                   for variant, values in [("before", original), ("after", revised)]
                   for case, verdict in zip(review.QUESTIONS, values)}
        self.assertEqual(review.scores(answers)["pixels"],
                         dict(detected=2, missedAsClear=1, falseAlarms=1, cleared=2, unknown=2, resolvedPairs=1))

    def test_cloud_and_nonvisual_models_are_rejected(self):
        for info in ({"capabilities": ["vision"], "remote_host": "example.org"},
                     {"capabilities": ["completion"]}):
            with patch.object(review, "ollama", return_value=info), self.assertRaises(ValueError):
                review.local_model("fake")


if __name__ == "__main__":
    unittest.main()
