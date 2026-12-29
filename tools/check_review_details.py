"""Exercise the review probes in disposable local pages, including one opt-in dismissal."""
import base64
from pathlib import Path
import tempfile
from unittest.mock import patch

from chrome_mcp import m, session


def widths(page):
    page.write_text("""<!doctype html><style>
    body{margin:8px} main{position:relative;height:100px}
    @media(min-width:751px){main{min-width:796px}}
    a{position:absolute;right:6px;width:32px}
    </style><h1>Home</h1><main><a href="#login">login</a></main>""")
    with session(page.as_uri(), width=1200, review="--review=responsive"):
        desktop, _ = m.tool("page_review")["views"]
        pair = m.tool("boundary", **desktop["breakpoints"]["capture"])
        assert [v["overflowXPx"] for v in pair["views"]] == [0, 53]
        summary = pair["visualSummary"]
        assert summary["reason"] == "horizontal-clipping" and summary["sameNode"]
        assert [r["shotId"] for r in summary["rows"]] == [v["shotId"] for v in pair["views"]]
        assert [r["type"]["tag"] for r in summary["rows"]] == ["main", "main"]
        assert m.tool("compare", ref=summary["rows"][0]["ref"],
                      shotIds=[summary["rows"][1]["shotId"]])["png"] == pair["png"]
        ref = at(pair["views"][0]["shotId"], 712, 85, "a")
        tracked = m.tool("boundary", **desktop["breakpoints"]["capture"], ref=ref, maxPairs=1)
        assert [v["target"]["bounds"] for v in tracked["views"]] == ["inside","outside"], tracked
        assert tracked["views"][0]["target"]["hits"] > 0 and tracked["views"][1]["target"]["hits"] == 0
        assert not tracked.get("additionalPairs")
        result = pair["clearance"]
        assert result["overflowClearsAtPx"] == 804, result
        assert result["controlsVisibleAtPx"] == 798, result
        assert {797, 798, 803, 804} <= {p[0] for p in result["samples"]}
        assert result["controlsIntersectAtPx"] == 767, result
        assert len(result["samples"]) <= 26
        assert m.tool("inspect", selector="main", fields=["geometry"])["viewport"]["width"] == 1200


def text(page):
    page.write_text("""<!doctype html><meta charset="utf-8"><style>
    html{font:16px/1.5 monospace;background:white}
    a{color:#888} aside{float:right;width:50%;height:100px}
    #below{position:absolute;top:2000px;color:#aaa}
    </style><h1>Help</h1><a href="#">Visible</a><button></button>
    <aside>Note</aside><p>First <em>words</em> """ + "one two three four five\n" * 22 + """</p>
    <pre>""" + "X" * 250 + """</pre><a id="below" href="#">Beyond the fold</a>""")
    with session(page.as_uri(), width=1280, review="--review=responsive"):
        desktop, mobile = m.tool("page_review")["views"]
        for v in (desktop, mobile):
            sample = v["presentation"]["lowestCssContrast"]
            assert sample["text"] == "Beyond the fold" and not sample["inViewport"], sample
            assert sample["fg"] == [170]*3 and sample["bg"] == [255]*3
            assert sample["rect"][1] >= 2000 and "ref" not in sample and "row" in sample
            args = dict(measurementId=v["measurementId"],row=sample["row"],source="live",fields=["pixelContrast"])
            assert m.tool("inspect",validateOnly=True, **args)["valid"]
            captured = m.tool("inspect",**args)
            assert captured["viewportRestored"] and captured["recaptured"] and captured["shotId"] != v["shotId"]
            assert captured["contextOf"]["row"] == sample["row"]
            assert captured["data"]["pixelContrast"]["fragments"][0]["text"] == "Beyond the fold"
            frozen = m.tool("inspect",ref=captured["ref"],fields=["pixelContrast"])
            assert captured["data"] == frozen["data"]
            detail = m.tool("crop",shotId=v["shotId"],liveRow=sample["row"],padding=55)
            assert detail["documentRect"][3] <= detail["clip"]["height"] <= detail["documentRect"][3]+112
            assert detail["ref"] and detail["marker"] == 1
            unnamed, = v["document"]["unnamedExamples"]
            assert unnamed["inViewport"] and unnamed["rect"][2] > 0 and unnamed["ref"]
            query = dict(instrument="document", group="prose", measurementId=v["measurementId"])
            row, = m.tool("report", **query)["items"]
            assert row["ref"] == v["prose"]["longest"]["ref"]
            assert min(row["characters"][:-1]) > 5, row
            assert len(row["widthsPx"]) == len(row["characters"])
            assert m.tool("report", **query)["items"] == [row]
        assert desktop["prose"]["longest"]["chars"] > 85
        assert mobile["prose"]["shortest"]["chars"] < 35


