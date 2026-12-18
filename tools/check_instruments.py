"""Live instrument regression and timing check. Run from the repository root."""
import json
from pathlib import Path
import statistics
import subprocess
import sys

import bench_header as m


def check():
    m.call("measure", expect_error=True, scope=".missing")
    first = m.tool("measure", scope="#panel")
    mid = first["measurementId"]
    summary = first["summary"]
    assert summary["borders"]["frames"] == 2, summary
    assert summary["borders"]["edges"] == 9
    assert summary["borders"]["outlines"] == 1
    assert summary["surfaces"]["nestedFrameControls"] == 1
    assert summary["stacking"]["overlappingPairs"] == 1
    assert summary["stacking"]["topLayer"] == 1

    def query(instrument, group):
        return m.tool("report", measurementId=mid, instrument=instrument, group=group)["items"]

    nested, = query("surfaces", "nestedFrame")
    assert nested["selector"] == "#action"
    assert nested["facts"]["enclosing"]["selector"] == "#host >>> #surface"
    assert nested["facts"]["enclosingFrame"]["selector"] == "#panel"
    assert query("stacking", "inactiveZ")[0]["selector"] == "#line"
    assert query("stacking", "z:9999")[0]["facts"]["parentContext"]["selector"] == "#a"
    assert query("stacking", "overlap")[0]["facts"]["overlapExamples"][0]["area"] == 600
    assert query("elevation", "outer:ring") == query("elevation", "inset:hardOffset")
    assert m.tool("measure", scope="#host >>> #surface")["summary"]["borders"]["frames"] == 1
    m.browser("eval", "document.querySelector('#action').remove();true")
    assert query("surfaces", "nestedFrame") == [nested]
    assert m.tool("measure", scope="#panel")["summary"]["borders"]["frames"] == 1
    m.tool("release", id=mid)
    m.call("report", measurementId=mid, expect_error=True)
    print("Verified slots, closed details, contexts, overlap, layers, mutation and release.")


def bench(size):
    m.browser("eval", """document.body.innerHTML='<div style="border:1px solid;padding:2px">A</div>'
              .repeat(""" + str(size) + ");true")
    timings = []
    for _ in range(6):
        result, live, size_bytes = m.call("measure")
        mid = result["measurementId"]
        page, frozen, page_bytes = m.call("report", measurementId=mid,
                                          instrument="borders", group="frame", limit=3)
        assert page["total"] == size and len(page["items"]) == 3
        m.tool("release", id=mid)
        timings.append([live, frozen, size_bytes, page_bytes])
    print(size, "boxes, median live ms, report ms, summary bytes, report bytes",
          [round(statistics.median(col), 3) for col in zip(*timings)])


if __name__ == "__main__":
    m.browser("--engine", "chrome", "open", "about:blank")
    try:
        m.browser("eval", Path("examples/instruments.js").read_text())
        if "--record" in sys.argv:
            snapshot = subprocess.check_output([m.exe, "measure", m.session, "#panel"])
            Path("examples/instruments.json").write_text(json.dumps(json.loads(snapshot), indent=2) + "\n")
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                check()
                for n in (100, 5000):
                    bench(n)
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
