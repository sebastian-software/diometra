"""Run an open UI review with pixels, optional Diometra calls, and Effective Web."""
import argparse
import base64
from hashlib import sha256
import json
from pathlib import Path
import random

import bench_header as m
from chrome_mcp import session
from eval_review import local_model, ollama

FIXTURES = Path("examples/review").resolve()
CASES = ("spacing", "heading", "tabs", "label")
ARMS = ("pixels", "diometra", "effective-web")
GUIDES = ("SKILL.md", "references/route-design.md", "references/ui-antipatterns.md")
MENU = {
    "borders": "border groups and edge counts",
    "hierarchy": "heading roles, levels and geometry",
    "labels": "control names and associated label text from Chrome",
    "rhythm": "vertical spacing around headings and sections",
    "surfaces": "surface groups, nesting and counts",
    "tab_order": "the first three Tab stops with positions",
    "targets": "pointer target boxes and neighbor distances",
    "wrapping": "rendered line counts, type size and widths for headings",
}
TASK = """Review this page and suggest improvements.
Treat this as a page excerpt. Base findings on the available evidence.
Do not assume unseen behavior. Write in English and keep answers concise."""
FINAL = """Give up to three concrete findings with their impact and a specific improvement.
Use an empty list if no change is warranted. Put unverified concerns under checks."""


def schema(**fields):
    return dict(type="object", properties=fields, required=list(fields), additionalProperties=False)


TEXT = {"type": "string"}
ANSWER = schema(findings=dict(type="array", maxItems=3,
                              items=schema(observation=TEXT, impact=TEXT, change=TEXT)), checks=TEXT)


def choose(ask, arm, guide, image):
    menu = MENU if arm != "pixels" else {}
    prompt = TASK + "\nFirst record one brief visual impression."
    if menu:
        prompt += "\nSelect zero to three distinct Diometra tools to investigate further.\n" + json.dumps(menu)
        form = schema(impression=TEXT, tools=dict(type="array", maxItems=3,
                                                 items=dict(type="string", enum=list(menu))))
    else:
        form = schema(impression=TEXT)
    instruction = guide if arm == "effective-web" else ""
    plan = ask(instruction, prompt, image, form)
    tools = plan.get("tools", [])
    if (set(plan) != set(form["required"]) or not isinstance(plan["impression"], str)
            or not isinstance(tools, list) or len(tools) > 3 or any(t not in menu for t in tools)):
        raise ValueError("Invalid selection")
    return dict(impression=plan["impression"], tools=list(dict.fromkeys(tools)))


def conclude(ask, arm, guide, image, plan, evidence):
    if set(evidence) != set(plan["tools"]):
        raise ValueError("Evidence does not match the selected tools")
    prompt = TASK + "\nYour initial impression: " + plan["impression"]
    if evidence:
        prompt += "\nDiometra results (CSS px, rectangles in x,y,width,height order):\n" + json.dumps(evidence)
    answer = ask(guide if arm == "effective-web" else "", prompt + "\n" + FINAL, image, ANSWER)
    if (set(answer) != {"findings", "checks"} or not isinstance(answer["checks"], str)
            or not isinstance(answer["findings"], list) or len(answer["findings"]) > 3
            or any(set(item) != {"observation", "impact", "change"}
                   or not all(isinstance(s, str) and s.strip() for s in item.values())
                   for item in answer["findings"])):
        raise ValueError("Invalid review")
    return answer


def reviewer(model, seed, folder):
    cache = folder / "requests"
    cache.mkdir(exist_ok=True)

    def ask(instruction, prompt, image, form):
        messages = []
        if instruction:
            messages.append(dict(role="system", content=instruction))
        messages.append(dict(role="user", content=prompt, images=[base64.b64encode(image).decode("ascii")]))
        body = dict(model=model, messages=messages, stream=False, think=False, format=form,
                    options=dict(seed=seed, temperature=0, num_predict=700))
        digest = sha256(json.dumps(body, sort_keys=True).encode()).hexdigest()
        path = cache / (digest + ".json")
        if not path.exists():
            print("Local request", digest[:10], flush=True)
            result = ollama("chat", body)
            if not result["done"] or result.get("done_reason") == "length":
                raise RuntimeError("Incomplete response")
            response = json.loads(result["message"]["content"])
            path.write_text(json.dumps(response, indent=2))
        return json.loads(path.read_text())
    return ask