def states(page):
    page.write_text("""<!doctype html><h1>Results</h1>
    <div style="height:500px"><button type="button" id="reject"
    onclick="this.parentNode.remove()">Reject additional cookies</button>
    <button type="button">Other</button></div>
    <a href="#main">Skip</a>""" + '<a href="#">Nav</a>' * 5 + """
    <main id="main"><label>Search<input id="search"></label>""" +
                    '<article style="height:100px">Result</article>' * 10 + '</main>')
    args = dict(fieldSelector="#search", resultSelector="article", tabSteps=12)
    with session(page.as_uri(), review="--review=keyboard", isolate=True):
        m.call("page_review", tabSteps=33, expect_error=True)
        keys = m.tool("page_review", tabSteps=12, untilMain=True)["keyboard"]
        assert keys["isolation"] == "separate-target" and keys["stop"] == "main", keys
        assert keys["attempted"] == 9
    with patch.dict("os.environ", DIOMETRA_DISMISS_SELECTOR="#reject"):
        with session(page.as_uri(), review="--review"):
            m.call("state_review", ref="s1e1", expect_error=True, **args)
            m.call("page_review", tabSteps=12, untilMain=True, expect_error=True)
        with session(page.as_uri(), review="--review=interactive"):
            view, = m.tool("page_review")["views"]
            def button(which):
                r = m.tool("inspect", selector=which, fields=["geometry"])["data"]["geometry"]
                hits = m.tool("locate", shotId=view["shotId"], x=r["x"]+4, y=r["y"]+4)
                return next(i["ref"] for i in hits["candidates"] if i["tag"] == "button")
            ref = button("#reject")
            m.call("state_review", ref=button("button:last-child"), expect_error=True, **args)
            m.call("state_review", ref=ref, expect_error=True, **dict(args, tabSteps=33))
            result = m.tool("state_review", ref=ref, **args)
            before, after = result["before"], result["after"]
            assert before["fieldY"] > after["fieldY"]
            assert before["visibleResults"] < after["visibleResults"]
            assert m.tool("read", id=before["shotId"])["png"] != m.tool("read", id=after["shotId"])["png"]
            keys = result["keyboard"]
            assert keys["stop"] == "main" and keys["attempted"] == 7, keys
            assert keys["stops"][0]["name"] == "Skip"
            assert keys["stops"][-1]["name"] == "Search" and keys["stops"][-1]["focusVisible"]
            m.call("state_review", ref=ref, expect_error=True, **args)


def missing_focus(page):
    page.write_text("""<!doctype html><h1>Help</h1>
        <a href="#a" id="a">First</a>
        <button onfocus="document.querySelector('#a').remove();this.remove()">Second</button>
        <main><button>Third</button></main>""")
    with session(page.as_uri(), review="--review=keyboard"):
        keys = m.tool("page_review", tabSteps=5, untilMain=True)["keyboard"]
        assert keys["stop"] == "focus-unobserved" and keys["attempted"] == 2, keys
        assert keys["lastSample"]["documentFocused"] and keys["lastSample"]["previousNodeDetached"]
        assert keys["lastSample"]["activeElement"]["tag"] == "body"


