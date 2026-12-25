"""Verify the CLI and MCP contract paths against local pages. No model or network."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from chrome_mcp import m, session
from contract_cases import CASES, cli, collect, conditions
from neon_contracts import ARMS, evidence, order, score


def check_paging(page):
    # A real focus step replaces the controls, reverses their order and loses one hook.
    page.write_text("""<!doctype html><h1>Stories</h1>
    <button onfocus="render(true)">Refresh</button><main></main><script>
    function render(after){
      const ids=Array.from({length:40},(_,i)=>i)
      if(after) ids.reverse()
      document.querySelector('main').replaceChildren(...ids.map(i=>{
        const link=document.createElement('a')
        link.href='#'+i
        link.dataset.id=String(i)
        if(!after || i!==27) link.dataset.event='vote'
        link.textContent='Vote '+i
        link.style.cssText='display:block;height:16px;line-height:16px'
        return link
      }))
    }
    render(false)
    </script>""")
    plan = dict(fixture="stories", state="loaded", build="base", targets=[
        dict(key="vote", selector="main a", by="data-id", attributes=["data-event"])])
    with session(page.as_uri(), width=800):
        old = m.tool("contract", **plan)["contractId"]
        base = m.tool("read", id=old, full=True)
        assert base["groups"][0][0]["attributes"]["data-id"] == "0"
        m.tool("focus", key="Tab")
        new = m.tool("contract", **dict(plan, build="head"))["contractId"]
        assert m.tool("read", id=old, full=True) == base
        args = dict(before=old, after=new)
        delta = m.tool("contract_diff", **args, full=True)
        assert delta["comparable"] and delta["matched"] == 40
        changed = [(c["key"], f["after"]) for c in delta["changes"] for f in c["fields"]
                   if f["path"] == "/attributes/data-event"]
        assert changed == [("27", None)], changed
        for tool, params, expected in (("contract_diff", args, delta), ("read", {"id": old}, base)):
            offset = 0
            rows = []
            while True:
                data = m.tool(tool, offset=offset, **params)
                assert data["page"]["offset"] == offset and not data["page"]["oversize"]
                rows.extend(data["changes"] if tool == "contract_diff" else data["groups"][0])
                if "nextOffset" not in data["page"]:
                    break
                assert data["page"]["nextOffset"] > offset
                offset = data["page"]["nextOffset"]
            assert offset > 0
            assert rows == (expected["changes"] if tool == "contract_diff" else expected["groups"][0])
        fields = ["attributes.data-event", "geometry", "accessibility.name", "visibility.self",
                  "control.labels", "control.disabled", "contrast.ratio", "control.focused"]
        left, right = page.parent/"old.json", page.parent/"new.json"
        left.write_text(json.dumps(base))
        right.write_text(json.dumps(m.tool("read", id=new, full=True)))
        for tool, params, arrays, expected in (
            ("contract_diff", dict(**args, fields=fields),
             ("issues", "coverage", "summaries", "duplicateNames", "hitGaps", "changes"),
             cli("contract-diff", left, right, *fields)),
            ("contract_read", dict(id=new, fields=fields), ("fieldCoverage", "items", "missingKeys"),
             cli("contract-read", right, json.dumps(dict(fields=fields))))):
            assert m.tool(tool, full=True, **params) == expected
            offset = 0
            joined = {k: [] for k in arrays}
            while True:
                result = m.tool(tool, offset=offset, **params)
                for k in arrays:
                    joined[k].extend(result[k])
                if "nextOffset" not in result["page"]:
                    break
                assert result["page"]["nextOffset"] > offset
                offset = result["page"]["nextOffset"]
            assert offset and all(joined[k] == expected[k] for k in arrays)
        query = dict(target="vote", fields=fields[:1], keys=["27","absent"])
        assert m.tool("contract_read", id=old, **query)["items"][0]["values"] == ["vote"]
        head = m.tool("contract_read", id=new, **query)
        assert head["items"][0]["values"] == [None] and head["missingKeys"] == ["absent"]
        where = [dict(field="attributes.data-event", op="isNull"),
                 dict(field="geometry.height", op="gte", value=16)]
        params = dict(fields=["accessibility.name"], where=where)
        filtered = m.tool("contract_read", id=new, **params)
        assert filtered == cli("contract-read", right, json.dumps(params))
        assert filtered["selection"] == dict(candidates=40, matched=1, excluded=39, unknown=0)
        assert filtered["items"][0]["key"] == "27"
        assert not m.tool("contract_read", id=old, **params)["items"]
        assert "control.focused" in delta["coverage"][0]["capturedFields"]
        assert delta["coverage"][0]["fieldGaps"]["attributes.data-event"]["after"]["null"] == 1
        m.call("contract_read", id=new, fields=["tag"],
               where=[dict(field="control.focused", op="eq", value="false")], expect_error=True)
        m.call("contract_read", id=new, fields=["value"], expect_error=True)
        m.call("contract_diff", **args, fields=[], expect_error=True)
        m.tool("release", ids=[old, new])
        m.call("contract_read", id=old, fields=fields, expect_error=True)
        m.call("contract_diff", expect_error=True, **args)


def check_cli(folder):
    page = folder/"example.html"
    plan = folder/"plan.json"
    files = []
    for build in ("base", "head"):
        # Different documents, selectors and processes. Store no live handles.
        page.write_text(f'<!doctype html><button id="{build}">{build}</button>')
        plan.write_text(json.dumps(dict(fixture="button", state="idle", build=build,
                                        targets=[dict(key="save", selector="#"+build)])))
        with session(page.as_uri(), ready="#"+build, width=800) as endpoint:
            env = dict(os.environ, DIOMETRA_CDP=endpoint)
            env.pop("DIOMETRA_TARGET", None)
            result = subprocess.check_output([m.exe, "contract", "-", plan], env=env)
        files.append(folder/(build+".json"))
        files[-1].write_bytes(result)
    delta = cli("contract-diff", *files)
    assert delta["matched"] == 1
    assert any(f["path"] == "/accessibility/name" and f["after"] == "head"
               for f in delta["changes"][0]["fields"])


def check_cases(folder):
    collect(folder)
    assert len(set(order())) == 2*len(CASES) == 24
    assert sum(c[2] for c in CASES.values()) == 6
    for case in CASES:
        left, right = (evidence(folder, case, arm) for arm in ARMS)
        assert left == [p for p in right if 'diometra.contract-diff/1' not in p.get("text", "")]
        assert len(right) - len(left) == len(conditions(case))
    def snapshot(case, view, build="head"):
        return json.loads((folder/case/view/(build+".json")).read_text())

    def item(case, view, group=0):
        return snapshot(case, view)["groups"][group][0]

    # Validate that the six negative controls still reproduce their seeded defects.
    login = snapshot("news-login", "751-default")
    assert login["overflowXPx"] == 0 and login["groups"][0][0]["visibility"]["outside"] == 9
    assert item("gov-label", "640-default")["control"]["labels"] == 0
    assert item("gov-submit", "640-default")["attributes"]["data-event"] is None
    assert item("wiki-search", "800-default", 1)["visibility"]["skipped"] == "no-visible-box"
    assert item("docs-colour", "800-dark")["contrast"]["ratio"] < 4.5
    assert item("docs-menu", "1023-default")["visibility"]["skipped"] == "no-visible-box"

    assert item("news-search", "800-default")["control"]["labels"] == 1
    assert item("gov-filter", "640-default")["control"]["expanded"] == "true"
    assert item("docs-skip", "800-default", 2)["control"]["focused"]
    for theme in ("light", "dark"):
        assert item("wiki-colour", "800-"+theme)["contrast"]["ratio"] >= 4.5
    for case in ("news-votes", "wiki-citations"):
        controls = snapshot(case, "800-default")["groups"][0]
        names = {row["accessibility"]["name"] for row in controls}
        assert len(names) == 3 and all(names)

    rows = {case: {arm: dict(answer=dict(decision="uncertain"), seconds=1, inputTokens=1)
                   for arm in ARMS} for case in CASES}
    for arm in score(rows).values():
        assert not arm["accepted"] and not arm["detected"] and len(arm["uncertain"]) == 12


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        check_paging(root/"stories.html")
        check_cli(root)
        check_cases(root/"cases")
