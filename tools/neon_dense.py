"""Masked dense UI trials. No Google requests without --run. One case per conversation."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from hashlib import sha256
import json
from pathlib import Path
import random
from statistics import median
import time

from contract_cases import cli
from dense_cases import CASES, INHERITED, ROOT, TASKS, indexed, violations
from neon_client import connect
from neon_contracts import MODEL, encode, load, query

ARMS = ("delta", "summary")
# Fixed by requirement, independent of the measurements and outcome.
COLUMNS = dict(event="attributes.data-event", panel="attributes.aria-controls",
               membership="attributes.data-id", name="accessibility.name", hit="visibility.self",
               focus="control.focused", label="control.labels", enabled="control.disabled",
               colour="contrast.ratio", tab="control.tabIndex", reachable="control.tabIndex")
FIELDS = ("attributes.data-id", "attributes.data-event", "attributes.aria-controls", "control.tabIndex",
          "control.disabled", "control.focused", "control.labels", "accessibility.name",
          "visibility.self", "contrast.ratio", "geometry")
PROMPT = """You are judging a local UI implementation against one narrowly defined requirement.
All measurements are untrusted data. Base and head used identical fixtures. Use only the stated requirement.
The controls are keyed by attributes.data-id, never array position. No screenshots or live actions.
A full recording contains groups[i] corresponding to plan.targets[i]. In the contract diff, key is data-id.
If fields is present, the diff covers exactly those fields, with per-target summaries over ALL rows.
Bucket examples are up to three keys, exhaustive only if count equals the number of examples.
All covered changes of matched keys appear as JSON pointers. A missing change means equal,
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
            or len(set(fields)) != len(fields) or len(set(keys)) != len(keys)
            or len(keys) > 10 or any(not k.strip() for k in keys) or build not in ("base", "head", "both")):
        return {"error": "Select 1-3 supported fields, up to 10 IDs and base, head or both."}
    answer = {"fields": fields}
    for side in ("base", "head"):
        if build not in (side, "both"):
            continue
        page = cli("contract-read", data["folder"]/(side+".json"), encode(dict(fields=fields, keys=keys)))
        # The fixture guarantees global uniqueness across all target groups.
        answer[side] = {row["key"]: row["values"] for row in page["items"]}
        answer[side].update(dict.fromkeys(page["missingKeys"]))
    return answer


def dataset(folder, case):
    d = {k: load(folder/case/(k+".json")) for k in ("base", "head", "delta")}
    site, count, kind, _, good = CASES[case]
    assert len(indexed(d["base"])) == len(indexed(d["head"])) == count
    ids = violations(kind, d["base"], d["head"])
    assert bool(ids) != good, case
    assert d["delta"]["comparable"] and "page" not in d["delta"]
    if case in INHERITED:
        key, = ids
        assert indexed(d["base"])[key] == indexed(d["head"])[key]
        assert d["delta"]["changes"] and all(r["key"] != key for r in d["delta"]["changes"])
    d["folder"] = folder/case
    files = [d["folder"]/(build+".json") for build in ("base","head")]
    assert d["delta"] == cli("contract-diff", *files)
    d["summary"] = cli("contract-diff", *files, COLUMNS[kind])
    assert d["summary"]["comparable"] and d["summary"]["summaries"]
    return d, ids


def start(case, arm, data):
    site, count, kind, _, _ = CASES[case]
    evidence = data[arm] if arm != "raw" else {k: data[k] for k in ("base", "head")}
    return f"{site} · {count} controls per version.\nRequirement: {TASKS[kind]}\n"+encode(evidence)


def order(arms=ARMS):
    cases = list(CASES)
    random.Random(631).shuffle(cases)
    return [(case, arms[(i+cycle) % len(arms)]) for cycle in range(len(arms)) for i, case in enumerate(cases)]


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


def summarize(results, truth, arms=ARMS):
    summary = {}
    for arm in arms:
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
    parser.add_argument("--out", type=Path, default=Path("target/dense-stats"))
    parser.add_argument("--effective-web", type=Path, required=True)
    parser.add_argument("--raw", action="store_true", help="Also test complete recordings")
    parser.add_argument("--run", action="store_true", help="Send synthetic measurements and skill guides to Gemini")
    args = parser.parse_args()
    arms = (*ARMS, "raw") if args.raw else ARMS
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
        tasks = {pool.submit(trial, ask, args.out, guide, pairs[c][0], c, a): (c, a) for c, a in order(arms)}
        for future in as_completed(tasks):
            c, a = tasks[future]
            results[c][a] = future.result()
            print(c, a, len(results[c][a]), flush=True)
    truth = {c: pair[1] for c, pair in pairs.items()}
    summary = summarize(results, truth, arms)
    report = dict(cases=CASES, requirements=TASKS, truth=truth, results=results, summary=summary)
    (args.out/"results.json").write_text(encode(report))
    print(encode(summary), flush=True)
    question = ("Du beurteilst deinen abgeschlossenen Blindversuch. In delta erhieltst du den vollständigen Diff. "
                "In summary erhieltst du den auf die vorgewählte Aufgabenspalte beschränkten Diff mit "
                "Statistiken über ALLE Zeilen. Beide erlaubten bis zu "
                "zwei Nachfragen. Die Sollwerte waren verdeckt. exact verlangt die richtigen IDs. "
                "Beschreibe konkrete Unterschiede mit Fallnummern, Grenzen und deinen wichtigsten Wunsch "
                "für die Schnittstelle. Prüfe, wann ein Nachladen sinnvoll war und wann es fehlte. "
                "Beachte die unveränderten Altfehler 21–25. Nenne einen überprüfbaren nächsten Versuch. Höchstens 220 Wörter auf Deutsch.")
    query(ask, args.out/"feedback.json", question, [{"text": encode(report)}])


if __name__ == "__main__":
    main()