def field_comparison(page):
    page.write_text("""<!doctype html><style>
    html{background:white}label,input{display:block;color:#222}
    .narrow{display:none}
    @media(max-width:600px){
      .wide{display:none}.narrow{display:inline}input{color:#777}
    }</style><h1>Review</h1>
    <label for="q"><span class="wide">Search library</span><span class="narrow">Find</span></label>
    <input id="q" value="sensitive">""")
    with session(page.as_uri(), width=1200, review="--review=responsive"):
        desktop, mobile = m.tool("page_review")["views"]
        ref = desktop["fields"]["items"][0]["ref"]
        query = dict(ref=ref, shotId=mobile["shotId"],
                     fields=["labels", "accessibility", "contrast", "typography"])
        result = m.tool("compare", **query)
        assert result["status"] == "sameNode"
        assert result["after"]["ref"] == mobile["fields"]["items"][0]["ref"]
        assert result["before"]["data"]["labels"]["accessible"]["name"] == "Search library", result
        assert result["after"]["data"]["labels"]["accessible"]["name"] == "Find", result
        paths = {change["path"] for change in result["changes"]}
        assert {"/labels/accessible/name", "/accessibility/name", "/contrast/ratio"} <= paths, result
        assert "sensitive" not in str(result)
        live = m.tool("inspect", selector="label", fields=["labels"])
        control = live["data"]["labels"]["associatedControl"]
        assert control["selector"] == "#q" and control["hasBox"]
        assert m.tool("compare", **query) == result
        batch = m.tool("compare", refs=[ref], shotId=mobile["shotId"], fields=query["fields"])
        assert {item["path"] for item in batch["items"][0]["changes"]} == paths


def at(shot, x, y, tag):
    hit = m.tool("locate", shotId=shot, x=x, y=y)
    el = next(c["element"] for c in hit["candidates"] if c["tag"] == tag)
    return f"s{shot}e{el}"