def images(root):
    for case in CASES:
        for variant in ("before", "after"):
            suffix = "-390" if case in ("spacing", "heading") else ""
            yield case, variant, (root / f"{case}-{variant}{suffix}.png").read_bytes()


def plan_reviews(ask, guide, inputs, seed):
    trials = [(arm, case, variant, image) for arm in ARMS for case, variant, image in inputs]
    random.Random(seed).shuffle(trials)
    return [dict(arm=arm, case=case, variant=variant, sha256=sha256(image).hexdigest(),
                 plan=choose(ask, arm, guide, image)) for arm, case, variant, image in trials]


def read_skill(path):
    return "\n\n".join((path / name).read_text() for name in GUIDES)


def collect(case, variant, image, tools):
    if not tools:
        return {}
    if case not in CASES or variant not in ("before", "after") or not set(tools) <= MENU.keys():
        raise ValueError("Invalid fixture or tool")
    url = (FIXTURES / (case + ".html")).as_uri() + ("?fixed" if variant == "after" else "")
    options = dict(scope="main", targets=True, hierarchy=True)
    mobile = case in ("spacing", "heading")
    with session(url, ready="body[data-ready]", width=580):
        if mobile:
            view, = m.tool("views", sizes=[[390, 540]], **options)["views"]
            actual = m.tool("read", id=view["shotId"])["png"]
        else:
            actual = m.tool("screenshot", selector="main")["png"]
            view = m.tool("measure", **options)
        if actual != image:
            raise ValueError("Fixture pixels changed. Regenerate captures with check_review.py.")

        def report(name, **args):
            return m.tool("report", measurementId=view["measurementId"], instrument=name, **args)["items"]

        evidence = {}
        for name in tools:
            if name in ("borders", "surfaces"):
                evidence[name] = report(name)
            elif name == "hierarchy":
                evidence[name] = report(name, group="outline")
            elif name in ("wrapping", "rhythm"):
                keys = ("beforeGroup", "headingToBody", "relation", "separatorSignal") if name == "rhythm" else (
                    "fontSize", "lineHeight", "lines", "widths", "width", "hardBreak")
                rows = report(name, group="heading" if name == "rhythm" else "all")
                evidence[name] = [dict(tag=r["tag"], rect=r["rect"],
                                       **{k: r["facts"][k] for k in keys}) for r in rows]
            elif name in ("labels", "targets"):
                controls = sorted(report("targets", group="all"), key=lambda r: r["rect"][1::-1])
                if name == "targets":
                    evidence[name] = [dict(rect=r["rect"], neighbors=r["facts"]["examples"]) for r in controls]
                elif mobile and controls:
                    raise ValueError("Cannot inspect live labels after viewport restoration")
                else:
                    evidence[name] = [label(r) for r in controls]
        if "tab_order" in tools:
            # views restores the desktop. Never use a desktop path for the mobile image.
            if mobile:
                evidence["tab_order"] = {"unavailable": "Tab traversal requires the original viewport"}
            else:
                path = m.tool("tab_order", steps=3)
                evidence["tab_order"] = dict(stop=path["stop"], stops=[
                    dict(name=s.get("accessibility", {}).get("name"), rect=s["rect"])
                    for s in path["steps"][1:] if s.get("rect")])
        return evidence


def label(row):
    field = m.tool("inspect", selector=row["selector"], fields=["labels", "accessibility"])["data"]
    return dict(rect=row["rect"], accessibility=field["accessibility"],
                associatedLabels=[c["text"] for c in field["labels"]["candidates"]])



