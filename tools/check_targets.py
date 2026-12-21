"""Check hit samples, directed spacing, offline replay and viewport crops."""
import argparse
import json
from pathlib import Path
import subprocess
import bench_header as m


def live(record):
    m.browser("set", "viewport", "900", "800")
    m.browser("eval", """document.body.innerHTML=`
        <style>
          button { box-sizing:border-box; width:16px; height:16px; padding:0; border:0 }
          #pair {display:flex; gap:4px} p,div {margin:24px}
          #shield {position:relative} b {position:absolute; inset:0}
        </style>
        <main>
          <div id="pair"><button id="a">+</button><button id="b">−</button></div>
          <div><button id="padded" style="padding:12px;width:auto;height:auto"><svg width="8" height="8"></svg></button></div>
          <p>Read the <a href="#a">notes</a> first.</p>
          <div id="shield"><button id="covered"></button><b></b></div>
          <div inert><button></button></div>
          <div><button disabled></button><button style="pointer-events:none"></button></div>
          <x-tools></x-tools>
          <div style="margin-top:1100px"><button></button></div>
        </main>`
        document.querySelector("x-tools").attachShadow({mode:"open"}).innerHTML=
            '<button style="width:16px;height:16px;padding:0" id="inner">x</button>'
        true""")
    plain = m.tool("measure", scope="main")
    assert "targets" not in plain["summary"]
    m.call("report", expect_error=True, measurementId=plain["measurementId"], instrument="targets")
    m.call("attention", expect_error=True, measurementId=plain["measurementId"], topics=["targets"])
    capture = m.tool("measure", scope="main", targets=True)
    mid = capture["measurementId"]
    summary = capture["summary"]["targets"]
    print(summary)
    assert (summary["candidates"], summary["small"], summary["intersectingTargets"]) == (7, 6, 2)
    assert (summary["excluded"], summary["inline"], summary["hitMismatch"], summary["unsampled"]) == (3, 1, 1, 1)

    def report(group):
        return m.tool("report", measurementId=mid, instrument="targets", group=group, limit=20, full=True)["items"]

    facts = report("intersection")[0]["facts"]
    assert facts["examples"][0]["circleClearance"] == -4
    assert facts["examples"][0]["targetClearance"] == 0
    assert report("unsampled")[0]["facts"]["target"]["sampling"] == "outside"
    assert "covered" in report("hitMismatch")[0]["selector"]
    assert all(s["inside"] for s in report("all")[-2]["facts"]["target"]["samples"])
    path = Path("target/targets.json")
    path.write_bytes(subprocess.check_output([m.exe, "measure", m.session, "main", "--targets"]))
    if record:
        Path("examples/targets.json").write_text(json.dumps(json.loads(path.read_bytes()), indent=2) + "\n")
    assert json.loads(subprocess.check_output([m.exe, "report", path, "targets", "intersection"]))["items"] == report("intersection")
    for view in m.tool("views", scope="#pair", targets=True, hierarchy=True, sizes=[[320, 600], [900, 800]], dpr=2)["views"]:
        hints = m.tool("attention", measurementId=view["measurementId"], shotId=view["shotId"], topics=["targets"])
        assert hints["total"] == 2 and m.tool("crop", **hints["items"][0]["crop"])["png"]
    m.browser("eval", "document.querySelector('#pair').style.gap='8px';true")
    spaced = m.tool("measure", scope="main", targets=True)["summary"]["targets"]
    assert spaced["small"] == 6 and spaced["intersectingTargets"] == 0
    assert len(report("intersection")) == 2
    assert json.loads(subprocess.check_output([m.exe, "attention", path, "targets"]))["total"] == 2
    m.browser("eval", """document.body.innerHTML='<a href="#x">i</a><a href="#y">i</a>';true""")
    inline = m.tool("measure", targets=True)
    assert inline["summary"]["targets"]["intersectingTargets"] == 2
    assert m.tool("attention", measurementId=inline["measurementId"], topics=["targets"])["total"] == 0
    m.browser("eval", """document.body.innerHTML='<button style="position:fixed;inset:0 auto auto 0"></button>'.repeat(513);true""")
    capped = m.tool("measure", targets=True)
    assert capped["summary"]["targets"]["unsampled"] == 1
    print("Verified 4px and 8px gaps, occlusion, open roots, samples, crops and frozen evidence.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    m.browser("--engine", "chrome", "open", "about:blank")
    try:
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                live(args.record)
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
