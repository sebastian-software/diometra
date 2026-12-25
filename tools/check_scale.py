"""Exercise large capture, coverage and paired prompt construction locally, without credentials."""
from pathlib import Path
import tempfile

from chrome_mcp import m
from contract_cases import cli
from neon_scale import MODEL, encode, load, refine, score, trial
from neon_scale_context import follow
from scale_cases import TASKS, collect, oracle

UNION = [dict(field="control.tabIndex", op="gt", value=0),
         dict(field="attributes.data-event", op="eq", value="legacy")]
ENABLED = dict(field="control.disabled", op="eq", value=False)


def simulate(path, data):
    bodies = []
    fields, task = TASKS["mixed"]
    truth = oracle(data, "mixed")

    def fake(body):
        bodies.append(body)
        a = dict(decision="read", keys=[], evidence="Read matching IDs", where=[ENABLED], anyOf=UNION)
        if len(bodies) > 1:
            a = dict(decision="reject", keys=truth["keys"], evidence="Matched")
        return {"modelVersion": MODEL, "usageMetadata": dict(promptTokenCount=100, totalTokenCount=120),
                "candidates": [dict(finishReason="STOP", content={"parts": [{"text": encode(a)}]})]}

    args = (path.parent, "PRIVATE GUIDE", str(path.stem), (path, fields, task, truth), 10)
    r = trial(fake, *args)
    assert len(bodies) == 3 and trial(None, *args) == r
    full, brief = sorted(bodies[1:], key=lambda b: -len(b["contents"]))
    assert len(full["contents"]) == 3 and len(brief["contents"]) == 1
    assert "PRIVATE GUIDE" in encode(full) and "PRIVATE GUIDE" not in encode(brief)
    assert "contract-summary" not in encode(brief)
    assert all(encode(r["reply"]) in b["contents"][-1]["parts"][0]["text"] for b in (full, brief))
    assert score({"one": r}, {"one": truth}, "brief")["exact"] == 1

    # An incomplete first predicate returns too many rows. Only its counts may reach the retry.
    wide = dict(first=dict(answer=dict(where=[ENABLED])), reply=dict(selection=dict(matched=1979)))
    bodies.clear()
    changes = refine(fake, path.parent, {"one": args[3]}, {"one": wide}, 64)
    assert changes["one"]["original"]["overLimit"] and not changes["one"]["original"]["items"]
    assert changes["one"]["reply"]["selection"]["matched"] == 14
    assert changes["one"]["final"]["answer"]["keys"] == truth["keys"]

    def flat(body):
        if not bodies:
            assert "conditions" in body["generationConfig"]["responseSchema"]["required"]
            conditions = [dict(ENABLED, group="required")] + [dict(c, group="alternative") for c in UNION]
            answer = dict(decision="read", keys=[], evidence="Narrow", conditions=conditions)
            bodies.append(body)
            return {"modelVersion": MODEL, "usageMetadata": dict(promptTokenCount=100, totalTokenCount=120),
                    "candidates": [dict(finishReason="STOP", content={"parts": [{"text": encode(answer)}]})]}
        return fake(body)

    wide["first"]["answer"]["decision"] = "read"
    bodies.clear()
    result = follow(flat, path.parent, "scoped", args[3], wide)
    assert result["blocked"]["overLimit"] and not result["blocked"]["items"]
    assert result["reply"]["selection"]["matched"] == 14
    assert result["reply"]["scope"][0]["commonRole"] == "button"
    assert result["reply"]["scope"][0]["ranges"]["control.tabIndex"] == [-1, 1]
    assert result["final"]["answer"]["keys"] == truth["keys"]


def check(path, cid, n):
    data = load(path)
    conditions = {
        "ten": dict(where=[dict(field="attributes.data-mode", op="ne", value="current")]),
        "union": dict(anyOf=UNION),
        "mixed": dict(where=[ENABLED], anyOf=UNION),
        "null": dict(where=[dict(field="attributes.aria-controls", op="isNull")]),
        "joint": dict(where=[ENABLED, dict(field="control.tabIndex", op="lt", value=0)]),
        "clear": dict(where=[dict(field="attributes.data-zone", op="eq", value="primary"),
                             dict(field="control.tabIndex", op="ne", value=0)]),
        "unknown": dict(where=[ENABLED, dict(field="contrast.ratio", op="lt", value=4.5)]),
    }
    for kind, (fields, _) in TASKS.items():
        spec = dict(mode="brief", fields=fields, **conditions[kind])
        result = m.tool("contract_read", id=cid, **spec)
        assert result == cli("contract-read", path, encode(spec))
        assert result["scope"][0]["candidates"] == n
        assert result["scope"][0]["commonTag"] == "button"
        if kind == "unknown":
            assert result["scope"][0]["ranges"]["contrast.ratio"][0] >= 4.5
        expected = oracle(data, kind)
        assert sorted(row[1] for row in result["items"]) == expected["keys"]
        counts = result["selection"]
        assert counts["candidates"] == n and counts["unknown"] == len(expected["unknown"])
        assert counts["matched"] + counts["excluded"] + counts["unknown"] == n
    summary = m.tool("contract_read", id=cid, mode="summary", fields=TASKS["ten"][0])
    rare = next(b for b in summary["summaries"][0]["distribution"]["buckets"] if b["value"] == "old")
    assert rare["examples"] == oracle(data, "ten")["keys"]
    assert "items" not in summary
    spec = dict(fields=["attributes.data-id"], mode="brief")
    guarded = m.tool("contract_read", id=cid, maxMatches=64, **spec)
    assert guarded["overLimit"] and not guarded["items"] and guarded["selection"]["matched"] == n
    assert guarded == cli("contract-read", path, encode(dict(spec, maxMatches=64)))
    first = m.tool("contract_read", id=cid, **spec)
    second = m.tool("contract_read", id=cid, offset=first["page"]["nextOffset"], **spec)
    joined = first["items"] + second["items"]
    assert joined == cli("contract-read", path, encode(spec))["items"][:len(joined)]
    if n == 2000:
        m.call("contract", fixture="limit", build="head", state="loaded", expect_error=True,
               targets=[dict(key="all", selector="button,footer", by="data-id")])
        m.call("contract_read", id=cid, fields=["tag"], anyOf=UNION*5, expect_error=True)
        simulate(path, data)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        collect(Path(work), check)
