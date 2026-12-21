"""Run with a release build in disposable Chrome profiles. No network or AI."""
from pathlib import Path
import tempfile

from chrome_mcp import m, session


def batches(page):
    page.write_text("""<!doctype html><style>
          body {background:white;color:black}
          h1 {font: bold 24px sans-serif;color:#999}
          p {color:#888;font:16px sans-serif}
        </style>
        <h1>Heading</h1><p>Normal</p><nav aria-label="Same"></nav><nav aria-label="Same"></nav>
        <label for="q">Find <span style="clip-path:inset(50%);position:absolute">in site</span> now</label>
        <input id="q" aria-label="Find in site now"><label>Next<input></label>
        <button id="empty"></button>
        <div aria-hidden="true"><button role="tab" id="ignored">Hidden tab</button></div>
        <div style="height:1300px"></div><label>Below<input></label>
        <script>
        for (let i=0;i<80;i++) document.body.insertAdjacentHTML("beforeend","<h2>Section "+i+"</h2>")
        </script>""")
    with session(page.as_uri(), width=900, review="--review"):
        view, = m.tool("page_review")["views"]
        mid = view["measurementId"]
        live_ax=m.tool("inspect",selector="#ignored",fields=["geometry","accessibility"])["data"]
        r=live_ax["geometry"]
        hits=m.tool("locate",shotId=view["shotId"],x=r["x"]+2,y=r["y"]+2)
        ref=next(h["ref"] for h in hits["candidates"] if h["tag"]=="button")
        frozen=m.tool("inspect",ref=ref,fields=["accessibility"])["data"]["accessibility"]
        assert frozen == live_ax["accessibility"], (frozen, live_ax)
        assert frozen["domRole"]=="tab" and frozen["ignored"] and frozen["ignoredReasons"], frozen
        pres = view["presentation"]
        assert pres["lowestNormalTextContrast"]["ratio"] > pres["lowestCssContrast"]["ratio"]
        assert view["document"]["landmarkSample"]["repeatedRoleName"] == 1
        assert view["document"]["fieldBoxes"]["examples"][0]["visibleLabel"] == "Below"
        assert view["fields"]["items"][0]["segments"][1]["visibility"] == "clipped"
        assert view["fields"]["items"][0]["labelComparison"] == "mismatch"
        args = dict(measurementId=mid, instrument="document")
        names = ["headings", "landmarks", "unnamedControls", "breakpoints"]
        batch = m.tool("report", groups=names, **args)["groups"]
        assert set(batch) == set(names)
        for group in names:
            result = batch[group]
            single = m.tool("report", group=group, full=True, **args)
            assert result["total"] == single["total"]
            assert result["items"] == single["items"][:len(result["items"])]
        row = batch["unnamedControls"]["items"][0]
        assert row["selector"] and row["rect"]
        h = batch["headings"]
        assert m.tool("report", **h["next"])["items"][0]["name"] == "Section " + str(len(h["items"])-1)
        for groups in ([], ["headings", "headings"], ["invalid"], names*2):
            m.call("report", **args, groups=groups, expect_error=True)
        queries = [dict(x=12, y=40), dict(x=10, y=118)]
        items = m.tool("locate", shotId=view["shotId"], points=queries)["items"]
        for q, it in zip(queries, items):
            hits = m.tool("locate", shotId=view["shotId"], **q)["candidates"]
            assert q == it["point"] and len(hits) == it["total"]
            assert [i["ref"] for i in it["candidates"]] == [i["ref"] for i in hits[:3]]
        for points in ([], queries*7, [dict(x=-1, y=0)]):
            m.call("locate", shotId=view["shotId"], points=points, expect_error=True)
        live = m.tool("inspect", selector="input", limit=3, fields=["labels","accessibility"])
        assert [x["labels"]["comparison"]["text"] for x in live["data"]["items"]] == ["Find now","Next","Below"]
        refs = [x["ref"] for x in view["fields"]["items"]]
        live = m.tool("inspect", refs=refs, source="live", fields=["labels"])
        assert live["data"]["items"][1]["labels"]["comparison"]["text"] == "Next"
        m.call("inspect", selector="h2", limit=6, fields=["labels"], expect_error=True)



