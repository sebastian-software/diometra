"""Exercise the real stdio MCP server against an isolated Chrome for Testing tab."""
import json
from pathlib import Path
import tempfile

import bench_header as m
from chrome_mcp import session

# Unlike a public website this page has no external assets, clock or fonts to wait for.
PAGE = """<!doctype html><meta charset="utf-8">
<style>
body { margin: 0; min-height: 1200px }
h1 { margin: 0; width: 640px; height: 100px; font-size: 64px; color: #234; }
@media (max-width: 500px) { h1 { width: 300px; font-size: 32px; color: #abc } }
</style>
<h1>Review</h1>
<button>Next</button>
<script>
document.addEventListener('keydown', event => {
  const title = document.querySelector('h1')
  if (event.key === 'ArrowRight') title.style.fontSize = '48px'
  if (event.key === 'ArrowLeft') title.replaceWith(title.cloneNode(true))
})
</script>"""


def point(shot):
    hit = m.tool("locate", shotId=shot["shotId"], x=40, y=40)
    element = next(c["element"] for c in hit["candidates"] if c["tag"] == "h1")
    return dict(shotId=shot["shotId"], element=element)


def check():
    fields = ["geometry", "typography", "css:font-size"]
    desktop = m.tool("screenshot")
    assert desktop["viewport"]["width"] > 500
    mobile = m.tool("views", sizes=[[390, 844]], dpr=2)["views"][0]
    assert mobile["width"] == 780
    ref = point(mobile)
    frozen = m.tool("inspect", **ref, fields=fields)
    output = Path("target/review-test")
    output.mkdir(exist_ok=True)
    (output / "desktop.png").write_bytes(desktop["png"])
    (output / "mobile.png").write_bytes(m.tool("read", id=mobile["shotId"])["png"])
    (output / "snapshot.json").write_text(json.dumps(frozen, indent=2))
    assert frozen["data"]["geometry"]["width"] == 300, frozen
    assert frozen["data"]["typography"]["font-size"] == "32px"
    assert frozen["data"]["css"]["font-size"] == "32px"
    assert frozen["unavailable"] == []
    assert frozen["source"] == "snapshot" and frozen["viewport"] == mobile["viewport"]
    assert frozen["dpr"] == 2 and frozen["observedAtMs"] == mobile["observedAtMs"]

    live = m.tool("inspect", **ref, source="live", fields=fields)
    (output / "live.json").write_text(json.dumps(live, indent=2))
    assert live["data"]["geometry"]["width"] == 640
    assert live["data"]["typography"]["font-size"] == "64px"
    assert live["source"] == "live" and live["viewport"] == desktop["viewport"]
    assert live["matchesShotViewport"] is False
    assert live["shotViewport"] == mobile["viewport"] and live["shotDpr"] == 2
    diff = m.tool("diff", before=frozen["inspectionId"], after=live["inspectionId"])
    assert (diff["beforeSource"], diff["afterSource"]) == ("snapshot", "live")
    assert any(d["path"] == "/css/font-size" and d["before"] == "32px"
               and d["after"] == "64px" for d in diff["changes"])
    missing = m.tool("inspect", **ref, fields=["geometry", "fonts", "trace:font-size", "css:color"])
    assert missing["unavailable"] == ["fonts", "trace:font-size", "css:color"]
    assert set(missing["data"]) == {"geometry", "tag"}

    m.call("diff", expect_error=True, before=missing["inspectionId"], after=live["inspectionId"])
    initial = m.tool("inspect", **point(desktop), fields=fields)
    assert not m.tool("diff", before=initial["inspectionId"], after=live["inspectionId"])["changes"]
    pair = m.tool("views", sizes=[[390, 844], [900, 600]], freezeCss=["color"])["views"]
    for shot, color in zip(pair, ["rgb(170, 187, 204)", "rgb(34, 51, 68)"]):
        value = m.tool("inspect", **point(shot), source="snapshot", fields=["css:color"])
        assert value["data"]["css"]["color"] == color
    same = m.tool("screenshot", selector="h1", freezeCss=["color"])
    same_ref = point(same)
    m.tool("focus", key="ArrowRight")
    saved = m.tool("inspect", **same_ref, fields=["css:font-size", "css:color"])
    assert saved["data"]["css"] == {"font-size": "64px", "color": "rgb(34, 51, 68)"}
    changed = m.tool("inspect", **same_ref, source="live", fields=["css:font-size"])
    assert changed["matchesShotViewport"] and changed["data"]["css"]["font-size"] == "48px", changed
    m.tool("focus", key="ArrowLeft")
    m.call("inspect", expect_error=True, **same_ref, source="live", fields=fields)
    assert m.tool("inspect", **ref, fields=fields)["data"] == frozen["data"]
    m.call("inspect", expect_error=True, **ref, source="typo", fields=fields)
    m.call("inspect", expect_error=True, selector="h1", source="snapshot", fields=fields)
    m.call("inspect", expect_error=True, **ref, fields=["typo"])
    m.call("screenshot", expect_error=True, index=False, freezeCss=["color"])
    m.call("views", expect_error=True, sizes=[[390, 844]], freezeCss=["css:color"])
    m.tool("release", id=mobile["shotId"])
    m.call("inspect", expect_error=True, **ref, fields=fields)
    assert m.tool("read", id=frozen["inspectionId"]) == frozen
    print("Verified 390px snapshot at DPR 2, restored desktop, CSS, same-size edits, replacement and replay.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="diometra-frozen-") as directory:
        fixture = Path(directory) / "index.html"
        fixture.write_text(PAGE)
        with session(fixture.as_uri()):
            check()
