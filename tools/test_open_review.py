"""Exercise the open review contract with test doubles and the local Chrome fixtures."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import open_review as review


class OpenReview(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.inputs = list(review.images(Path("target/review-cases")))

    def test_matched_inputs_and_isolated_skill(self):
        requests = []

        def ask(guide, prompt, image, schema):
            requests.append((guide, prompt, image))
            if schema == review.ANSWER:
                return dict(findings=[], checks="")
            if "tools" in schema["properties"]:
                return dict(impression="Page", tools=["hierarchy"])
            return dict(impression="Page")

        for arm in review.ARMS:
            plan = review.choose(ask, arm, "Guide", b"picture")
            results = {name: ["private result"] for name in plan["tools"]}
            review.conclude(ask, arm, "Guide", b"picture", plan, results)
        self.assertEqual([r[0] for r in requests], [""] * 4 + ["Guide"] * 2)
        self.assertEqual(requests[2][1:], requests[4][1:])
        self.assertEqual(requests[3][1:], requests[5][1:])
        for i, (_, prompt, image) in enumerate(requests):
            self.assertTrue(prompt.startswith(review.TASK))
            self.assertEqual(image, b"picture")
            self.assertEqual("private result" in prompt, i in (3, 5))
            self.assertNotRegex(prompt, r"\.html|\.png|\?fixed|before|after")
        for arm, tools in [("pixels", ["labels"]), ("diometra", ["shell"]),
                           ("effective-web", list(review.MENU)[:4])]:
            with self.assertRaises(ValueError):
                review.choose(lambda *args: dict(impression="", tools=tools), arm, "", b"")
        with self.assertRaises(ValueError):
            review.conclude(ask, "diometra", "", b"", plan, {"labels": []})

    def test_mask_and_scoring(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            folder = Path(tmp)
            with patch.object(review, "read_skill", return_value="Guide"), \
                    patch.object(review, "local_model", return_value=dict(model="test")), \
                    patch.object(review, "reviewer", return_value=None), \
                    patch.object(review, "choose", return_value=dict(impression="", tools=[])), \
                    patch.object(review, "conclude", side_effect=[
                        dict(findings=[], checks=str(n)) for n in range(24)]):
                review.execute("test", None, Path("target/review-cases"), folder, 42)
            rows = json.loads((folder / "responses.json").read_text())
            sheet = json.loads((folder / "blind.json").read_text())
            for s, r in zip(sheet, rows):
                self.assertEqual(set(s), {"id", "case", "answer", "rating"})
                s["rating"] = dict(spacing="fix", heading="flag", tabs="check", label="absent")[r["case"]]
                if r["variant"] == "after" and r["case"] != "spacing":
                    s["rating"] = "absent"
            scores, _ = review.grade(rows, sheet[::-1], self.inputs)
            self.assertEqual(scores["pixels"], dict(detected=2, fixes=1, checksOnly=1,
                                                     falseAlarms=1, resolvedPairs=1))
            (folder / "ratings.json").write_text(json.dumps(sheet))
            review.render(folder, Path("target/review-cases"), folder / "ratings.json")
            self.assertEqual(json.loads((folder / "scores.json").read_text()), scores)
            self.assertEqual((folder / "index.html").read_text().count("<article>"), 24)
            for row in rows:
                if row["arm"] != "pixels":
                    row["plan"] = dict(impression="", tools=["overview"])
                    row["evidence"] = {"overview": {}}
            self.assertEqual(review.grade(rows, sheet, self.inputs, overview=True)[0], scores)
            with self.assertRaises(ValueError):
                review.grade(rows, sheet, self.inputs)
            rows = json.loads((folder / "responses.json").read_text())
            for invalid in [sheet[:-1], [sheet[1]] + sheet[1:], [dict(sheet[0], rating=None)] + sheet[1:],
                            [dict(sheet[0], answer="different")] + sheet[1:]]:
                with self.assertRaises(ValueError):
                    review.grade(rows, invalid, self.inputs)
            with self.assertRaises(ValueError):
                review.grade([dict(rows[0], sha256="stale")] + rows[1:], sheet, self.inputs)

    def test_overview_requires_matching_images_and_separate_grading(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "overview").mkdir()
            evidence = root / "overview/tabs-before.json"
            evidence.write_text('{"keyboard":{}}')
            row = dict(image=review.sha256(b"png").hexdigest(),
                       evidence=review.sha256(evidence.read_bytes()).hexdigest())
            (root / "overview/manifest.json").write_text(json.dumps({"tabs-before": row}))
            self.assertEqual(review.recorded_overview(root, "tabs", "before", b"png"),
                             {"overview": {"keyboard": {}}})
            with self.assertRaises(ValueError):
                review.recorded_overview(root, "tabs", "before", b"old")
            evidence.write_text("{}")
            with self.assertRaises(ValueError):
                review.recorded_overview(root, "tabs", "before", b"png")

    def test_model_cache_and_guide_boundary(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            ask = review.reviewer("local", 42, Path(tmp))
            with patch.object(review, "ollama", return_value=dict(done=True, message=dict(content="{}"))) as api:
                for guide in ("", "", "guide"):
                    ask(guide, "prompt", b"same pixels", {})
                self.assertEqual(api.call_count, 2)
                self.assertEqual(len(api.call_args_list[0].args[1]["messages"]), 1)
                self.assertEqual(api.call_args_list[1].args[1]["messages"][0]["role"], "system")

    def test_all_measurement_routes_in_chrome(self):
        for case, variant, image in self.inputs:
            with self.subTest(case=case, variant=variant):
                data = review.collect(case, variant, image, list(review.MENU))
                self.assertEqual(set(data), set(review.MENU))
                self.assertNotIn('"attention"', json.dumps(data))
                original = variant == "before"
                if case == "spacing":
                    self.assertEqual(data["rhythm"][-1]["beforeGroup"], 4 if original else 40)
                if case == "heading":
                    self.assertEqual(data["wrapping"][0]["lines"], 4 if original else 2)
                if case == "tabs":
                    self.assertEqual(data["tab_order"]["stops"][0]["name"], "Edit tickets" if original else "Edit date")
                if case == "label":
                    self.assertEqual(data["labels"][0]["accessibility"]["name"], "" if original else "Email")


if __name__ == "__main__":
    unittest.main()
