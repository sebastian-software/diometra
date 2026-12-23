"""Exercise overview against paired fixtures with a disposable Chrome per revision."""
from hashlib import sha256
import json
from pathlib import Path
import struct
import tempfile
import time

import bench_header as m
from chrome_mcp import session
from open_review import FIXTURES, images

OUTPUT = Path("target/review-cases/overview")


def verify(case, variant, image):
    original = variant == "before"
    url = (FIXTURES / (case + ".html")).as_uri() + ("" if original else "?fixed")
    mobile = case in ("heading", "spacing")
    with session(url, ready="body[data-ready]", width=580):
        if case == "tabs":
            for args in ({"tabSteps": 0}, {"tabSteps": 13}, {"tabSteps": True}, {"size": [0, 100]},
                         {"size": [8192, 8192]}, {"tabStep": 1}):
                m.call("overview", expect_error=True, **args)
            passive = m.tool("overview")
            assert passive["keyboard"]["coverage"] == "not-run" and "next" in passive["keyboard"]
            assert m.tool("focus")["shots"][0]["focus"]["active"] is None
        options = dict(size=[390, 540]) if mobile else dict(tabSteps=3)
        start = time.monotonic()
        result = m.tool("overview", **options)
        elapsed = (time.monotonic() - start) * 1000
        png = result.pop("png")
        ids = dict(shotId=result["shotId"], measurementId=result["measurementId"])
        assert m.tool("read", id=ids["shotId"])["png"] == png
        if mobile:
            assert png == image
            assert m.tool("inspect", selector="main", fields=["geometry"])["viewport"]["width"] == 580
        else:
            width, height = struct.unpack(">II", image[16:24])
            crop = m.tool("crop", shotId=ids["shotId"], region=dict(x=0, y=0, width=width, height=height))
            assert crop["png"] == image
        prefix = case + "-" + variant
        (OUTPUT / (prefix + ".json")).write_text(json.dumps(result, indent=2))
        (OUTPUT / (prefix + ".png")).write_bytes(png)
        print(prefix, round(elapsed), "ms", len(json.dumps(result)), "JSON characters", flush=True)
        layout = result["layout"]
        hints = m.tool("attention", full=True, **ids)
        assert [h["reason"] for h in layout["items"]] == [h["reason"] for h in hints["items"]]
        for hint, compact in zip(hints["items"], layout["items"]):
            assert m.tool("crop", **hint["crop"])["png"]
            assert hint["report"] == compact["report"]
            assert m.tool("report", **hint["report"])["items"] == [hint["evidence"]]
        if original and case == "spacing":
            facts = layout["items"][0]["evidence"]["facts"]
            assert (facts["beforeGroup"], facts["headingToBody"]) == (4, 16)
        if mobile:
            reason = "many-heading-lines" if case == "heading" else "group-gap-inversion"
            assert [i["reason"] for i in layout["items"]] == ([reason] if original else [])
        else:
            path = m.tool("read", id=result["keyboard"]["pathId"])
            assert path["attention"] == result["keyboard"]["attention"]
            reasons = [i["reason"] for i in path["attention"]["items"]]
            assert reasons == (["visual-backtrack"] if original and case == "tabs" else [])
        if case == "label":
            field, = result["fields"]["items"]
            assert field["name"] == ("" if original else "Email")
            assert field["attention"] == ([dict(reason="unnamed-textbox")] if original else [])
            saved = m.tool("inspect", shotId=ids["shotId"], element=field["element"], fields=["geometry"])
            assert saved["data"]["tag"] == "input"
        if case == "tabs":
            assert path["steps"][0].get("node") is None
            assert result["keyboard"]["stops"][0]["name"] == ("Edit tickets" if original else "Edit date")
        for record in [*ids.values(), result["keyboard"].get("pathId")]:
            if record:
                m.tool("release", id=record)