def pixels(page):
    page.write_text("""<!doctype html><style>
    html{background:#f8f9fa} body{margin:0}
    h1,aside{position:absolute;left:100px;top:80px;width:200px;height:60px;margin:0}
    aside{background:#ddf} h1{font:bold 36px/60px sans-serif;color:#36c}
    span{display:block;width:120px;height:30px}
    @media(prefers-color-scheme:dark){aside{background:#222}}
    @media(prefers-reduced-motion:reduce){h1{width:240px}}
    button{position:absolute;top:200px;left:100px;background:#ddf;color:black;font:bold 24px sans-serif}
    b{color:#36c}
    </style><aside></aside><h1>Review</h1><span></span><button>[<b>show</b>]</button>""")
    with session(page.as_uri(), width=1200):
        # The host may prefer reduced motion, which already widens this h1.
        def live_width():
            return m.tool("inspect", selector="h1", fields=["geometry"])["data"]["geometry"]["width"]
        original = live_width()
        baseline = {"colorScheme":"light","reducedMotion":"no-preference"}
        first = m.tool("overview", annotate=True, media=baseline)
        assert first["media"]["observed"] == baseline and first["media"]["restored"], first["media"]
        assert live_width() == original
        sid = first["shotId"]
        ref = at(sid,130,100,"h1")
        empty = at(sid,10,10,"span")
        button = at(sid,110,210,"button")
        mixed = m.tool("inspect", ref=button, includeChildren=True, fields=["pixelContrast","control"])["data"]
        assert mixed["pixelContrast"]["scope"] == "own-color-only" and mixed["control"]["tabIndex"] == 0
        child, = mixed["pixelContrast"]["inspectSeparately"]
        blue = m.tool("inspect", ref=child, fields=["pixelContrast"])["data"]["pixelContrast"]
        assert [x["text"] for x in mixed["pixelContrast"]["fragments"]] == ["[","]"]
        assert mixed["pixelContrast"]["textEvidence"] == "symbols-only" and mixed["pixelContrast"]["warning"]
        assert "ratio" not in mixed["pixelContrast"] and "cssRatio" not in mixed["pixelContrast"]
        assert blue["textEvidence"] == "text"
        assert mixed["pixelContrast"]["children"] == [dict(ref=child,pixelContrast=blue)]
        assert blue["fragments"][0]["text"] == "show"
        assert m.tool("inspect",refs=[button],includeChildren=True,fields=["pixelContrast"])["data"]["items"][0]["pixelContrast"] == mixed["pixelContrast"]
        m.call("inspect",ref=button,includeChildren=True,fields=["geometry"],expect_error=True)
        assert blue["foreground"] == [51,102,204] and 4.04 < blue["ratio"] < 4.07, blue
        fields = ["contrast","pixelContrast","geometry"]
        data = m.tool("inspect", refs=[ref,empty], fields=fields)["data"]["items"]
        sample = data[0]["pixelContrast"]
        assert sample["status"] == "pixel-estimate" and sample["backgroundDiffers"], sample
        assert sample["background"] == [221,221,255] and 4.04 < sample["ratio"] < 4.07, sample
        assert 5.08 < sample["cssRatio"] < 5.1 and data[1]["pixelContrast"]["status"] == "unknown"
        padded = m.tool("crop", ref=ref, padding=60)["sourcePixels"]
        assert padded == dict(x=40,y=20,width=320,height=180), (padded, data[0]["geometry"], first["dpr"])
        clean = m.tool("crop", ref=ref, padding=0)
        assert "marker" not in clean and clean["sourcePixels"] == dict(x=100,y=80,width=200,height=60)
        m.call("crop", ref=ref, padding=513, expect_error=True)
        m.call("inspect", ref=ref, fields=fields, source="live", expect_error=True)
        m.call("overview", media={"colorScheme":"blue"}, expect_error=True)
        m.call("overview", media={"colorScheme":"dark"}, tabSteps=1, expect_error=True)
        prefs = {"colorScheme":"dark","reducedMotion":"reduce"}
        second = m.tool("overview", media=prefs)
        assert second["media"]["observed"] == prefs and second["media"]["restored"]
        pair = m.tool("compare", ref=ref, shotId=second["shotId"], fields=fields)
        assert pair["after"]["data"]["pixelContrast"]["background"] == [34]*3, pair
        assert pair["after"]["data"]["geometry"]["width"] == 240
        assert m.tool("inspect", ref=ref, fields=fields)["data"]["pixelContrast"] == sample
        assert live_width() == original
        assert "headings" in m.tool("report",measurementId=first["measurementId"],groups=["headings"])["groups"]