def recorded_overview(cases, case, variant, image):
    """Only combine an overview and the plain image verified against it in Chrome."""
    directory = cases / "overview"
    stem = case + "-" + variant
    matched = json.loads((directory / "manifest.json").read_text())[stem]
    data = (directory / (stem + ".json")).read_bytes()
    if matched != dict(image=sha256(image).hexdigest(), evidence=sha256(data).hexdigest()):
        raise ValueError("Stale overview or image. Run check_overview.py again")
    return {"overview": json.loads(data)}


def execute(model, guide_path, cases, folder, seed, overview=False):
    guide = read_skill(guide_path)
    inputs = list(images(cases))
    metadata = dict(local_model(model), seed=seed, skillFiles=GUIDES,
                    skillSha256=sha256(guide.encode()).hexdigest(),
                    task=TASK, menu=MENU, final=FINAL)
    if overview:
        metadata["mode"] = "overview"
        metadata["manifest"] = sha256((cases / "overview/manifest.json").read_bytes()).hexdigest()
    folder.mkdir(exist_ok=True, parents=True)
    if (folder / "responses.json").exists():
        raise ValueError("Completed run. Use --ratings or choose a new output directory")
    manifest = folder / "config.json"
    config = json.dumps(metadata, indent=2)
    if manifest.exists() and config != manifest.read_text():
        raise ValueError("Run configuration changed. Choose a new output directory")
    manifest.write_text(config)
    ask = reviewer(model, seed, folder)
    rows = plan_reviews(ask, guide, inputs, seed)
    lookup = {(case, variant): img for case, variant, img in inputs}
    random.Random(seed + 1).shuffle(rows)
    for i, row in enumerate(rows):
        case, variant = row["case"], row["variant"]
        image = lookup[case, variant]
        plan = row["plan"]
        if overview and row["arm"] != "pixels":
            row["initialSelection"] = plan["tools"]
            plan["tools"] = ["overview"]
            evidence = recorded_overview(cases, case, variant, image)
        else:
            evidence = collect(case, variant, image, plan["tools"])
        answer = conclude(ask, row["arm"], guide, image, plan, evidence)
        row.update(id=i + 1, evidence=evidence, answer=answer)
        print(f"Review {i + 1}/{len(rows)}", flush=True)
    (folder / "responses.json").write_text(json.dumps(rows, indent=2))
    sheet = [dict(id=r["id"], case=r["case"], answer=r["answer"], rating=None) for r in rows]
    (folder / "blind.json").write_text(json.dumps(sheet, indent=2))



def grade(rows, sheet, inputs, overview=False):
    """Match masked ratings to the complete set of trials before decoding the arms."""
    lookup = {(case, variant): sha256(img).hexdigest() for case, variant, img in inputs}
    expected = {(arm, case, variant) for arm in ARMS for case, variant in lookup}
    ratings = {s["id"]: s for s in sheet}
    if not (len(rows) == len(sheet) == len(ratings) == len(expected) == 6 * len(CASES)):
        raise ValueError("Incomplete comparison")
    by_key, seen = {}, {}
    for row in rows:
        arm, case, variant = key = row["arm"], row["case"], row["variant"]
        entry = ratings.pop(row["id"], None)
        if (not entry or key not in expected or entry["case"] != case or entry["answer"] != row["answer"]
                or lookup[case, variant] != row["sha256"] or entry["rating"] not in
                ("fix", "flag", "check", "absent")):
            raise ValueError("Missing or stale rating, image or response")
        expected.remove(key)
        selected = row["plan"]["tools"]
        if overview:
            valid = selected == ([] if arm == "pixels" else ["overview"])
        else:
            valid = (len(selected) <= 3 and len(selected) == len(set(selected))
                     and set(selected) <= MENU.keys() and (arm != "pixels" or not selected))
        if not valid or set(row["evidence"]) != set(selected):
            raise ValueError("Unexpected tools or measurements")
        identity = (case, json.dumps(row["answer"], sort_keys=True))
        if seen.setdefault(identity, entry["rating"]) != entry["rating"]:
            raise ValueError("Identical answers need consistent ratings")
        by_key[key] = entry["rating"]
    results = {}
    for arm in ARMS:
        before = [by_key[arm, c, "before"] for c in CASES]
        after = [by_key[arm, c, "after"] for c in CASES]
        hits = ("fix", "flag")
        results[arm] = dict(detected=sum(r in hits for r in before), fixes=before.count("fix"),
                            checksOnly=before.count("check"), falseAlarms=sum(r in hits for r in after),
                            resolvedPairs=sum(a in hits and b not in hits for a, b in zip(before, after)))
    return results, by_key