def responsive_controls():
    # The visual order reverses at the mobile width only. Read the actual
    # keyboard path there before viewport restoration, including field scope.
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "responsive.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>form{display:flex} br{display:none} @media(max-width:450px){#date{order:-1}br{display:block}}</style>
        <h1>Visit <br>London</h1><form><button>Tickets</button><button id="date">Date</button></form>
        """ + '<input value="DO-NOT-RETURN">' * 8)
        with session(page.as_uri(), width=800):
            desktop = m.tool("overview")
            mobile = m.tool("overview", size=[390, 540], tabSteps=2, hierarchy=True)
            responsive = mobile["responsive"]
            assert responsive["beforeShotId"] == desktop["shotId"]
            assert (responsive["beforeWidth"], responsive["afterWidth"]) == (800, 390)
            heading, = responsive["headings"]
            pair = m.tool("compare", ref=heading["ref"], shotId=mobile["shotId"])
            assert pair["after"]["ref"] == heading["afterRef"]
            assert pair["before"]["data"]["headingLines"] == heading["before"]["lines"] == 1
            assert pair["after"]["data"]["headingLines"] == heading["after"]["lines"] == 2
            assert any(c["path"] == "/headingLines" and c["before"] == 1 and c["after"] == 2
                       for c in pair["changes"])
            (OUTPUT / "heading-comparison.json").write_text(json.dumps(pair, indent=2))
            assert mobile["coverage"]["hierarchy"]
            assert "source" not in mobile["examples"]["inspect"]
            assert m.tool("inspect", **mobile["examples"]["inspect"])["source"] == "snapshot"
            assert mobile["keyboard"]["attention"]["items"] == [dict(reason="visual-backtrack", step=2)]
            assert mobile["fields"]["omitted"] == 2 and len(mobile["fields"]["items"]) == 6
            assert "DO-NOT-RETURN" not in str(mobile["fields"])
            path = m.tool("read", id=mobile["keyboard"]["pathId"])
            assert [step["view"][2] for step in path["steps"]] == [390, 390, 390]
            assert m.tool("overview")["viewport"]["width"] == 800
        with session(page.as_uri(), width=800):
            assert not m.tool("overview", tabSteps=2)["keyboard"]["attention"]["items"]


def linked_elements():
    # The slotted button is last in composed order, first in light DOM.
    # Shared bounds defeat position-based joins. Hidden/offscreen rows
    # must not accidentally bind to another visible button.
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "links.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>button {position:absolute;box-sizing:border-box;width:12px;height:12px;
         top:80px;left:100px;border:0;padding:0}</style>
        <style>@media(max-width:500px){#extra{display:none}}</style>
        <span id="extra">Desktop</span>
        <x-test><button aria-label="Slotted"></button></x-test>
        <script>
        document.querySelector('x-test').attachShadow({mode:'open'}).innerHTML =
          '<style>button{position:absolute;width:12px;height:12px;top:80px;left:100px;border:0;padding:0}</style>'+
          '<button aria-label="Shadow"></button><slot></slot>'
        </script>
        <label for="city" style="position:absolute;clip-path:inset(50%)">City</label>
        <input id="city">
        <button style="top:1600px"></button><button style="top:1600px"></button>""")
        with session(page.as_uri(), ready="x-test", width=800):
            original = m.tool("overview")
            assert original["markers"] == 0
            marked = m.tool("overview", annotate=True, hierarchy=True)
            assert marked["markers"] == 3
            coverage = marked["layout"]["targetsCoverage"]
            assert (coverage["intersectingTargets"], coverage["intersectingPairs"]) == (4, 2)
            sid = marked["shotId"]
            assert marked["png"] != original["png"] == m.tool("read", id=sid)["png"]
            (OUTPUT / "linked.png").write_bytes(marked["png"])
            field, = marked["fields"]["items"]
            assert field["name"] == "City" and field["nameStatus"] == "present"
            assert field["labelComparison"] == field["status"] == "unknown"
            assert field["associatedLabel"] == dict(text="City", visibility="uncertain")
            sample = m.tool("inspect", **marked["examples"]["inspect"])
            assert sample["data"]["labels"]["accessible"]["name"] == "City"
            assert sample["source"] == "live"
            assert field["controlRect"] == [sample["data"]["geometry"][k] for k in ("x", "y", "width", "height")]
            assert marked["examples"]["crop"]["ref"] == marked["layout"]["items"][0]["ref"]
            assert field["marker"] == 3
            refs = [it["ref"] for it in marked["layout"]["items"][:2]]
            assert len(set(refs)) == 2
            assert marked["layout"]["items"][0]["peerRef"] == refs[1]
            assert all("ref" not in it and "marker" not in it for it in marked["layout"]["items"][2:])
            targets = m.tool("attention", measurementId=marked["measurementId"], shotId=sid,
                             topics=["targets"], full=True)["items"]
            assert len(targets) == 4 and [item.get("ref") for item in targets] == refs + [None, None]
            for hint, full in zip(marked["layout"]["items"][:2], targets):
                facts = hint["evidence"]["facts"]
                example = full["evidence"]["facts"]["examples"][0]
                assert facts["peerRect"] == example["peer"]["rect"]
                assert facts["spacing"] == example["spacing"] == dict(
                    horizontalGap=0, verticalGap=0, rectanglesOverlap=True,
                    spacingCirclesOverlap=True, circleOverlapsPeerRect=True, hitAreaOverlap="unknown")
            hits = m.tool("locate", shotId=sid, x=105, y=85)["candidates"]
            assert {hit["ref"] for hit in hits if hit["tag"] == "button"} == set(refs)
            for ref, name in zip(refs, ["Shadow", "Slotted"]):
                frozen = m.tool("inspect", ref=ref, fields=["geometry", "labels"])
                assert frozen["unavailable"] == ["labels"] and frozen["data"]["geometry"]["x"] == 100
                live = m.tool("inspect", ref=ref, source="live", fields=["accessibility"])
                assert live["matchesShotViewport"] and live["data"]["accessibility"]["name"] == name
                detail = m.tool("crop", ref=ref)
                assert detail["ref"] == ref and detail["marker"] == 1
                assert detail["png"] != m.tool("crop", shotId=sid, region=detail["sourcePixels"])["png"]
            for args in [dict(ref=refs[0], selector="input"), dict(ref=refs[0], shotId=sid),
                         dict(ref="s1e-1"), dict(ref=1), dict(ref="not-an-id")]:
                m.call("inspect", fields=["geometry"], expect_error=True, **args)
            m.call("crop", ref=refs[0], shotId=sid, expect_error=True)
            mobile = m.tool("overview", size=[390, 540], annotate=True)
            for ref, hint in zip(refs, mobile["layout"]["items"][:2]):
                result = m.tool("compare", ref=ref, shotId=mobile["shotId"])
                assert result["status"] == "sameNode"
                assert result["after"]["ref"] == hint["ref"]
                assert ref.split("e")[1] != hint["ref"].split("e")[1]
            m.tool("release", id=sid)
            m.call("crop", ref=refs[0], expect_error=True)
            m.call("inspect", ref=refs[0], fields=["geometry"], expect_error=True)
            view, = m.tool("views", sizes=[[390, 540]], targets=True, dpr=2)["views"]
            hit = m.tool("attention", measurementId=view["measurementId"], shotId=view["shotId"])["items"][0]
            crop = m.tool("crop", ref=hit["ref"])
            assert crop["sourcePixels"] == dict(x=0, y=0, width=480, height=344)
            assert not m.tool("inspect", ref=hit["ref"], fields=["geometry"], source="live")["matchesShotViewport"]