def focus_effects(page):
    page.write_text("""<!doctype html><style>
    body { background: blue }
    body:has(button:focus) { background: red }
    </style><h1>Test</h1>
    <button aria-controls="panel" aria-expanded="false"
      onfocus="this.setAttribute('aria-expanded','true'); document.querySelector('#panel').hidden=false">Menu</button>
    <div role="menu" id="panel" hidden style="height:80px"></div>
    <main><button onfocus="document.querySelector('aside').hidden=false">Second</button></main>
    <aside hidden style="position:fixed;inset:0;background:white"></aside>""")
    with session(page.as_uri()):
        path = m.tool("tab_order", steps=2, captureOnEffect=True, size=[390,844])
        assert path["viewport"]["width"] == 390 and path["viewportRestored"]
        assert path["visualSummary"]["columns"] == ["before", "after"]
        assert [r["step"] for r in path["visualSummary"]["rows"]] == [1, 2]
        assert int.from_bytes(path["png"][16:20], "big") == 786
        assert int.from_bytes(path["png"][20:24], "big") == 430
        assert [img["effectStep"] for img in path["images"]] == [1,2], path
        images = [m.tool("read", id=img["shotId"]) for img in path["images"]]
        assert all(img["width"] == 390 and not img["indexed"] for img in images)
        assert images[0]["png"] != images[1]["png"]
        assert m.tool("inspect",selector="h1",fields=["geometry"])["viewport"]["width"] == 1440
        first, second = [step["effects"] for step in path["steps"][1:]]
        assert any(c.get("expanded")==["false","true"] for c in first["changes"]), first
        assert any(c.get("rendered")==[False,True] for c in first["changes"]), first
        assert any(c.get("deltaXYWH")==[0,80,0,0] for c in first["changes"]), first
        assert first["hitTest"]["hits"] == 5
        assert second["hitTest"]["tested"] == 5 and second["hitTest"]["hits"] == 0
        assert "aside" in second["hitTest"]["other"][0]
    with session(page.as_uri(), isolate=True):
        keys = m.tool("overview", size=[390,844], tabSteps=2)["keyboard"]
        assert keys["isolation"] == "separate-target" and keys["attempted"] == 2, keys
        assert keys["viewport"]["width"] == 390 and keys["viewportRestored"], keys
        assert keys["effects"][0]["changes"] >= 3, keys
    with session(page.as_uri(), review="--review=keyboard", isolate=True):
        keys = m.tool("page_review",tabSteps=2)["keyboard"]
        assert keys["effects"][0]["changes"] >= 3 and keys["effects"][1]["hits"] == 0, keys

    # Decode the returned PNG in Chrome. The first after must also be the
    # second before, even though the second focus is lower on the screen.
    sheet = base64.b64encode(path["png"]).decode()
    page.write_text("""<!doctype html><canvas width="786" height="430"></canvas>
    <script>
    const img = new Image()
    img.onload = () => {
      const ctx = document.querySelector('canvas').getContext('2d')
      ctx.drawImage(img, 0, 0)
      const pixel = (x,y) => String(ctx.getImageData(x,y,1,1).data.slice(0,3))
      const colors = [pixel(360,120),pixel(756,120),pixel(360,338),pixel(756,338)]
      document.body.id = colors.join('-')
    }
    img.src='data:image/png;base64,""" + sheet + """'</script>""")
    with session(page.as_uri(), ready="body[id]"):
        identity = m.tool("inspect", selector="body", fields=["identity"])["data"]["identity"]
        assert identity["id"] == "0,0,255-255,0,0-255,0,0-255,255,255", identity

    page.write_text("""<!doctype html><h1>Test</h1>
    <button style="position:fixed;left:-200px;top:15px">Outside</button>""")
    with session(page.as_uri()):
        path = m.tool("tab_order", steps=1, captureOnEffect=True)
        assert path["offscreenSteps"] == [1], path
        assert path["visualSummary"]["rows"][0]["offscreen"]
        assert path["visualSummary"]["rows"][0]["sourcePixels"][0] == 0


def replacement_context(page):
    # Exercise the real tracker between observations without relying on a
    # timer racing the browser's accessibility query or screenshot.
    root = Path(__file__).resolve().parents[1]
    tracker = (root / "cli/src/browser/tab_order.js").read_text()
    path = (root / "probes/path.js").read_text()
    page.write_text("""<!doctype html><body><button>Start</button><form id="search"><input id="query"></form>
    <script>
    document.querySelector("button").onfocus = () => {
    const tracker = """ + tracker + "(" + path + """)
    const field = document.querySelector("input")
    field.focus()
    const original = tracker.sample()
    const form = field.form
    const next = form.cloneNode(true)
    const control = next.querySelector("input")
    control.removeAttribute("id")
    form.after(next)
    control.focus()
    const visible = tracker.replacement(original.node)
    form.remove()
    next.id = "unrelated"
    const unrelated = tracker.replacement(original.node)
    next.id = "search"
    const matched = tracker.replacement(original.node)
    const distinct = matched.node !== original.node && !tracker.prepare(original.node)
    document.body.id = [visible.reason,unrelated.reason,matched.basis,distinct].join('/')
    }
    </script>""")
    with session(page.as_uri(), ready="button"):
        m.tool("tab_order", steps=1)
        identity = m.tool("inspect", selector="body", fields=["identity"])["data"]["identity"]
        assert identity["id"] == "previous-still-rendered/form-changed/form-id/true", identity


