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
  if (event.key === 'Escape') scrollTo(0, 64)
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
    desk = point(desktop)
    origin = f"s{desk['shotId']}e{desk['element']}"
    target = f"s{ref['shotId']}e{ref['element']}"
    comparison = m.tool("compare", ref=origin, shotId=mobile["shotId"])
    assert comparison["status"] == "sameNode"
    assert comparison["after"]["ref"] == target
    assert comparison["after"]["dpr"] == 2
    assert comparison["after"]["data"]["headingLines"] == 1
    assert any(d["path"] == "/typography/font-size" and d["before"] == "64px"
               and d["after"] == "32px" for d in comparison["changes"])
    assert all(d["path"] != "/headingLines" for d in comparison["changes"])
    assert m.tool("compare", ref=target, shotId=desktop["shotId"])["after"]["ref"] == origin
    sheet = m.tool("compare", ref=origin, shotIds=[mobile["shotId"]])
    wide, narrow = sheet["rows"]
    assert narrow["ref"] == target and narrow["status"] == "sameNode"
    assert narrow["sourcePixels"] == [0,0,600,200] and narrow["panelPixels"] == [0,108,300,100]
    assert wide["panelPixels"] == [0,0,640,100] and not narrow["clipped"]
    assert int.from_bytes(sheet["png"][16:20], "big") == 640
    assert int.from_bytes(sheet["png"][20:24], "big") == 208
    for ids in [[], [desktop["shotId"]], [mobile["shotId"]]*2]:
        m.call("compare", ref=origin, shotIds=ids, expect_error=True)
    m.call("views", ref=origin, sizes=[[480,640]]*4, expect_error=True)
    trio = m.tool("views", ref=origin, sizes=[[768,900],[390,844]])
    assert [row["type"]["fontSize"] for row in trio["rows"]] == ["64px","64px","32px"]
    replay = m.tool("compare", ref=origin, shotIds=[v["shotId"] for v in trio["views"]])
    assert (trio["rows"],trio["png"]) == (replay["rows"],replay["png"])
    # Same inspection vocabulary, even if neither screenshot recorded labels.
    partial = m.tool("compare", ref=origin, shotId=mobile["shotId"],
                     fields=["contrast","accessibility","labels","headingLines","fontSize"])
    assert "labels" in partial["before"]["unavailable"]
    assert "labels" in partial["after"]["unavailable"]
    assert any(c["path"] == "/typography/font-size" for c in partial["changes"])
    assert all(not c["path"].startswith("/labels") for c in partial["changes"])
    unindexed = m.tool("screenshot", index=False)
    for args in [dict(ref=origin, shotId=desktop["shotId"]), dict(ref=origin, shotId=unindexed["shotId"]),
                 dict(ref=f"s{desktop['shotId']}e9999", shotId=mobile["shotId"]),
                 dict(ref=origin, shotId=mobile["shotId"], fields=["bogus"]),
                 dict(ref=origin, shotId=mobile["shotId"], source="live")]:
        m.call("compare", expect_error=True, **args)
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
    replay = m.tool("inspect", **ref, source="live", atShotViewport=True, fields=fields)
    assert replay["matchesShotViewport"] and replay["dpr"] == 2
    assert replay["data"]["geometry"]["width"] == 300
    assert m.tool("inspect", selector="h1", fields=fields)["viewport"] == desktop["viewport"]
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
    heading = pair[1]["responsive"]["headings"][0]
    assert m.tool("compare", **heading["compare"])["rows"][1]["ref"] == heading["afterRef"]
    assert (heading["before"]["fontSize"], heading["after"]["fontSize"]) == ("32px", "64px")
    assert pair[1]["responsive"]["beforeShotId"] == pair[0]["shotId"]
    color = m.tool("compare", ref=heading["ref"], shotId=pair[1]["shotId"], fields=["css:color"])
    assert color["changes"][0]["path"] == "/css/color"
    partial = m.tool("compare", ref=origin, shotId=pair[1]["shotId"], fields=["css:color"])
    assert partial["before"]["unavailable"] == ["css:color"] and partial["changes"] == []
    same = m.tool("screenshot", selector="h1", freezeCss=["color"])
    same_ref = point(same)
    m.tool("focus", key="ArrowRight")
    saved = m.tool("inspect", **same_ref, fields=["css:font-size", "css:color"])
    assert saved["data"]["css"] == {"font-size": "64px", "color": "rgb(34, 51, 68)"}
    changed = m.tool("inspect", **same_ref, source="live", fields=["css:font-size"])
    assert changed["matchesShotViewport"] and changed["data"]["css"]["font-size"] == "48px", changed
    edited = m.tool("screenshot")
    resize = m.tool("compare", ref=origin, shotId=edited["shotId"], fields=["css:font-size"])
    assert resize["after"]["data"]["css"]["font-size"] == "48px"
    m.tool("focus", key="ArrowLeft")
    clone = m.tool("screenshot")
    missing = m.tool("compare", ref=origin, shotId=clone["shotId"])
    assert missing["status"] == "notIndexed" and "changes" not in missing
    gaps = m.tool("compare", ref=origin, shotIds=[unindexed["shotId"],clone["shotId"],mobile["shotId"]])
    assert [r["status"] for r in gaps["rows"]] == ["source","unindexed","notIndexed","sameNode"]
    assert gaps["png"] == sheet["png"]
    m.tool("release", id=mobile["measurementId"])
    assert m.tool("compare", ref=origin, shotId=mobile["shotId"]) == comparison
    (output / "comparison.json").write_text(json.dumps(comparison, indent=2))
    m.call("inspect", expect_error=True, **same_ref, source="live", fields=fields)
    m.tool("focus", key="Escape")
    assert m.tool("inspect", selector="h1", fields=fields)["viewport"]["y"] == 64
    # The mobile reference is stale. Never fall back to the replacement node.
    m.call("inspect", expect_error=True, **ref, source="live", atShotViewport=True, fields=fields)
    restored = m.tool("inspect", selector="h1", fields=fields)
    assert restored["viewport"] == dict(desktop["viewport"],y=64) and restored["dpr"] == desktop["dpr"]
    assert m.tool("inspect", **ref, fields=fields)["data"] == frozen["data"]
    m.call("inspect", expect_error=True, **ref, source="typo", fields=fields)
    m.call("inspect", expect_error=True, selector="h1", source="snapshot", fields=fields)
    m.call("inspect", expect_error=True, **ref, fields=["typo"])
    m.call("screenshot", expect_error=True, index=False, freezeCss=["color"])
    m.call("views", expect_error=True, sizes=[[390, 844]], freezeCss=["css:color"])
    m.tool("release", id=mobile["shotId"])
    m.call("compare", ref=origin, shotId=mobile["shotId"], expect_error=True)
    m.call("compare", ref=target, shotId=desktop["shotId"], expect_error=True)
    m.call("inspect", expect_error=True, **ref, fields=fields)
    assert m.tool("read", id=frozen["inspectionId"]) == frozen
    print("Verified 390px snapshot at DPR 2, restored desktop, CSS, same-size edits, replacement and replay.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="diometra-frozen-") as directory:
        fixture = Path(directory) / "index.html"
        fixture.write_text(PAGE)
        with session(fixture.as_uri()):
            check()
