"""Exercise masked input construction, incremental reads and scoring without a model."""
from pathlib import Path
import tempfile

from dense_cases import CASES, INHERITED, collect
from neon_contracts import MODEL, encode
from neon_dense import ARMS, COLUMNS, dataset, order, read, start, summarize, trial


def simulate(folder, data):
    responses = iter([
        dict(decision="read", keys=[], build="head", fields=["contrast.ratio"], evidence="Check values"),
        dict(decision="read", keys=[], build="base", fields=["visibility.self"], evidence="Check hits"),
        dict(decision="uncertain", keys=[], evidence="Insufficient evidence"),
    ])

    def fake(body):
        answer = next(responses)
        enums = body["generationConfig"]["responseSchema"]["properties"]["decision"]["enum"]
        assert ("read" in enums) == (answer["decision"] == "read")
        return {"modelVersion": MODEL, "usageMetadata": dict(promptTokenCount=100, totalTokenCount=120),
                "candidates": [dict(finishReason="STOP", content={"parts": [{"text": encode(answer)}]})]}

    calls = trial(fake, folder, "Guide", data, "12", "delta")
    assert len(calls) == 3 and sum(c["input"] for c in calls) == 300
    # Replay must not ask the provider a second time.
    assert trial(None, folder, "Guide", data, "12", "delta") == calls
    try:
        trial(None, folder, "Different guide", data, "12", "delta")
    except ValueError as ex:
        assert "Stale response" in str(ex)
    else:
        raise AssertionError("changed request used cached evidence")


def check(folder):
    assert len(CASES) == 25 and sum(c[-1] for c in CASES.values()) == 10
    assert len(set(order())) == len(order()) == 50
    assert sum(arm == "delta" for _, arm in order()[:25]) in (12,13)
    truth, responses = {}, {}
    for case, (_, n, kind, _, good) in CASES.items():
        data, ids = dataset(folder, case)
        truth[case] = ids
        for arm in ARMS:
            request = start(case, arm, data)
            value = data[arm]
            assert request.split("\n")[-1] == encode(value)
        scoped = data["summary"]
        assert scoped["fields"] == [COLUMNS[kind]]
        assert scoped["matched"] == data["delta"]["matched"]
        for side in ("before","after"):
            assert sum(s[side]["measured"] for s in scoped["summaries"]) == n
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
    responses["02"]["summary"][0]["answer"] = dict(decision="reject", keys=["unrelated"])
    responses["01"]["delta"][0]["answer"] = dict(decision="uncertain", keys=[])
    scores = summarize(responses, truth)
    assert len(scores["summary"]["detected"]) == 15 and len(scores["summary"]["exact"]) == 14
    assert scores["delta"]["uncertain"] == ["01"] and not scores["delta"]["falseAlarms"]
    simulate(folder, dataset(folder, "12")[0])


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        collect(root)
        check(root)