def isolation(page):
    page.write_text("""<!doctype html><h1>Review</h1>
        <button id="banner">Donation</button><button>Search</button>
        <script>
        addEventListener('resize',()=>{if(innerWidth<600)document.querySelector('#banner')?.remove()})
        addEventListener('keydown',()=>document.body.dataset.key='yes')
        </script>""")
    for isolate in (False, True):
        with session(page.as_uri(), width=900, review="--review=responsive-keyboard", isolate=isolate):
            result = m.tool("page_review")
            desktop = result["views"][0]
            assert result["restoration"] == "sample-changed", result["restoration"]
            keys = result["keyboard"]
            if isolate:
                assert keys["isolation"] == "separate-target", keys
                assert keys["stops"][0]["name"] == "Donation" and "ref" not in keys["stops"][0]
            else:
                assert keys["attempted"] == 0 and keys["reason"] == "sample-changed", keys
            m.call("inspect", selector="body[data-key]", fields=["geometry"], expect_error=True)
            data = m.tool("inspect", selector="button", fields=["accessibility"])
            assert data["data"]["accessibility"]["name"] == "Search"
            assert m.tool("read", id=desktop["shotId"])["png"]


def interactive(page):
    page.write_text("""<!doctype html><style>
        body{padding:24px}button,summary{padding:10px;margin:6px}
        #help:not(:hover)+span{display:none}#hint{position:absolute;left:96vw;width:150px}
        </style>
        <h1>Shipping</h1>
        <details><summary>Returns</summary>Within 30 days</details>
        <button command="show-modal" commandfor="dialog">Address</button>
        <dialog id="dialog"><button>Close</button><button>Cancel</button></dialog>
        <button aria-describedby="hint" id="help">Help</button><span id="hint" role="tooltip">Shipping</span>
        <button popovertarget="info">Time</button><aside popover id="info">At noon</aside>
        <form><button aria-expanded="false" aria-controls="hint">Submit</button></form>
        <button aria-expanded="false" aria-controls="hint" style="pointer-events:none">Covered</button>
        """)
    for mode in ("--review", "--review=responsive", "--review=interactive"):
        with session(page.as_uri(), width=900, review=mode):
            view = m.tool("page_review")["views"][0]
            args = dict(measurementId=view["measurementId"], instrument="document", group="components")
            items = m.tool("report", **args)["items"]
            ref = items[0]["ref"]
            if mode != "--review=interactive":
                m.call("exercise", ref=ref, action="click", expect_error=True)
                m.call("screenshot", fullPage=True, index=True, expect_error=True)
                if mode == "--review=responsive":
                    assert m.tool("screenshot", fullPage=True, index=False)["indexed"] is False
                continue
            for i in (4, 5):
                m.call("exercise", ref=items[i]["ref"], action="click", expect_error=True)
            for args in (dict(action="click", tabSteps=2), dict(action="hover"), dict(action="press")):
                m.call("exercise", ref=ref, expect_error=True, **args)
            hover=m.tool("exercise",ref=items[2]["ref"],action="hover")
            # Moving away dismisses the tooltip, but the summary has not moved.
            current=next(t["ref"] for t in hover["triggers"] if t["kind"]=="disclosure")
            result = m.tool("exercise", ref=current, action="click")
            assert result["observation"]["after"]["expanded"]
            assert not m.tool("inspect", ref=ref, fields=["component"])["data"]["component"]["expanded"]
            m.call("exercise", ref=ref, action="click", expect_error=True)
    for i, action in [(1, "click"), (2, "hover"), (3, "click")]:
        with session(page.as_uri(), width=900, review="--review=interactive"):
            view = m.tool("page_review")["views"][0]
            items = m.tool("report", measurementId=view["measurementId"], instrument="document", group="components")["items"]
            result = m.tool("exercise", ref=items[i]["ref"], action=action, **({"tabSteps":1} if i == 1 else {}))
            obs = result["observation"]
            panel = obs["after"]["panel"]
            assert obs["status"] == "sameNode" and panel["rendered"], obs
            if i == 1:
                assert panel["modal"] and panel["focusWithin"]
                stop = result["interaction"]["afterScreenshot"]["stops"][0]
                assert stop["insideModal"] and stop["documentFocused"]
            if i == 2:
                assert panel["outsideViewport"]


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "review.html"
        batches(page)
        isolation(page)
        interactive(page)
