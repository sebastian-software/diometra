"""Compare the same review questions with pixels alone and with recorded MCP facts."""
import argparse
import base64
import hashlib
from html import escape
from http.client import HTTPConnection
import json
from pathlib import Path
import random

QUESTIONS = {
    "spacing": "Does the vertical spacing group ‘Getting here’ with its own paragraph, away from the previous section?",
    "heading": "Is the main title easy to scan in this narrow view? Consider how it wraps.",
    "tabs": "Does pressing Tab through these three controls follow their visual order?",
    "label": "Does the email input have an accessible name that conveys its visible label?",
}
PROMPT = """Review one UI screenshot. Address only the question below.
Use only the supplied evidence. Do not assume unseen markup or behavior.
Choose issue if the evidence supports a problem, clear if it supports the intended result,
or unknown if you cannot tell. State the observation and a concrete recommendation
for a problem, a verification step for uncertainty, or no change for a clear result.
Keep each text field to one short sentence in English.
"""
SCHEMA = {
    "type": "object",
    "properties": {
        "observation": {"type": "string"},
        "verdict": {"type": "string", "enum": ["issue", "clear", "unknown"]},
        "recommendation": {"type": "string"},
    },
    "required": ["observation", "verdict", "recommendation"],
    "additionalProperties": False,
}
ARMS = ("pixels", "measurements")


def facts(case, data):
    # Allowlist measurements. Omit attention, comparisons, filenames and revision metadata.
    if case == "tabs":
        return {"tabStops": [dict(name=s["accessibility"]["name"], rect=s["rect"])
                             for s in data["steps"][1:]], "rectUnits": "x,y,width,height in CSS pixels"}
    if case == "label":
        field = data["data"]
        return {"accessibility": {k: field["accessibility"][k] for k in ("name", "role", "ignored")},
                "target": field["labels"]["target"],
                "associatedLabels": [item["text"] for item in field["labels"]["candidates"]]}
    item, = data["report"]["items"]
    keys = ("beforeGroup", "headingToBody") if case == "spacing" else (
        "lines", "widths", "fontSize", "width", "hardBreak")
    return {"element": item["tag"], "units": "CSS pixels", **{k: item["facts"][k] for k in keys}}


def trials(root):
    for case, question in QUESTIONS.items():
        for variant in ("before", "after"):
            suffix = "-390" if case in ("spacing", "heading") else ""
            stem = root / (case + "-" + variant + suffix)
            image = stem.with_suffix(".png").read_bytes()
            measurements = facts(case, json.loads(stem.with_suffix(".json").read_text()))
            for arm in ARMS:
                prompt = PROMPT + question
                if arm == "measurements":
                    prompt += "\nBrowser measurements\n" + json.dumps(measurements, allow_nan=False)
                yield dict(case=case, variant=variant, arm=arm, prompt=prompt, image=image)


def ollama(path, data=None):
    connection = HTTPConnection("127.0.0.1", 11434, timeout=180)
    try:
        connection.request("GET" if data is None else "POST", "/api/" + path,
                           None if data is None else json.dumps(data),
                           {"Content-Type": "application/json"})
        response = connection.getresponse()
        if response.status != 200:
            raise RuntimeError(f"Ollama {path} failed ({response.status}) {response.read(300)!r}")
        return json.load(response)
    finally:
        connection.close()


def local_model(model):
    info = ollama("show", {"model": model})
    if info.get("remote_model") or info.get("remote_host") or "cloud" in model.lower():
        raise ValueError("Use a locally installed model")
    if "vision" not in info["capabilities"]:
        raise ValueError("Model needs vision")
    tag = model if ":" in model else model + ":latest"
    entry, = [e for e in ollama("tags")["models"] if e["name"] == tag]
    return dict(model=tag, digest=entry["digest"], version=ollama("version")["version"])


def validate(answer):
    if (not isinstance(answer, dict) or set(answer) != set(SCHEMA["required"])
            or answer["verdict"] not in SCHEMA["properties"]["verdict"]["enum"]
            or not all(isinstance(s, str) and s.strip() for s in answer.values())):
        raise ValueError("Invalid response, refusing to score this run")
    return answer


def predict(model, prompt, image, seed):
    request = dict(model=model, stream=False, think=False, format=SCHEMA,
                   options=dict(temperature=0, seed=seed, num_predict=350),
                   messages=[dict(role="user", content=prompt,
                                  images=[base64.b64encode(image).decode("ascii")])])
    response = ollama("chat", request)
    if not response["done"] or response.get("done_reason") == "length":
        raise RuntimeError("Incomplete response")
    return validate(json.loads(response["message"]["content"]))


def run(dataset, model, seed, folder):
    metadata = dict(local_model(model), seed=seed, schema=SCHEMA, temperature=0)
    folder.mkdir(parents=True, exist_ok=False)
    dataset = list(dataset)
    random.Random(seed).shuffle(dataset)
    cache, rows = {}, []
    for trial in dataset:
        digest = hashlib.sha256(trial["image"]).hexdigest()
        key = (digest, trial["prompt"])
        # Identical pixels and questions must receive the same answer across revisions.
        if key not in cache:
            print("Local vision request", len(cache) + 1, flush=True)
            cache[key] = predict(model, trial["prompt"], trial["image"], seed)
        rows.append(dict(case=trial["case"], variant=trial["variant"], arm=trial["arm"],
                         prompt=trial["prompt"], sha256=digest, answer=cache[key]))
    metadata["requests"] = len(cache)
    metadata["rows"] = rows
    (folder / "responses.json").write_text(json.dumps(metadata, indent=2) + "\n")