def fragment_ranges(page):
    page.write_text("""<!doctype html><style>
    body{margin:0;font:20px/24px monospace;color:#333;background:white}
    h1{margin:0;width:8ch;font:inherit}
    #masked{-webkit-text-security:disc}
    </style><h1>alpha bravo</h1>
    <div contenteditable>private-edit</div><div id="masked">private-mask</div>""")
    with session(page.as_uri()):
        shot = m.tool("screenshot")["shotId"]
        refs = [at(shot, 8, 8, "h1"), at(shot, 8, 56, "div"), at(shot, 8, 80, "div")]
        rows = m.tool("inspect", refs=refs, fields=["pixelContrast"])["data"]["items"]
        fragment, = rows[0]["pixelContrast"]["fragments"]
        assert fragment["text"] == "alpha bravo" and len(fragment["sourcePixels"]) == 2, rows
        assert all(row["pixelContrast"]["basis"] == "element-box" for row in rows[1:])
        assert all(row["pixelContrast"]["textEvidence"] == "unattributed" for row in rows[1:])
        assert "private-" not in str(rows)


def live_batch(page):
    page.write_text("""<!doctype html><style>body{margin:0}button,h1{display:block;width:100px;height:40px;margin:0}</style>
    <h1>Test</h1><button id="a" onfocus="document.getElementById('b').remove()">A</button>
    <button id="b">B</button><button id="c" value="sensitive" data-token="secret">C</button>""")
    with session(page.as_uri()):
        sid = m.tool("screenshot")["shotId"]
        refs = [at(sid, 12, y, "button") for y in (50,90,130)]
        query = dict(refs=refs, source="live", fields=["dom","identity","attributes","accessibility","labels"])
        assert m.tool("inspect", validateOnly=True, **query)["valid"]
        assert m.tool("inspect", validateOnly=True, shotId=sid, **query)["valid"]
        assert not m.tool("inspect", validateOnly=True, shotId=sid+1, **query)["valid"]
        assert not m.tool("inspect", validateOnly=True, selector="button", limit=0, fields=["dom"])["valid"]
        m.call("inspect", selector="button", fields=["dom"], expect_error=True)
        assert len(m.tool("inspect", selector="button", limit=3, fields=["dom"])["data"]["items"]) == 3
        assert not m.tool("inspect", validateOnly=True, ref=refs[0], fields=["bogus"])["valid"]
        m.tool("tab_order", steps=1)
        result = m.tool("inspect", **query)
        rows = result["data"]["items"]
        assert result["data"]["failed"] == 1 and result["data"]["measured"] == 2, result
        assert [row["ref"] for row in rows] == refs
        assert rows[1]["error"] == "detached" and rows[1]["unavailable"] == query["fields"]
        assert rows[0]["accessibility"]["name"] == "A" and rows[2]["identity"]["id"] == "c"
        assert "sensitive" not in str(rows) and "secret" not in str(rows)
        assert m.tool("inspect", ref=refs[1], fields=["identity"])["data"]["identity"]["id"] == "b"
        new = at(m.tool("screenshot")["shotId"], 12, 50, "button")
        check = m.tool("inspect", refs=[refs[0],new], fields=["geometry"], validateOnly=True)
        assert not check["valid"] and new in check["error"] and refs[0] in check["error"]