def review_profile():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "review.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
            <style>br{display:none} @media(max-width:450px){br{display:block}}</style>
            <h1>Review <br>this page</h1>
            <button>First</button><button>Second</button><button>Third</button>
            <input id="field"><input><input>
            <script>document.addEventListener("keydown", () => {
                document.querySelector("h1").style.fontSize="12px"
            })</script>""")
        with session(page.as_uri(), width=900, review="--review"):
            m.call("page_review", mode="keyboard", expect_error=True)
            m.call("overview", expect_error=True, tabSteps=5)
            passive = m.tool("page_review")
            first, = passive["views"]
            assert first["viewport"]["width"] == 900
            assert passive["keyboard"]["coverage"] == "not-run" and "responsive" not in passive
            assert first["fields"]["omitted"] == first["fields"]["candidates"] - 3
            assert len(first["fields"]["items"]) == 3
            assert m.tool("inspect", selector="h1", fields=["css:font-size"])["data"]["css"]["font-size"] == "32px"
        with session(page.as_uri(), width=900, review="--review=responsive-keyboard"):
            result = m.tool("page_review")
            desktop, mobile = result["views"]
            assert [struct.unpack(">II", v["png"][16:24])[0] for v in (desktop, mobile)] == [900, 390]
            for view in result["views"]:
                assert view["viewport"]["width"] == struct.unpack(">I", view["png"][16:20])[0]
                assert view["markers"] and view["png"] != m.tool("read", id=view["shotId"])["png"]
                assert m.tool("crop", ref=view["fields"]["items"][0]["ref"])["png"]
            heading, = result["responsive"]["headings"]
            assert [heading[side]["lines"] for side in ("before", "after")] == [1, 2]
            assert heading["before"]["fontSize"] == heading["after"]["fontSize"] == "32px"
            assert m.tool("compare", **result["exampleCompare"])["status"] == "sameNode"
            keys = result["keyboard"]
            assert keys["coverage"] == "partial" and keys["attempted"] == 5
            assert keys["stops"][0]["name"] == "First"
            stops = keys["stops"][:3]
            refs = [stop["ref"] for stop in stops]
            assert stops[0]["role"] == "button" and stops[0]["focusVisible"]
            fields = ["geometry", "accessibility"]
            frozen = m.tool("inspect", refs=refs, fields=fields)
            assert [i["accessibility"]["name"] for i in frozen["data"]["items"]] == ["First", "Second", "Third"]
            live = m.tool("inspect", refs=refs[::-1], fields=fields, source="live")
            assert live["matchesShotViewport"] and [i["ref"] for i in live["data"]["items"]] == refs[::-1]
            assert [i["accessibility"]["name"] for i in live["data"]["items"]] == ["Third", "Second", "First"]
            listed = m.tool("inspect", selector="button", limit=3, fields=["accessibility", "fonts"])
            assert [i["accessibility"]["name"] for i in listed["data"]["items"]] == ["First", "Second", "Third"]
            for args in (dict(refs=[]), dict(refs=refs, ref=refs[0]), dict(refs=refs, limit=1),
                         dict(refs=[refs[0], mobile["fields"]["items"][0]["ref"]])):
                m.call("inspect", expect_error=True, fields=fields, **args)
            assert m.tool("read", id=keys["pathId"])["stop"] == keys["stop"]
            live = m.tool("inspect", selector="h1", fields=["css:font-size"])
            assert live["viewport"]["width"] == 900 and live["data"]["css"]["font-size"] == "12px"
        with session(page.as_uri(), width=520, review="--review=responsive"):
            pair = m.tool("page_review")
            assert [v["viewport"]["width"] for v in pair["views"]] == [520, 1280]
            assert pair["keyboard"]["coverage"] == "not-run"
        with session(page.as_uri(), width=520, review="--review=keyboard"):
            keys = m.tool("page_review")
            assert len(keys["views"]) == 1 and keys["keyboard"]["attempted"] == 5
            assert keys["views"][0]["viewport"]["width"] == 520


def wrapped_target():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "fragments.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
          body {margin:0; font:16px/32px monospace}
          button {position:absolute;top:8px;left:100px;width:16px;height:16px;padding:0}
        </style>
        <div><span style="display:inline-block;width:200px"></span><a href="#x">first<br>last</a></div>
        <button>+</button>""")
        with session(page.as_uri(), ready="a", width=580):
            view = m.tool("overview")
            assert view["presentation"]["total"] == 0
            link = m.tool("inspect", selector="a", fields=["visibility"])["data"]["visibility"]
            assert link["basis"] == "fragment-hit-grids" and link["fragments"] == 2
            assert link["self"] == 18 and not link["blockers"]
            args = dict(measurementId=view["measurementId"], instrument="targets")
            assert m.tool("report", group="intersection", **args)["total"] == 0
            rows = m.tool("report", group="all", full=True, **args)["items"]
            first = rows[0]
            assert len(first["facts"]["target"]["boxes"]) == 2
            exact = m.tool("report", row=first["id"], **args)
            assert exact["items"] == [first] and "inline" in exact["groups"]
            for extra in (dict(row=999), dict(row=first["id"], group="all"), dict(row=0, limit=1)):
                m.call("report", expect_error=True, **args, **extra)


