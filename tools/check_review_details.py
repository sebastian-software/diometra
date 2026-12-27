"""Exercise the review probes in disposable local pages, including one opt-in dismissal."""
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


def check():
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "probe.html"
        field_comparison(page)
        widths(page)
        text(page)
        states(page)
        missing_focus(page)


if __name__ == "__main__":
    check()