def origins(page):
    page.write_text("""<!doctype html><h1>Test</h1><button id="first">A</button>
    <button id="second">B</button><button id="third">C</button>""")
    with session(page.as_uri()):
        wide = m.tool("tab_order", steps=2, start="document", annotate=True)
        assert wide["attempted"]==2 and wide["stop"]=="limit" and wide["images"]
        narrow = m.tool("tab_order", steps=1, size=[390,844])
        assert wide["start"] == narrow["start"] == "document"
        assert "node" not in narrow["steps"][0] and narrow["attempted"] == 1
        assert narrow["steps"][1]["selector"] == wide["steps"][1]["selector"]
        resumed = m.tool("tab_order", steps=1, size=[390,844], start="current")
        assert resumed["steps"][1]["selector"] == wide["steps"][2]["selector"]
        args = dict(pathId=narrow["pathId"], step=1, fields=["identity","geometry","control","visibility","accessibility"])
        frozen = m.tool("inspect", **args)
        assert frozen["view"][2]==390 and frozen["data"]["identity"]["id"]=="first"
        assert frozen["data"]["control"]["focused"] and frozen["data"]["accessibility"]["name"]=="A"
        assert not m.tool("inspect", selector="#first",fields=["control"])["data"]["control"]["focused"]
        assert not m.tool("inspect", **dict(args,step=0),validateOnly=True)["valid"]
        assert not m.tool("inspect", **args,source="live",validateOnly=True)["valid"]
        assert "_focus" not in str(m.tool("read", id=narrow["pathId"]))
        m.call("tab_order", steps=1, start="invalid", expect_error=True)
    page.write_text("""<!doctype html><dialog><h1>Test</h1><button>Close</button></dialog>
    <script>document.querySelector("dialog").showModal()</script>""")
    with session(page.as_uri()):
        m.call("tab_order", steps=1, start="document", expect_error=True)


def comparisons(page):
    page.write_text("""<!doctype html><style>
    body{margin:0;background:white;color:black}
    h1,nav,footer{margin:0;height:65px} span{font:32px sans-serif}
    @media(min-width:700px){h1,nav,footer{height:90px}}
    </style><h1><em><span>Review</span></em></h1><nav>Nav</nav><footer>End</footer>""")
    with session(page.as_uri(),width=1000):
        wide = m.tool("overview")
        args = wide["breakpoints"]["capture"]
        pair = m.tool("boundary",**args)
        assert len(pair["additionalPairs"]) == 2, pair.keys()
        assert [p["image"] for p in pair["additionalPairs"]] == [4,5]
        m.call("boundary",**args,maxPairs=4,expect_error=True)
        ref = at(wide["shotId"],10,10,"h1")
        result = m.tool("inspect",ref=ref,includeChildren=True,fields=["pixelContrast"])["data"]["pixelContrast"]
        assert "ratio" not in result and "cssRatio" not in result and result["boxSample"]["ratio"]==21
        child, = result["children"]
        assert child["pixelContrast"]["textEvidence"] == "text"
        targeted = m.tool("boundary",**args,ref=ref)
        assert targeted["visualSummary"]["reason"] == "requested"
        views = m.tool("views",ref=ref,sizes=[[699,650],[700,650]])["views"]
        assert all(v["target"]["hits"] > 0 and v["overflowXPx"]==0 for v in views)
        assert [v["target"]["geometry"]["height"] for v in views]==[65,90]


def scrolling(page):
    page.write_text("""<!doctype html><h1>Long page</h1>
    <main style="padding-top:2400px"><button>Go</button></main>""")
    with session(page.as_uri()):
        path = m.tool("tab_order", steps=1)["steps"]
        assert path[1]["view"][1] > 0
        assert "changes" not in path[1]["effects"], path[1]


def check():
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "probe.html"
        comparisons(page)
        live_batch(page)
        pixels(page)
        focus_effects(page)
        replacement_context(page)
        origins(page)
        scrolling(page)
        fragment_ranges(page)
        field_comparison(page)
        widths(page)
        text(page)
        states(page)
        missing_focus(page)


if __name__ == "__main__":
    check()