def presentation_and_pages():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "presentation.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        body,h1 {margin:0}
        h1,#veil {width:300px;height:60px}
        h1 {font-size:32px}
        h1 span {font-size:24px}
        #veil {position:absolute;top:0;left:0;background:white}
        @media(max-width:500px){#veil {background:transparent} h1 span {font-size:18px}}
        </style>
        <h1><span>Title</span><i hidden>Hidden</i><b style="opacity:0">Hidden</b></h1>
        <div id="veil"></div>
        <x-test><span style="font-size:17px">Slotted</span></x-test>
        <script>
        document.querySelector('x-test').attachShadow({mode:'open'}).innerHTML =
          '<b style="font-size:21px">Shadow</b> <slot></slot>'
        for (let n=0;n<40;n++) document.body.insertAdjacentHTML("beforeend",
          '<button style="width:14px;height:14px;padding:0">'+n+'</button>')
        </script>""")
        with session(page.as_uri(), width=900, review="--review=responsive"):
            result = m.tool("page_review")
            desktop, mobile = result["views"]
            title = desktop["presentation"]["items"][0]
            assert title["solidHits"] == 9 and title["blockerRef"]
            assert mobile["presentation"]["items"][0]["otherHits"] == 9
            assert desktop["attempts"] == 1
            query = dict(ref=title["ref"], fields=["visibility", "textRuns"])
            comparison = m.tool("compare", shotId=mobile["shotId"], **query)
            assert comparison["status"] == "sameNode"
            for side, size, state in (("before", "24px", "solid"), ("after", "18px", "other")):
                data = comparison[side]["data"]
                style, = data["textRuns"]["styles"]
                assert style["fontSize"] == size and style[state] == 3
                assert data["visibility"][state] == 9
            assert m.tool("inspect", **query)["data"] == comparison["before"]["data"]
            group = m.tool("compare", refs=[title["ref"], title["blockerRef"]],
                           shotId=mobile["shotId"], fields=query["fields"])
            assert group["before"]["shotId"] == desktop["shotId"]
            assert group["items"][0]["before"]["ref"] == title["ref"]
            assert group["items"][0]["changes"] == [
                {k: v for k, v in delta.items() if not k.startswith("captured")}
                for delta in comparison["changes"]
            ]
            assert group["items"][1]["status"] == "sameNode"
            m.call("compare", refs=[title["ref"], comparison["after"]["ref"]],
                   shotId=mobile["shotId"], expect_error=True)
            refs = [title["ref"], title["blockerRef"]] * 10
            comparisons = []
            while len(comparisons) < len(refs):
                page = m.tool("compare", refs=refs, shotId=mobile["shotId"], offset=len(comparisons))
                assert page["items"] and page["total"] == len(refs)
                comparisons.extend(page["items"])
                if len(comparisons) < len(refs):
                    assert page["page"]["nextOffset"] == len(comparisons)
            assert [i["before"]["ref"] for i in comparisons] == refs
            parent = m.tool("inspect", ref=title["ref"], fields=["layout"])["data"]["layout"]["parent"]
            assert parent["style"]["float"] == "none"
            assert m.tool("inspect", ref=parent["ref"], fields=["geometry"])["data"]["tag"] == "body"
            live = m.tool("inspect", selector="x-test", fields=["textRuns"])
            assert [r["fontSize"] for r in live["data"]["textRuns"]["styles"]] == ["21px", "17px"]
            batch = m.tool("inspect", selector="button", limit=40, fields=["typography", "geometry"])
            assert batch["page"]["tool"] == "read"
            rows = list(batch["data"]["items"])
            while "nextOffset" in batch["page"]:
                info = batch["page"]
                assert info["nextOffset"] == len(rows)
                batch = m.tool("read", id=info["id"], offset=len(rows))
                rows.extend(batch["data"]["items"])
            assert len(rows) == 40
            assert rows == m.tool("read", id=batch["inspectionId"], full=True)["data"]["items"]
            for name, options in (("report", dict(instrument="targets", group="intersection")),
                                  ("attention", dict(topics=["targets"]))):
                args = dict(measurementId=desktop["measurementId"], limit=40, **options)
                complete = m.tool(name, full=True, **args)["items"]
                first = m.tool(name, **args)
                assert first["page"]["nextOffset"] == len(first["items"]) < len(complete)
                second = m.tool(name, offset=len(first["items"]), **args)
                assert first["compactTargets"] and second["compactTargets"]
                item = second["items"][0]
                compact = item.get("evidence", item)
                full = complete[len(first["items"])]
                exact = full.get("evidence", full)
                assert m.tool("report", **item["report"])["items"] == [exact]
                assert compact["id"] == exact["id"]
                target = compact["facts"]["target"]
                samples = exact["facts"]["target"]["samples"]
                assert "samples" not in target and target["sampleCount"] == len(samples)
                assert target["insideCount"] == sum(s["inside"] for s in samples)
                if name == "report":
                    assert first["order"] == "viewport-first"
                    assert first["items"][0]["ref"] and first["items"][0]["peerRef"]
                    assert first["items"][0]["name"] == "0"
                assert len(compact["facts"]["examples"]) == 1
                assert len(json.dumps(compact)) < len(json.dumps(exact))



def contrast():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "contrast.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        body {background:white;color:#777}
        @media(max-width:500px){body {color:black}}
        </style>
        <h1>Title</h1>
        <p style="background:linear-gradient(white,gray)">Gradient</p>
        <p style="opacity:.5">Transparent</p>
        <p style="background:rgba(255,0,0,.4)">Tint</p>""")
        with session(page.as_uri(), width=900, review="--review=responsive"):
            result = m.tool("page_review")
            refs = result["responsive"]["headings"][0]
            options = dict(fields=["contrast"])
            desktop = m.tool("inspect", ref=refs["ref"], **options)["data"]["contrast"]
            mobile = m.tool("inspect", ref=refs["afterRef"], **options)["data"]["contrast"]
            assert desktop["status"] == "css-estimate" and desktop["ancestorDepth"] == 1
            assert abs(desktop["ratio"] - 4.47809) < .00001 and mobile["ratio"] == 21
            assert m.tool("inspect", selector="h1", **options)["data"]["contrast"] == desktop
            batch = m.tool("inspect", selector="p", limit=3, **options)["data"]["items"]
            assert all(i["contrast"]["status"] == "unknown" and "ratio" not in i["contrast"] for i in batch)


