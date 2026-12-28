"""Verify the frozen CLI, actual MCP pages and masked evaluator without any API access."""
import argparse
from pathlib import Path
import tempfile

import bulk_cases
from chrome_mcp import m
from neon_bulk import MODEL, encode, grade, load, read, trial

BUTTON = dict(field="tag", op="eq", value="button")
LINK = dict(field="tag", op="eq", value="a")
POSITIVE = dict(field="control.tabIndex", op="gt", value=0)
OLD = dict(field="attributes.data-mode", op="eq", value="old")
FILTERS = {
    "edge": dict(where=[POSITIVE]),
    "over": dict(where=[OLD]),
    "joint": dict(where=[BUTTON], anyOf=[POSITIVE, OLD]),
    "links": dict(where=[LINK, dict(field="attributes.data-event", op="ne", value="open")]),
    "clear": dict(where=[LINK, dict(field="control.tabIndex", op="ne", value=0)]),
    "null": dict(where=[BUTTON, dict(field="attributes.aria-controls", op="isNull")]),
    "missing": dict(where=[LINK, dict(field="contrast.ratio", op="lt", value=4.5)]),
    "all": dict(where=[dict(field="attributes.data-state", op="ne", value="verified")]),
}


def pages(cid, spec):
    result = m.tool("contract_read", id=cid, **spec)
    count = 1
    while "nextOffset" in result.get("page", {}):
        offset = result["page"]["nextOffset"]
        page = m.tool("contract_read", id=cid, offset=offset, **spec)
        assert page["page"]["offset"] == offset and page["page"]["returned"] > 0
        assert page["selection"] == result["selection"]
        for key in ("items", "scope", "missingKeys", "fieldCoverage"):
            if key in page:
                result[key].extend(page[key])
        result["page"] = page["page"]
        count += 1
        assert count <= 2048
    result.pop("page", None)
    return result, count


def simulate(folder, case, arm):
    bodies = []

    def fake(body):
        bodies.append(body)
        answer = dict(evidence="Measured", keys=[], conditions=[], decision="export")
        if len(bodies) == 1:
            answer.update(decision="export" if arm in ("adaptive", "joint") else "read",
                          conditions=[dict(OLD, group="required")])
        return dict(modelVersion=MODEL, usageMetadata=dict(promptTokenCount=1, totalTokenCount=2),
                    candidates=[dict(finishReason="STOP", content=dict(parts=[dict(text=encode(answer))]))])

    row = trial(fake, folder, arm, arm, case)
    assert grade(row, case[3]) and len(bodies) == (1 if arm in ("adaptive", "joint") else 2)
    assert not grade(dict(row, keys=row["keys"][:64]), case[3])
    assert not grade(dict(row, keys=row["keys"][:-1] + row["keys"][:1]), case[3])
    assert trial(None, folder, arm, arm, case) == row


def check(cid, data):
    for name, filters in FILTERS.items():
        path, fields, _, truth = data["bulk-" + name]
        table, _ = pages(cid, dict(mode="joint", fields=fields))
        assert table == read(path, fields, {}, "joint")
        summary = table["summaries"][0]
        if name == "null":
            assert not summary["complete"] and summary["buckets"] == []
            counts = {r["tag"]: r["fields"]["attributes.aria-controls"] for r in summary["coverageByTag"]}
            assert counts["a"] == dict(measured=1000, null=0, missing=0, skipped=0)
            assert counts["button"] == dict(measured=873, null=127, missing=0, skipped=0)
            subset, _ = pages(cid, dict(mode="joint", fields=fields, where=[BUTTON]))
            assert "coverageByTag" not in subset["summaries"][0]
            assert table["selection"]["matched"] == 2000
        else:
            assert summary["complete"]
            assert sum(b["count"] for b in summary["buckets"]) == 2000
        if name == "joint":
            counts = {tuple(b["values"]): b["count"] for b in summary["buckets"]}
            assert counts == {("button", 0, "current"): 895, ("button", 1, "current"): 40,
                              ("button", 0, "old"): 41, ("button", 1, "old"): 24,
                              ("a", 0, "current"): 1000}
        for mode in ("selection", "keys"):
            spec = dict(mode=mode, fields=fields, **filters)
            result, count = pages(cid, spec)
            assert result == read(path, fields, filters, mode)
            assert result["selection"]["matched"] == len(truth["keys"])
            assert result["selection"]["unknown"] == len(truth["unknown"])
            if mode == "keys":
                assert result["items"] == [["mixed", key] for key in truth["keys"]]
                if name == "all":
                    assert count > 1
            else:
                assert "items" not in result
                scope = result["scope"][0]
                assert scope["tagCounts"] == {"a": 1000, "button": 1000}
                assert scope["roleCounts"] == {"link": 1000, "button": 1000}
                assert scope["exampleKeys"] == truth["keys"][:3]
                assert scope["unknownExampleKeys"] == truth["unknown"][:3]
        if name in ("edge", "over"):
            result = m.tool("contract_read", id=cid, fields=fields, mode="brief", maxMatches=64, **filters)
            assert result["overLimit"] == (name == "over")
            assert len(result["items"]) == (64 if name == "edge" else 0)
    with tempfile.TemporaryDirectory() as work:
        for arm in ("short", "direct", "adaptive", "joint"):
            simulate(Path(work), data["bulk-over"], arm)


def replay(cid, cases, recordings):
    for directory in recordings:
        rows = load(directory / "results.json")["rows"]
        for name, (_, fields, _, truth) in cases.items():
            row = rows[name]
            if row["calls"][-1]["answer"]["decision"] != "export":
                continue
            spec = dict(mode="keys", fields=fields, **row["filters"])
            result, count = pages(cid, spec)
            assert result["selection"] == row["selection"]
            assert result["items"] == [["mixed", key] for key in row["keys"]]
            print(directory.name, name, count, "pages", len(row["keys"]), "keys", grade(row, truth))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", type=Path, nargs="+", default=[])
    args = parser.parse_args()

    def verify(cid, cases):
        check(cid, cases)
        replay(cid, cases, args.replay)

    with tempfile.TemporaryDirectory() as work:
        bulk_cases.collect(Path(work), verify)
