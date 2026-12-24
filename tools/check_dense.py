"""Exercise masked input construction, incremental reads and scoring without a model."""
import json
from pathlib import Path
import tempfile

from dense_cases import CASES, INHERITED, MULTIPLE, COMBINED, collect
from neon_contracts import MODEL, encode
from neon_dense import ARMS, COLUMNS, FULL_DIFF, dataset, order, read, start, summarize, trial


def simulate(folder, data):
    responses = iter([
        dict(decision="read", keys=[], build="head", fields=["contrast.ratio"],
             where=[dict(field="contrast.ratio", op="lt", value=4.5)], evidence="Check values"),
        dict(decision="read", keys=[], build="base", fields=["visibility.self"], evidence="Check hits"),
        dict(decision="uncertain", keys=[], evidence="Insufficient evidence"),
    ])

    def fake(body):
        answer = next(responses)
        if answer.get("build") == "base":
            reply = json.loads(body["contents"][-1]["parts"][0]["text"])
            assert not reply["head"] and reply["selection"]["head"]["unknown"] == 0
        enums = body["generationConfig"]["responseSchema"]["properties"]["decision"]["enum"]
        assert ("read" in enums) == (answer["decision"] == "read")
        return {"modelVersion": MODEL, "usageMetadata": dict(promptTokenCount=100, totalTokenCount=120),
                "candidates": [dict(finishReason="STOP", content={"parts": [{"text": encode(answer)}]})]}

    calls = trial(fake, folder, "Guide", data, "12", "filtered")
    assert len(calls) == 3 and sum(c["input"] for c in calls) == 300
    # Replay must not ask the provider a second time.
    assert trial(None, folder, "Guide", data, "12", "filtered") == calls
    try:
        trial(None, folder, "Different guide", data, "12", "filtered")
    except ValueError as ex:
        assert "Stale response" in str(ex)
    else:
        raise AssertionError("changed request used cached evidence")


def check_conditions(data, kind, count, ids):
    predicates = dict(hit=[("ne", 9)], label=[("ne", 1)], enabled=[("eq", True)],
                      colour=[("lt", 4.5)], reachable=[("ne", 0)],
                      enabledTab=[("eq", False), ("ne", 0)], tabHits=[("eq", 0), ("ne", 9)],
                      enabledLabel=[("eq", False), ("ne", 1)])
    assert len(COLUMNS[kind]) == len(predicates[kind])
    filters = [dict(field=f, op=op, value=v)
               for f, (op, v) in zip(COLUMNS[kind], predicates[kind])]
    req = dict(build="head", keys=[], fields=["attributes.data-id"], where=filters)
    assert "error" in read(data, req)
    reply = read(data, req, filtered=True)
    assert sorted(reply["head"]) == sorted(ids)
    assert reply["selection"]["head"] == dict(candidates=count, matched=len(ids),
                                              excluded=count-len(ids), unknown=0)


def check(folder):
    assert len(CASES) == 35 and sum(c[-1] for c in CASES.values()) == 12
    assert len(set(order())) == len(order()) == 70
    assert sum(arm == "filtered" for _, arm in order()[:35]) in (17, 18)
    truth, responses, distributions = {}, {}, {}
    for case, (_, n, kind, _, good) in CASES.items():
        data, ids = dataset(folder, case)
        truth[case] = ids
        for arm in ARMS:
            request = start(case, arm, data)
            value = data[arm]
            assert request.split("\n")[-1] == encode(value)
        scoped = data["filtered"]
        assert scoped["matched"] == data["delta"]["matched"]
        assert all("capturedFields" not in g for g in data["summary"]["coverage"])
        for g in scoped["coverage"]:
            assert set(COLUMNS[kind]) <= set(g["capturedFields"])
        if kind in FULL_DIFF:
            assert scoped == data["delta"]
        else:
            assert scoped["fields"] == COLUMNS[kind]
            for field in COLUMNS[kind]:
                for side in ("before", "after"):
                    assert sum(s[side]["measured"] for s in scoped["summaries"] if s["field"] == field) == n
        if case in MULTIPLE or case in COMBINED:
            check_conditions(data, kind, n, ids)
            distributions[case] = [
                (s["target"], s["field"], side,
                 sorted((b["value"], b["count"]) for b in s[side]["buckets"]))
                for s in scoped["summaries"] for side in ("before", "after")]
        if case in INHERITED:
            assert any(b["count"] == 1 and b["examples"] == ids
                       for s in scoped["summaries"] for b in s["after"]["buckets"])
        subset = read(data, dict(build="both", fields=["control.tabIndex"], keys=[]))
        assert len(subset["base"]) == len(subset["head"]) == n
        first = next(iter(subset["head"]))
        partial = read(data, dict(build="head", fields=["control.tabIndex"], keys=[first]))
        assert "base" not in partial and partial["head"] == {first: subset["head"][first]}
        assert "error" in read(data, dict(build="head", fields=["value"]))
        assert "error" in read(data, dict(build="head", fields=["geometry"], keys=["k"]*11))
        answer = {"decision": "accept" if good else "reject", "keys": ids}
        responses[case] = {arm: [dict(answer=answer, seconds=1, input=100, total=110)] for arm in ARMS}
    for a, b in (("31", "32"), ("33", "34")):
        assert distributions[a] == distributions[b] and bool(truth[a]) != bool(truth[b])
    responses["02"]["summary"][0]["answer"] = dict(decision="reject", keys=["unrelated"])
    responses["01"]["filtered"][0]["answer"] = dict(decision="uncertain", keys=[])
    scores = summarize(responses, truth)
    assert len(scores["summary"]["detected"]) == 23 and len(scores["summary"]["exact"]) == 22
    assert scores["filtered"]["uncertain"] == ["01"] and not scores["filtered"]["falseAlarms"]
    simulate(folder, dataset(folder, "12")[0])


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        collect(root)
        check(root)