def discovery():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "states.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        html{font:20px system-ui;background:white}
        body{padding:1em} small{color:#aaa;font-size:11px}
        @media(min-width:48rem){h1{color:teal}body{min-width:800px}}
        @media(max-width:767.98px){h1{font-size:26px}}
        @media(400px <= width < 64em){h3{color:navy}}
        @media print and (min-width:540px){h3{color:red}}
        @media (min-width:600px) and (min-height:3000px){h3{color:lime}}
        </style>
        <h1>Delivery options</h1><h3>Shipping</h3><small>Delivery in 3 days</small>
        <details><summary>Returns</summary>Within 30 days</details>
        <button aria-haspopup="dialog" aria-controls="delivery">Edit</button>
        <dialog id="delivery">Edit options</dialog>
        <button aria-describedby="hint">Help</button><span hidden role="tooltip" id="hint">More info</span>
        <button id="swap" aria-expanded="false">Details</button>
        <button popovertarget="info">More</button><aside popover id="info">Info</aside>
        <button commandfor="delivery" command="show-modal">Options</button>
        <div id="widget"></div>
        <script>
        widget.attachShadow({mode:'open'}).innerHTML='<details><summary>Extras</summary>Gift</details>'
        document.addEventListener('keydown',()=>{
          document.querySelector('details').open=true
          hint.hidden=false
          swap.replaceWith(swap.cloneNode(true))
          delivery.showModal()
        },{once:true})
        </script>""")
        with session(page.as_uri(), width=900, review="--review=responsive"):
            desktop, mobile = m.tool("page_review")["views"]
            for view in (desktop, mobile):
                assert view["breakpoints"]["at"] == [400, 600, 768, 1024], view.get("breakpoints")
                assert view["presentation"]["smallestText"]["px"] == 11, view["presentation"]
                assert 2.3 < view["presentation"]["lowestCssContrast"]["ratio"] < 2.4
                assert view["document"]["headingJumps"]["first"]["to"] == 3
            mid = desktop["measurementId"]
            args = dict(measurementId=mid, instrument="document", group="breakpoints")
            edges = m.tool("report", **args)["items"]
            edge = edges[2]
            assert edge["widths"] == [767, 768] and len(edge["conditions"]) == 2, edges
            m.call("boundary", measurementId=mid, at=770, expect_error=True)
            result = m.tool("boundary", **edge["capture"])
            assert result["mediaChanged"]
            assert result["views"][0]["overflowXPx"] == 0 < result["views"][1]["overflowXPx"]
            assert len(result["views"]) == 2
            for width, v in zip(edge["widths"], result["views"]):
                assert struct.unpack(">I", v["png"][16:20])[0] == width
                assert m.tool("read", id=v["shotId"])["png"] == v["png"]
            assert not m.tool("boundary", **edges[1]["capture"])["mediaChanged"]
            assert m.tool("inspect", selector="h1", fields=["geometry"])["viewport"]["width"] == 900
            m.tool("release", id=desktop["shotId"])
            assert "capture" not in m.tool("report", **args)["items"][2]
            m.call("boundary", **edge["capture"], expect_error=True)
        for mode in ("--review", "--review=keyboard"):
            with session(page.as_uri(), width=900, review=mode):
                view, = m.tool("page_review")["views"]
                assert "capture" not in view["breakpoints"]
                m.call("boundary", measurementId=view["measurementId"], at=768, expect_error=True)
                def components():
                    return m.tool("report", measurementId=view["measurementId"],
                                  instrument="document", group="components")["items"]
                items = components()
                assert [i["kind"] for i in items] == [
                    "disclosure","popup-trigger","tooltip-trigger","disclosure","popover-trigger","dialog-trigger","disclosure"
                ], items
                assert not items[1]["panels"][0]["rendered"] and not items[2]["panel"]["rendered"]
                ref = items[0]["ref"]
                after = m.tool("observe", ref=ref)
                changed = mode == "--review=keyboard"
                state = after["observation"]
                assert state["status"] == "sameNode" and state["after"]["expanded"] == changed, state
                assert not state["before"]["expanded"] and items == components()
                assert not m.tool("inspect", ref=ref, fields=["component"])["data"]["component"]["expanded"]
                assert m.tool("inspect", ref=ref, source="live", fields=["component"])["data"]["component"]["expanded"] == changed
                comparison = m.tool("compare", ref=ref, shotId=after["shotId"], fields=["component"])
                assert comparison["status"] == "sameNode"
                assert bool(comparison["changes"]) == changed
                if changed:
                    assert m.tool("observe", ref=items[5]["ref"])["observation"]["after"]["panel"]["rendered"]
                    assert m.tool("observe", ref=items[3]["ref"])["observation"]["status"] == "notIndexed"
                    assert m.tool("observe", ref=items[2]["ref"])["observation"]["after"]["panel"]["rendered"]
                    assert m.tool("inspect", selector="dialog", fields=["component"])["data"]["component"]["modal"]



def document_groups():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "groups.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <div><div><h1>Title</h1></div></div><h2>Second</h2>
        <label for="q">Find <span style="clip-path:inset(50%);position:absolute">in site</span> now</label>
        <input id="q">
        <script>
        for (let i=0;i<130;i++) document.body.insertAdjacentHTML("beforeend", "<button></button>")
        document.addEventListener("keydown", () => document.querySelector("h1").textContent="New title")
        </script>""")
        with session(page.as_uri(), width=900, review="--review=keyboard"):
            view, = m.tool("page_review")["views"]
            args = dict(measurementId=view["measurementId"], instrument="document")
            report = m.tool("report", group="headings", **args)
            assert [i["name"] for i in report["items"]] == ["Title", "Second"]
            heading = report["items"][0]
            assert heading["name"] == "Title"
            assert m.tool("inspect", ref=heading["ref"], fields=["accessibility"])["data"]["accessibility"]["name"] == "Title"
            assert m.tool("inspect", selector="h1", fields=["accessibility"])["data"]["accessibility"]["name"] == "New title"
            batch = m.tool("report", group="unnamedControls", limit=3, **args)
            assert batch["page"]["nextOffset"] == 3 and batch["truncated"]
            assert batch["total"] == 128 and batch["observed"] == 130
            assert all("ref" in item for item in batch["items"])
            more = m.tool("report", group="unnamedControls", offset=127, **args)
            assert len(more["items"]) == 1 and "recapture" not in more["items"][0]
            m.call("report", group="headings", row=1, **args, expect_error=True)
            labels = m.tool("inspect", selector="input", fields=["labels"])["data"]["labels"]
            candidate, = labels["candidates"]
            assert candidate["visibility"] == "uncertain" and labels["comparison"]["status"] == "mismatch"
            assert labels["comparison"]["text"] == "Find now"
            assert labels["comparison"]["basis"] == "rendered-segments"
            parts = candidate["segments"]
            assert [s["visibility"] for s in parts] == ["rendered", "clipped", "rendered"]
            assert parts[1]["text"] == "in site"
            m.tool("release", id=view["shotId"])
            saved = m.tool("report", group="headings", **args)["items"][0]
            assert saved["name"] == "Title" and "ref" not in saved and "recapture" not in saved


