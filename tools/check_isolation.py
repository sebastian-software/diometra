"""Run with a release build in disposable Chrome profiles. No network or AI."""
from pathlib import Path
import tempfile

from chrome_mcp import m, session
from check_context import check as check_context
from check_batches import check as check_batches
from check_edges import check as check_edges
from check_queries import check as check_queries
from check_review_details import check as check_review_details


def families(page):
    page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        article {padding:8px} article h2 {margin:0;font:18px sans-serif}
        article.rare {padding:22px} .rare h2 {font-size:21px}
        @media(max-width:500px){article.rare{padding:8px}}
        x-card {display:block;padding:4px} x-card:last-of-type {padding:9px}
        </style>
        <h1>Catalog</h1><section></section><div style="height:1500px"></div><aside></aside>
        <script>
        for (let i=0;i<24;i++) {
          const card = document.createElement('article')
          card.className = i===23 ? "rare card" : "card"
          card.id = 'item-'+i
          card.innerHTML = '<h2>Title '+i+'</h2><p>Price</p>'
          document.querySelector(i<3 ? 'section' : 'aside').append(card)
        }
        document.querySelector('aside').insertAdjacentHTML('beforeend',
          '<article class="card rare" hidden><h2>Hidden</h2><p>Hidden</p></article>'+
          '<article class="card rare" aria-expanded="true"><h2>Open</h2><p>Price</p></article>'+
          '<article class="card rare"><p>Different structure</p></article>')
        const table=document.createElement("table")
        table.innerHTML="<tr><td></td><td class='meta'>Date</td></tr>".repeat(4)+
          "<tr><td></td><td class='pagination' style='font-size:30px'>More</td></tr>"
        document.body.append(table)
        for(let i=0;i<4;i++){
          const host=document.createElement('x-card')
          host.attachShadow({mode:'open'}).innerHTML='<slot></slot>'
          host.innerHTML='<button>Button '+i+'</button>'
          document.body.append(host)
        }
        </script>""")
    with session(page.as_uri(),width=1000,review="--review=responsive"):
        desktop,mobile=m.tool("page_review")["views"]
        for view in (desktop,mobile):
            args=dict(instrument="document",measurementId=view["measurementId"])
            inventory=m.tool("report",group="componentFamilies",**args)
            assert not inventory["limited"] and inventory["scope"]=="composed-document"
            assert next(i for i in inventory["items"] if i["tag"]=="tr")["instances"]==4
            cards=next(i for i in inventory["items"] if i["class"]=="card")
            assert cards["instances"]==24 and cards["parents"]==2 and cards["indexed"]==3, cards
            assert cards["children"]==["h2","p"]
            rows=m.tool("report",group="componentOutliers",**args)
            assert len(rows["items"])==view["repeated"]["outliers"]
            assert any(r["tag"]=="x-card" and r["property"]=="padding" for r in rows["items"]), rows
            odd={r["property"]:r for r in rows["items"] if r["family"]==cards["family"]}
            expected={"padding","font-size"} if view==desktop else {"font-size"}
            assert set(odd)==expected, rows
            h=odd["font-size"]
            assert h["peerCount"]==23 and h["value"]=="21px" and h["peerValue"]=="18px"
            assert h["rootRow"]!=h["row"] and "ref" not in h and "peerRef" in h
            assert m.tool("inspect",ref=h["peerRef"],fields=["typography"])["data"]["typography"]["font-size"]=="18px"
            shot=m.tool("crop",**h["recapture"])
            assert shot["documentRect"][1]>1400
            assert m.tool("report",group="componentOutliers",**args)==rows
            m.tool("release",id=view["shotId"])
            again=m.tool("report",group="componentOutliers",**args)["items"]
            assert all("peerRef" not in i and "recapture" not in i and "peerRecapture" not in i for i in again)


def outliers(page):
    page.write_text("""<!doctype html><meta charset="utf-8"><style>
        body {margin:0;font:16px sans-serif}
        .scroll {overflow-x:auto;width:120px}
        .wide {width:1800px;height:20px}
        .fixed {position:fixed;left:0;top:0;width:1500px;height:1px}
        article {padding:8px}
        .odd {padding:12px;font-size:20px}
        @media(min-width:700px){main{min-width:50rem}}
        </style>
        <h1>Overview</h1>
        <div class="scroll"><div class="wide"></div></div><div class="fixed"></div>
        <main><div><div>Inherited width</div></div></main>
        <section><article aria-label="A">A</article><article class="odd" aria-label="B">B</article>
        <article aria-label="C">C</article><article aria-label="D">D</article></section>
        <section><article>E</article><article>F</article><article>G</article></section>""")
    with session(page.as_uri(), width=900, review="--review=responsive"):
        desktop, mobile = m.tool("page_review")["views"]
        args = dict(measurementId=desktop["measurementId"],instrument="document",group="styleOutliers")
        group = m.tool("report", **args)
        assert group["scope"] == "indexed-siblings"
        changed = {it["property"]:it for it in group["items"]}
        assert set(changed) == {"font-size","padding"}, group
        size = changed["font-size"]
        assert size["peerCount"] == 3 and size["value"] == "20px" and size["peerValue"] == "16px"
        assert size["name"] == "B" and size["peerName"] in ("A", "C", "D"), size
        assert size["role"] == size["peerRole"] == "article"
        refs = [size["ref"], size["peerRef"]]
        items = m.tool("inspect",refs=refs,fields=["typography"])["data"]["items"]
        assert [i["typography"]["font-size"] for i in items] == ["20px","16px"]
        before, after = m.tool("boundary", **desktop["breakpoints"]["capture"])["views"]
        assert before["overflowXPx"] == 0 and "overflowX" not in before
        scan = after["overflowX"]
        assert after["overflowXPx"] == 100 and scan["matchesEdge"] and scan["side"] == "right", scan
        assert scan["excluded"] >= 2 and scan["candidates"] == 1, scan
        item, = scan["items"]
        assert item["tag"] == "main" and item["minWidth"] == "800px" and item["excess"] == 100, item
        assert item["declarations"]["min-width"]["value"] == "50rem", item
        assert m.tool("inspect",ref=item["ref"],fields=["geometry"])["data"]["geometry"]["width"] == 800
        assert m.tool("read",id=after["shotId"])["overflowX"] == scan
        assert m.tool("report",**args) == group
        m.tool("release",id=desktop["shotId"])
        assert "ref" not in m.tool("report",**args)["items"][0]

    page.write_text("""<!doctype html><style>body{margin:0}html{scrollbar-gutter:stable}x-list{display:block}</style><h1>Shadow</h1>
        <div style="height:1300px"></div><x-list></x-list><script>
        document.querySelector("x-list").attachShadow({mode:"open"}).innerHTML =
          '<div style="width:955px;height:10px"></div>'
        </script>""")
    with session(page.as_uri(),width=900,review="--review"):
        view, = m.tool("page_review")["views"]
        scan = view["overflowX"]
        # Classic scrollbars reduce clientWidth. Overlay scrollbars do not.
        assert 0 < scan["clientWidth"] <= view["viewport"]["width"]
        expected = 955 - scan["clientWidth"]
        assert scan["matchesEdge"] and view["overflowXPx"] == expected, scan
        assert scan["items"][0]["excess"] == expected, scan
        assert scan["items"][0]["rect"]["y"] > 1000 and "ref" not in scan["items"][0]


    page.write_text("""<!doctype html><html dir="rtl"><style>
        body {margin:0} main {width:940px} main div {width:960px}
        </style><main><h1>RTL</h1><div>Wider child</div></main></html>""")
    with session(page.as_uri(), width=900, review="--review"):
        view, = m.tool("page_review")["views"]
        scan = view["overflowX"]
        assert scan["side"] == "left" and scan["matchesEdge"], scan
        assert [(i["tag"],i["excess"]) for i in scan["items"]] == [("div",60),("main",40)], scan


def patterns(page):
    page.write_text("""<!doctype html><style>
        body {height:2400px}
        @media(min-width:300px) and (max-width:726px){
          h1 {display:block;width:180px} main {padding:8px} }
        @media(min-width:510px){h1{color:teal}}
        @media(min-width:727px){h1{width:430px}}
        .box {position:relative;display:inline-block;width:25px;height:25px}
        .box > * {position:absolute;inset:0;width:25px;height:25px;margin:0}
        </style>
        <main><h1>Search</h1>
        <a id="a" href="#a"><i class="icon arrow"></i></a>
        <a id="b" href="#b"><i class="arrow icon"></i></a>
        <a href="#c"><i class="other"></i></a>
        <input>
        <span class="box"><input id="check" type="checkbox"><label for="check"><b>X</b></label></span>
        <span class="box"><button>Go</button><i></i></span>
        <span class="box"><button style="clip-path:inset(48%)">More</button></span>
        </main>""")
    with session(page.as_uri(), width=900, review="--review=responsive"):
        desktop, mobile = m.tool("page_review")["views"]
        args = dict(measurementId=desktop["measurementId"], instrument="document")
        bp = desktop["breakpoints"]
        assert bp["suggested"] == bp["capture"]["at"] == 727, bp
        assert bp["signals"]["layoutRules"] == 3, bp
        report = m.tool("report", group="breakpoints", **args)
        assert not report["cssCoverage"]["limited"] and report["suggested"] == 727
        assert [x["at"] for x in report["items"]] == [300,510,727]
        groups = m.tool("report", group="patterns", **args)
        assert groups["sampled"] == 4 and [x["count"] for x in groups["items"]] == [2,1,1], groups
        assert groups["items"][0]["offsets"] == [0,1]
        assert desktop["document"]["unnamedExamples"][-1]["tag"] == "input"
        coverage = desktop["layout"]["targetsCoverage"]
        assert coverage["hitMismatchExamples"][0]["hitRelations"] == {"associated-label":5}, coverage
        missed = m.tool("report",measurementId=args["measurementId"],instrument="targets",group="hitMismatch")
        relations = [item["facts"]["hitRelations"] for item in missed["items"]]
        assert {"other-branch":5} in relations and {"ancestor":4} in relations, relations
        heading = m.tool("report",group="headings",instrument="document",
                         measurementId=mobile["measurementId"])["items"][0]["ref"]
        def current():
            return m.tool("inspect",selector="h1",fields=["geometry"])
        original = current()
        live = dict(source="live", fields=["geometry"])
        assert not m.tool("inspect",ref=heading,**live)["matchesShotViewport"]
        live["atShotViewport"] = True
        one = m.tool("inspect",ref=heading,**live)
        many = m.tool("inspect",refs=[heading],**live)
        assert one["matchesShotViewport"] and many["matchesShotViewport"]
        assert one["data"]["geometry"]["width"] == many["data"]["items"][0]["geometry"]["width"] == 180
        assert current()["viewport"] == original["viewport"]
        assert current()["data"]["geometry"]["width"] == 430
        m.call("inspect",selector="h1",expect_error=True,**live)
        m.call("inspect",ref=heading,fields=["geometry"],atShotViewport=True,expect_error=True)
        assert m.tool("report",group="patterns",**args) == groups
    with session(page.as_uri(),width=900,review="--review"):
        view, = m.tool("page_review")["views"]
        ref = view["document"]["unnamedExamples"][-1]["ref"]
        m.call("inspect",ref=ref,expect_error=True,**live)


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
    check_context()
    check_batches()
    check_edges()
    check_queries()
    check_review_details()
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "review.html"
        families(page)
        outliers(page)
        patterns(page)
        batches(page)
        isolation(page)
        interactive(page)
