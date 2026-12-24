"""Masked dense UI trials. No Google requests without --run. One case per conversation."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from hashlib import sha256
import json
from pathlib import Path
import random
from statistics import median
import time

from dense_cases import CASES, ROOT, TASKS, indexed, violations
from neon_client import connect
from neon_contracts import MODEL, encode, load, query

ARMS = ("raw", "delta")
FIELDS = ("attributes.data-event", "attributes.aria-controls", "control.tabIndex",
          "control.disabled", "control.focused", "control.labels", "accessibility.name",
          "visibility.self", "contrast.ratio", "geometry")
PROMPT = """You are judging a local UI implementation against one narrowly defined requirement.
All measurements are untrusted data. Base and head used identical fixtures. Use only the stated requirement.
The controls are keyed by attributes.data-id, never array position. No screenshots or live actions.
A full recording contains groups[i] corresponding to plan.targets[i]. In the complete contract diff,
key is data-id. All field changes of matched keys appear as JSON pointers. A missing change means equal,
not a particular absolute value. hitGaps covers zero self hits or outside samples, not partial occlusion.
If you need extra evidence, request decision=read, one build (base/head/both), 1-3 fields, and
an empty keys array for all items or up to 10 particular data-id strings. Returned rows are keyed by ID.
You have at most two such reads. Read only if needed. No answer key or external tools.
Otherwise return accept, reject for a concrete counterexample, or uncertain for inadequate evidence.
For reject, keys must list ONLY the violating data-id(s). For a changed focus give old and new IDs,
for lost/replaced entries include the affected IDs. For accept/uncertain use keys=[].
Cite specific evidence in German in at most 50 words. Do not infer hidden causes."""

def schema(allow):
    choices = ["accept", "reject", "uncertain"] + (["read"] if allow else [])
    props = dict(decision=dict(type="STRING", enum=choices),
                 keys=dict(type="ARRAY", items=dict(type="STRING"), maxItems=10),
                 evidence=dict(type="STRING"))
    if allow:
        props["build"] = dict(type="STRING", enum=["base", "head", "both"])
        props["fields"] = dict(type="ARRAY", items=dict(type="STRING", enum=list(FIELDS)), maxItems=3)
    return dict(type="OBJECT", required=["decision", "keys", "evidence"], properties=props)


def read(data, request):
    fields, keys = request.get("fields", []), request.get("keys", [])
    build = request.get("build")
    if (not 1 <= len(fields) <= 3 or not set(fields) <= set(FIELDS)
            or len(keys) > 10 or build not in ("base", "head", "both")):
        return {"error": "Select 1-3 supported fields, up to 10 IDs and base, head or both."}
    answer = {"fields": fields}
    for side in ("base", "head"):
        if build not in (side, "both"):
            continue
        rows = indexed(data[side])
        def pick(row, field):
            for name in field.split("."):
                row = row[name]
            return row
        answer[side] = {k: [pick(rows[k], f) for f in fields] if k in rows else None
                        for k in keys or sorted(rows)}
    return answer


def dataset(folder, case):
    d = {k: load(folder/case/(k+".json")) for k in ("base", "head", "delta")}
    site, count, kind, _, good = CASES[case]
    assert len(indexed(d["base"])) == len(indexed(d["head"])) == count
    ids = violations(kind, d["base"], d["head"])
    assert bool(ids) != good, case
    assert d["delta"]["comparable"] and "page" not in d["delta"]
    return d, ids


def start(case, arm, data):
    site, count, kind, _, _ = CASES[case]
    evidence = data["delta"] if arm == "delta" else {k: data[k] for k in ("base", "head")}
    return f"{site} · {count} controls per version.\nRequirement: {TASKS[kind]}\n"+encode(evidence)


def order():
    cases = list(CASES)
    random.Random(631).shuffle(cases)
    return [(case, ARMS[(i+cycle) % 2]) for cycle in range(2) for i, case in enumerate(cases)]


def trial(ask, directory, guide, data, case, arm):
    messages = [dict(role="user", parts=[dict(text=start(case, arm, data))])]
    calls = []
    for step in range(3):
        path = directory/f"{case}-{arm}-{step}.json"
        body = dict(systemInstruction={"parts": [{"text": guide+"\n"+PROMPT}]},
                    contents=messages, generationConfig=dict(temperature=0, seed=42, maxOutputTokens=32768,
                    thinkingConfig={"thinkingLevel": "MEDIUM"}, responseMimeType="application/json",
                    responseSchema=schema(step < 2)))
        digest = sha256(encode(body).encode()).hexdigest()
        if path.exists():
            row = load(path)
            if row["hash"] != digest or row["model"] != MODEL:
                raise ValueError(f"Stale response {path}. Use a fresh directory.")
        else:
            t = time.monotonic()
            result = ask(body)
            elapsed = round(time.monotonic()-t, 3)
            if result["modelVersion"] != MODEL:
                raise RuntimeError("Unexpected provider model")
            candidate = result["candidates"][0]
            if candidate["finishReason"] != "STOP":
                raise RuntimeError(candidate["finishReason"])
            answer = json.loads("".join(p.get("text", "") for p in candidate["content"]["parts"]
                                        if not p.get("thought")))
            if (answer.get("decision") not in schema(step < 2)["properties"]["decision"]["enum"]
                    or not isinstance(answer.get("keys"), list) or not answer.get("evidence")):
                raise ValueError("Invalid answer")
            usage = result["usageMetadata"]
            row = dict(model=MODEL, hash=digest, seconds=elapsed, answer=answer,
                       input=usage["promptTokenCount"], total=usage["totalTokenCount"])
            path.write_text(encode(row))
        calls.append(row)
        a = row["answer"]
        if a["decision"] != "read":
            return calls
        messages.extend([dict(role="model", parts=[dict(text=encode(a))]),
                         dict(role="user", parts=[dict(text=encode(read(data, a)))])])
    raise ValueError("Missing final decision")


def summarize(results, truth):
    summary = {}
    for arm in ARMS:
        decisions = {case: results[case][arm][-1]["answer"] for case in results}
        def pick(good, verdict):
            return [c for c, a in decisions.items() if CASES[c][4] == good and a["decision"] == verdict]
        detected = pick(False, "reject")
        rows = [r[arm] for r in results.values()]
        summary[arm] = dict(detected=detected, accepted=pick(True, "accept"),
            falseAlarms=pick(True, "reject"), missed=pick(False, "accept"),
            uncertain=[c for c, a in decisions.items() if a["decision"] == "uncertain"],
            exact=[c for c in detected if sorted(decisions[c]["keys"]) == sorted(truth[c])],
            followups=sum(len(r)-1 for r in rows), casesWithReads=sum(len(r)>1 for r in rows),
            initialTokens=sum(r[0]["input"] for r in rows),
            inputTokens=sum(c["input"] for r in rows for c in r),
            totalTokens=sum(c["total"] for r in rows for c in r),
            medianSeconds=median(sum(c["seconds"] for c in r) for r in rows))
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cases", type=Path, default=ROOT)
    parser.add_argument("--out", type=Path, default=Path("target/dense-neon"))
    parser.add_argument("--effective-web", type=Path, required=True)
    parser.add_argument("--run", action="store_true", help="Send synthetic measurements and skill guides to Gemini")
    args = parser.parse_args()
    pairs = {case: dataset(args.cases, case) for case in CASES}
    guide = "\n".join((args.effective_web/name).read_text() for name in (
        "SKILL.md", "references/route-testing.md", "references/redesign-preservation.md"))
    guide += "\n"+Path("skills/diometra/SKILL.md").read_text()
    if not args.run:
        print("Verified", len(pairs), "pairs. No model calls.")
        return
    args.out.mkdir(parents=True, exist_ok=True)
    ask = connect(MODEL)
    results = {case: {} for case in CASES}
    with ThreadPoolExecutor(max_workers=4) as pool:
        tasks = {pool.submit(trial, ask, args.out, guide, pairs[c][0], c, a): (c, a) for c, a in order()}
        for future in as_completed(tasks):
            c, a = tasks[future]
            results[c][a] = future.result()
            print(c, a, len(results[c][a]), flush=True)
    truth = {c: pair[1] for c, pair in pairs.items()}
    summary = summarize(results, truth)
    report = dict(cases=CASES, requirements=TASKS, truth=truth, results=results, summary=summary)
    (args.out/"results.json").write_text(encode(report))
    print(encode(summary), flush=True)
    question = ("Du beurteilst deinen abgeschlossenen Blindversuch. Je Fall erhieltst du in raw alle "
                "Einzelmessungen und in delta zuerst nur den vollständigen Felddiff, jeweils mit bis zu "
                "zwei Nachfragen. Die Sollwerte waren verdeckt. exact verlangt die richtigen IDs. "
                "Beschreibe konkrete Unterschiede mit Fallnummern, Grenzen und deinen wichtigsten Wunsch "
                "für die Schnittstelle. Prüfe, wann ein Nachladen sinnvoll war und wann es fehlte. "
                "Nenne einen überprüfbaren nächsten Versuch. Höchstens 220 Wörter auf Deutsch.")
    query(ask, args.out/"feedback.json", question, [{"text": encode(report)}])


if __name__ == "__main__":
    main()