def content_edges():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "footer.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        body,h2,p {margin:0}
        a {display:block;height:23px}
        div {padding-bottom:41px}
        h2 {height:35px;border-bottom:1px solid black;margin-bottom:30px}
        </style>
        <main><div><a href="#x">Last link</a><p style="position:absolute;top:50px">Overlay</p>
        <p style="visibility:hidden;height:0">Hidden</p></div>
        <h2>Next group</h2><p>First entry</p></main>""")
        with session(page.as_uri(), ready="h2", width=580):
            view = m.tool("overview", size=[390,844])
            assert not any(i["topic"] == "rhythm" for i in view["layout"]["items"])
            item, = m.tool("report", measurementId=view["measurementId"], instrument="rhythm", group="heading")["items"]
            facts = item["facts"]
            assert item["name"] == "Next group" and item["ref"]
            assert (facts["beforeGroup"], facts["beforeContentGap"], facts["headingToBody"]) == (0, 41, 30)
            assert facts["headingBottomRule"]
            assert facts["previousContent"]["rect"][1:] == [0, 390, 23]


def document_evidence():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "document.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        body,h1 {margin:0} h1 {width:260px;height:60px}
        main {min-height:1800px}
        #cover {position:absolute;top:0;left:0;width:260px;height:60px;background:white;z-index:4}
        @media(min-width:500px){#cover{display:none}}
        </style>
        <main><h1>Heading</h1><a href="#x"></a><button aria-label="Select"></button></main>
        <footer><x-search></x-search></footer>
        <script>
        const root = document.querySelector("x-search").attachShadow({mode:"open"})
        root.innerHTML = '<input type="search">'
        for(let i=0;i<180;i++) document.body.insertAdjacentHTML("beforeend",'<span style="position:absolute;left:280px;top:150px">.</span>')
        document.body.insertAdjacentHTML("beforeend",'<aside role="dialog" aria-label="Notice" id="cover">Details</aside>')
        document.addEventListener("keydown",()=>root.querySelector('input').replaceWith(document.createElement('input')))
        </script>""")
        with session(page.as_uri(),width=900,review="--review=responsive"):
            desktop, mobile = m.tool("page_review")["views"]
            doc = mobile["document"]
            assert doc["headings"] == 1 and doc["controls"] == 3 and doc["unnamedControls"] == 2
            fields = doc["fieldBoxes"]
            assert fields["total"] == fields["outside"] == 1
            info, = fields["examples"]
            assert info["role"] == "searchbox" and info["nameStatus"] == "empty"
            offscreen = next(x for x in doc["unnamedExamples"] if x["tag"] == "input")
            assert offscreen["recapture"] == info["recapture"]
            options = dict(instrument="document", measurementId=mobile["measurementId"])
            headings = m.tool("report", group="headings", **options)
            assert headings["items"][0]["name"] == "Heading"
            assert headings["items"][0]["level"] == 1
            assert m.tool("report", group="landmarks", **options)["total"] == 2
            unnamed = m.tool("report", group="unnamedControls", **options)
            assert unnamed["observed"] == unnamed["total"] == 2
            assert any(row.get("recapture") == info["recapture"] for row in unnamed["items"])
            hint = mobile["presentation"]["items"][0]
            assert hint["blockerRole"] == "dialog"
            evidence = m.tool("inspect", ref=hint["blockerRef"],
                              fields=["accessibility", "textRuns", "visibility", "css:z-index"])
            assert not evidence["unavailable"]
            assert evidence["data"]["accessibility"]["name"] == "Notice"
            assert evidence["data"]["css"]["z-index"] == "4"
            original = m.tool("read", id=mobile["shotId"])["png"]
            query = dict(measurementId=mobile["measurementId"], row=info["row"],
                         source="live", fields=["geometry", "accessibility", "labels"])
            now = m.tool("inspect", **query)
            assert not now["matchesShotViewport"] and now["viewport"]["width"] == 900
            assert now["data"]["geometry"]["y"] == 1800
            assert now["data"]["labels"]["accessible"]["role"] == "searchbox"
            replay = m.tool("inspect", atShotViewport=True, **query)
            assert replay["matchesShotViewport"] and replay["source"] == "live"
            assert replay["contextOf"]["row"] == info["row"]
            assert replay["contextOf"]["shotId"] == mobile["shotId"]
            assert replay["contextOf"]["measurementId"] == mobile["measurementId"]
            assert replay["data"]["accessibility"]["role"] == "searchbox"
            assert m.tool("inspect", selector="main", fields=["geometry"])["viewport"] == now["viewport"]
            for invalid in [dict(ref=hint["blockerRef"]), dict(refs=[hint["blockerRef"]]),
                            dict(selector="main"), dict(row=-1), dict(row=999999),
                            dict(source="snapshot"), dict(measurementId=mobile["shotId"])]:
                m.call("inspect", expect_error=True, **{**query, **invalid})
            for key in ["measurementId", "row", "source"]:
                m.call("inspect", expect_error=True, **{k:v for k,v in query.items() if k != key})
            shot = m.tool("crop", **info["recapture"])
            assert shot["shotId"] != mobile["shotId"] and shot["source"] == "liveRow"
            assert shot["contextOf"]["shotId"] == mobile["shotId"] and shot["contextOf"]["row"] == info["row"]
            assert shot["clip"]["y"] > 0 and shot["documentRect"][1] == 1800
            assert struct.unpack(">II", shot["png"][16:24]) == (390, 720) and shot["dpr"] == 1
            assert m.tool("read", id=shot["shotId"])["png"] != shot["png"]
            assert shot["marker"] == 1 and shot["accessibility"]["role"] == "searchbox"
            assert m.tool("read", id=mobile["shotId"])["png"] == original
            captured = m.tool("inspect", ref=shot["ref"], fields=["geometry", "accessibility"])["data"]
            assert captured["tag"] == "input" and captured["accessibility"]["role"] == "searchbox"
            assert m.tool("inspect", selector="main", fields=["geometry"])["viewport"]["width"] == 900
            m.call("crop", **info["recapture"], ref=shot["ref"], expect_error=True)
            ids = [shot["shotId"], desktop["shotId"]]
            for bad in (ids + [9999], ids + ids, [], ["1"]):
                m.call("release", ids=bad, expect_error=True)
            assert m.tool("release", ids=ids)["released"] == ids
            for sid in ids:
                m.call("read", id=sid, expect_error=True)
            m.tool("release", id=mobile["shotId"])
            m.call("inspect", **query, expect_error=True)
            assert m.tool("read", id=replay["inspectionId"])["data"] == replay["data"]
        with session(page.as_uri(), width=900, review="--review"):
            view, = m.tool("page_review")["views"]
            field, = view["document"]["fieldBoxes"]["examples"]
            assert "recapture" not in field
            query = dict(measurementId=view["measurementId"], row=field["row"],
                         source="live", fields=["geometry"])
            assert m.tool("inspect", **query)["matchesShotViewport"]
            m.call("inspect", atShotViewport=True, expect_error=True, **query)
            m.call("crop", shotId=view["shotId"], liveRow=field["row"], expect_error=True)
            m.tool("release", id=view["measurementId"])
            m.call("inspect", expect_error=True, **query)
        with session(page.as_uri(), width=900, review="--review=responsive-keyboard"):
            # The Tab handler replaces the control at the exact same position.
            _, view = m.tool("page_review")["views"]
            field, = view["document"]["fieldBoxes"]["examples"]
            m.call("inspect", measurementId=view["measurementId"], row=field["row"],
                   source="live", fields=["geometry"], expect_error=True)
            m.call("crop", **field["recapture"], expect_error=True)
            assert m.tool("inspect", selector="main", fields=["geometry"])["viewport"]["width"] == 900


if __name__ == "__main__":
    OUTPUT.mkdir(exist_ok=True, parents=True)
    manifest = {}
    for case, variant, image in images(OUTPUT.parent):
        verify(case, variant, image)
        stem = case + "-" + variant
        manifest[stem] = dict(image=sha256(image).hexdigest(),
                              evidence=sha256((OUTPUT / (stem + ".json")).read_bytes()).hexdigest())
    responsive_controls()
    linked_elements()
    review_profile()
    presentation_and_pages()
    wrapped_target()
    document_evidence()
    content_edges()
    document_groups()
    discovery()
    contrast()
    (OUTPUT / "manifest.json").write_text(json.dumps(manifest, indent=2))