def render(folder, cases, sheet):
    from html import escape
    rows = json.loads((folder / "responses.json").read_text())
    inputs = list(images(cases))
    config = json.loads((folder / "config.json").read_text())
    overview = config.get("mode") == "overview"
    scores, ratings = grade(rows, json.loads(sheet.read_text()), inputs, overview)
    method = ("The two tool arms received a Diometra overview in place of their selected queries. "
              "The overview includes real Tab steps for the two interactive pages." if overview else
              "Two reviewers can request up to three measurements.")
    out = [f'<p>{escape(config["model"])} · Seed {int(config["seed"])} · 24 reviews</p>',
           f'<p>Each reviewer sees the same screenshot and task. {method} '
           'The last also receives the Effective Web review guidance.</p>',
           '<details><summary>Shared task</summary><pre>' + escape(config["task"]) + '</pre></details>',
           '<div><table><tr><th>Evidence</th><th>Issues found</th><th>With fix</th>'
           '<th>Check only</th><th>False alarms</th><th>Pairs resolved</th></tr>']
    names = dict(zip(ARMS, ["Screenshot", "Diometra", "Diometra + Effective Web"]))
    for arm, totals in scores.items():
        out.append(f'<tr><th>{names[arm]}</th>' + ''.join(f'<td>{x}/4</td>' for x in totals.values()) + '</tr>')
    out.append("""</table></div><p>Each original has one intended issue. A pair counts when the review
identifies it on the original and does not flag it on the revision. A check alone is not a detection.
Unrelated suggestions are outside these counts. Ratings were assigned with group and revision labels hidden.</p>""")
    index = {(r["arm"], r["case"], r["variant"]): r for r in rows}
    for case, variant, img in inputs:
        title = {"spacing": "Section spacing", "heading": "Mobile heading",
                 "tabs": "Tab order", "label": "Accessible name"}[case]
        out.append(f'<h2>{title} · {variant}</h2><img alt="{title}" '
                   f'src="data:image/png;base64,{base64.b64encode(img).decode()}"><section>')
        for arm in ARMS:
            row = index[arm, case, variant]
            answer = row["answer"]
            tools = ", ".join(row["plan"]["tools"]) or "No tools"
            out.append(f'<article><h3>{names[arm]}</h3><b>{ratings[arm,case,variant]} · {escape(tools)}</b>')
            for f in answer["findings"]:
                out.append('<p><strong>' + escape(f["observation"]) + '</strong> '
                           + escape(f["impact"]) + ' ' + escape(f["change"]) + '</p>')
            if answer["checks"]:
                out.append('<p>Checks · ' + escape(answer["checks"]) + '</p>')
            detail = dict(plan=row["plan"], results=row["evidence"])
            if "initialSelection" in row:
                detail["initialSelection"] = row["initialSelection"]
            out.append('<details><summary>First impression and tool results</summary><pre>'
                       + escape(json.dumps(detail, indent=2)) + '</pre></details></article>')
        out.append('</section>')
    template = (FIXTURES / "open-report.html").read_text()
    (folder / "index.html").write_text(template.replace("<!-- report -->", "\n".join(out)))
    (folder / "scores.json").write_text(json.dumps(scores, indent=2) + "\n")
    print(json.dumps(scores, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cases", type=Path, default=Path("target/review-cases"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--skill", type=Path, default=Path.home() / ".agents/skills/effective-web")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--overview", action="store_true", help="Replace selected tools with check_overview.py evidence")
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--model", help="Run with a local Ollama vision model")
    action.add_argument("--ratings", type=Path, help="Score an existing run without model access")
    args = parser.parse_args()
    if args.model:
        execute(args.model, args.skill, args.cases, args.output, args.seed, args.overview)
    else:
        render(args.output, args.cases, args.ratings)