def index(dataset, rows):
    """Match every answer to exactly one trial and reject stale or partial replays."""
    expected = {(t["case"], t["variant"], t["arm"]): t for t in dataset}
    if len(expected) != len(QUESTIONS) * 2 * len(ARMS) or len(rows) != len(expected):
        raise ValueError("Incomplete comparison")
    answers, seen = {}, {}
    for row in rows:
        key = (row["case"], row["variant"], row["arm"])
        trial = expected.pop(key, None)
        if trial is None or row["prompt"] != trial["prompt"] or (
                row["sha256"] != hashlib.sha256(trial["image"]).hexdigest()):
            raise ValueError("Unknown, duplicate or stale trial")
        answer = validate(row["answer"])
        inputs = (row["prompt"], row["sha256"])
        if seen.setdefault(inputs, answer) != answer:
            raise ValueError("Identical inputs must have identical answers")
        answers[key] = answer
    return answers


def scores(answers):
    result = {}
    for arm in ARMS:
        original = [answers[c, "before", arm]["verdict"] for c in QUESTIONS]
        revised = [answers[c, "after", arm]["verdict"] for c in QUESTIONS]
        result[arm] = {
            "detected": original.count("issue"),
            "missedAsClear": original.count("clear"),
            "falseAlarms": revised.count("issue"),
            "cleared": revised.count("clear"),
            "unknown": (original + revised).count("unknown"),
            "resolvedPairs": sum(pair == ("issue", "clear") for pair in zip(original, revised)),
        }
    return result


def report(dataset, folder):
    raw = json.loads((folder / "responses.json").read_text())
    if raw["schema"] != SCHEMA:
        raise ValueError("Answer schema has changed")
    answers = index(dataset, raw["rows"])
    results = scores(answers)
    (folder / "scores.json").write_text(json.dumps(results, indent=2) + "\n")
    print(json.dumps(results, indent=2))
    names = {"pixels": "Screenshot", "measurements": "Screenshot + Diometra"}
    sections = []
    summary = []
    for arm, totals in results.items():
        cells = "".join(f"<td>{totals[k]}</td>" for k in
                        ["detected", "cleared", "falseAlarms", "unknown", "resolvedPairs"])
        summary.append(f'<tr><th scope="row">{names[arm]}</th>{cells}</tr>')
    for case, question in QUESTIONS.items():
        sections.append(f"<h2>{escape(question)}</h2>")
        for variant in ("before", "after"):
            trial, = [t for t in dataset if (t["case"], t["variant"], t["arm"]) ==
                      (case, variant, "measurements")]
            image = base64.b64encode(trial["image"]).decode("ascii")
            panels = []
            for arm in ARMS:
                answer = answers[case, variant, arm]
                panels.append(f'<article><h4>{names[arm]} · {escape(answer["verdict"])}</h4>'
                              f'<p>{escape(answer["observation"])}</p>'
                              f'<p>{escape(answer["recommendation"])}</p></article>')
            sections.append(f'<h3>{"Original" if variant == "before" else "Revised"}</h3>'
                            f'<section><img src="data:image/png;base64,{image}" '
                            f'alt="{case} · {variant}">{"".join(panels)}</section>'
                            f'<details><summary>Prompt with measurements</summary>'
                            f'<pre>{escape(trial["prompt"])}</pre></details>')
    page = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Diometra · Paired review</title>
<style>
body{max-width:70rem;margin:auto;padding:3rem 5%;font:1rem/1.5 system-ui;color:#16242f}
h1,h2{font:normal 2.6rem/1.1 Georgia,serif} h2{font-size:2rem;margin-top:3rem}
section{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:2rem}
img{max-width:100%} h4{margin:0;color:#155a53} p{max-width:74ch}
th,td{text-align:left;padding:.8rem;border-bottom:1px solid #ccd2d4}
div{overflow:auto} pre{white-space:pre-wrap;overflow-wrap:anywhere}
details{margin:1rem 0 2rem} summary{cursor:pointer;color:#80502e}
@media(max-width:800px){section{grid-template-columns:1fr;gap:1rem}}
</style>
<h1>What do measurements add?</h1>
"""
    page += f'<p>{escape(raw["model"])} · Seed {int(raw["seed"])} · {int(raw["requests"])} local requests</p>'
    page += """<p>Four questions, each asked about an original and a revision. The same model
sees the same image and question twice. One input includes recorded measurements.
Identical requests share an answer.</p>
<div><table><thead><tr><th>Evidence</th><th>Issues found / 4</th><th>Revisions cleared / 4</th>
<th>False alarms / 4</th><th>Unknown / 8</th><th>Pairs resolved / 4</th></tr></thead><tbody>"""
    page += "".join(summary) + """</tbody></table></div>
<p>A resolved pair requires issue on the original and clear on its revision.
Unknown is an abstention. Plain images cannot establish a Tab path or an accessible name.
The counts score verdicts only. Read the observations and recommendations separately.</p>"""
    (folder / "index.html").write_text(page + "\n".join(sections) + "</html>\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cases", type=Path, default=Path("target/review-cases"))
    parser.add_argument("--output", type=Path, required=True)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--model", help="Installed local Ollama vision model")
    source.add_argument("--replay", action="store_true", help="Read saved responses offline")
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()
    dataset = list(trials(args.cases))
    if args.model:
        run(dataset, args.model, args.seed, args.output)
    report(dataset, args.output)
