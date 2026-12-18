"""Run from the root after cargo build --release --locked. Uses a new, blank tab."""
import json
from pathlib import Path
import subprocess
import sys
import bench_header as m


def live():
    def js(code):
        return json.loads(m.browser("eval", code))

    def region(x, y, w, h):
        return dict(x=x, y=y, width=w, height=h)

    m.browser("set", "viewport", "390", "844")
    m.browser("eval", Path("examples/reading.js").read_text())
    m.call("views", expect_error=True, sizes=[[0, 800]])
    for options in ({}, {"selector": "#edge"}, {"fullPage": True}, {}):
        shot = m.tool("screenshot", **options)
        assert shot["width"] == (40 if "selector" in options else 390), shot["width"]
        hit = m.tool("locate", shotId=shot["shotId"], x=360-shot["clip"]["x"], y=30-shot["clip"]["y"])
        assert any(c["tag"] == "button" for c in hit["candidates"]), hit
    assert js("[innerWidth,innerHeight]") == [390, 844]
    js("scrollTo(0,100);true")
    m.call("views", expect_error=True, sizes=[[800, 600]], scope=".missing")
    assert js("[innerWidth,innerHeight,scrollY]") == [390, 844, 100]
    pair = m.tool("views", sizes=[[900, 600], [320, 720]], dpr=2, fullPage=True)["views"]
    assert js("[innerWidth,innerHeight,scrollY,devicePixelRatio]") == [390, 844, 100, 1]
    assert [v["width"] for v in pair] == [1800, 640]
    sid, mid = pair[1]["shotId"], pair[1]["measurementId"]
    assert any(c["tag"] == "button" for c in m.tool("locate", shotId=sid, x=580, y=60)["candidates"])
    crop = m.tool("crop", shotId=sid, region=region(540, 10, 100, 100))
    assert crop["sourcePixels"]["x"] == 540
    m.call("crop", expect_error=True, shotId=sid, region=region(550, 10, 100, 100))
    assert m.tool("read", id=sid)["width"] == 640
    before = m.tool("attention", measurementId=mid, topics=["rhythm"])
    assert [i["reason"] for i in before["items"]] == ["group-gap-inversion"], before
    visual=m.tool("attention",measurementId=mid,shotId=sid,topics=["rhythm"])
    assert m.tool("crop", **visual["items"][0]["crop"])["sourcePixels"]["width"]>100
    m.call("attention",expect_error=True,measurementId=mid,shotId=pair[0]["shotId"])
    assert "attention" not in m.tool("report", measurementId=mid)
    before_style=js("[document.querySelector('#title').getAttribute('style')]")
    trial = m.tool("wrap_trial", selector="#title")
    assert js("scrollY")==100
    after_style=js("[document.querySelector('#title').getAttribute('style')]")
    assert "attention" not in trial and before_style == after_style,(before_style,after_style,trial)
    js("document.querySelector('#two').style.paddingTop='50px';scrollTo(0,0);true")
    assert m.tool("attention", measurementId=mid, topics=["rhythm"]) == before
    after = m.tool("measure")["measurementId"]
    assert m.tool("attention", measurementId=after, topics=["rhythm"])["total"] == 0
    js("document.querySelector('#two').removeAttribute('style');true")
    first = m.tool("focus", key="Tab")
    assert first["shots"][0]["focus"]["active"] is None
    assert first["shots"][1]["focus"]["active"]["selector"] == "#edge"
    assert first["difference"]["changedPixels"] > 0
    second = m.tool("focus", key="Tab", attention=True)["shots"][1]["focus"]
    assert second["active"]["facts"]["chain"] == ["#panel", "#panel >>> #inside"]
    assert second["inspection"]["accessibility"]["name"] == "Open"
    assert second["attention"] == []
    m.call("focus", expect_error=True, key="Enter")
    assert m.tool("focus", key="Shift+Tab")["shots"][1]["focus"]["active"]["selector"] == "#edge"
    js("document.body.insertAdjacentHTML('beforeend','<div style=\"position:fixed;inset:0;background:white;z-index:5\"></div>');true")
    focus = m.tool("focus", attention=True)["shots"][0]["focus"]
    assert focus["attention"][0]["reason"] == "focus-hit-mismatch"
    print("Verified narrow screenshots, DPR 2, restoration, frozen reports, trials, shadow focus and occlusion.")


if __name__ == "__main__":
    m.browser("--engine", "chrome", "open", "about:blank")
    try:
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                live()
                if "--record" in sys.argv:
                    raw = subprocess.check_output([m.exe, "measure", m.session])
                    Path("examples/reading.json").write_text(json.dumps(json.loads(raw), indent=2) + "\n")
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
