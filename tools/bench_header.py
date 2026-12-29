"""Run in the repository root with a release build, Python 3 and agent-browser."""
import base64
import json
import os
from pathlib import Path
import statistics
import subprocess
import time

session = f"diometra-type-{os.getpid()}"
exe = "target/release/diometra"
counter = 0
fields = ["geometry", "typography", "lines", "fonts"]


def browser(*args):
    return subprocess.check_output(["agent-browser", "--session", session, *args], text=True)


def call(name, expect_error=False, **args):
    global counter
    counter += 1
    msg = dict(jsonrpc="2.0", method="tools/call", id=counter,
               params=dict(name=name, arguments=args))
    start = time.perf_counter()
    server.stdin.write(json.dumps(msg) + "\n")
    server.stdin.flush()
    wire = server.stdout.readline()
    result = json.loads(wire)["result"]
    assert result["isError"] == expect_error, (name, result["content"][0])
    if expect_error:
        return None
    content = result["content"]
    value = json.loads(content[0]["text"])
    if value.get("schema") in ("diometra.page-review/1", "diometra.boundary/1"):
        extra = value["schema"] == "diometra.boundary/1" and "visualSummary" in value
        assert len(value["views"]) == len(content) - 1 - int(extra) - len(value.get("additionalPairs", []))
        if extra:
            for i, pair in enumerate([value["visualSummary"], *value.get("additionalPairs", [])], 3):
                assert pair["image"] == i and content[i]["mimeType"] == "image/png"
                png = base64.b64decode(content[i]["data"], validate=True)
                assert png.startswith(b"\x89PNG")
                if i == 3:
                    value["png"] = png
        for view, block in zip(value["views"], content[1:]):
            assert block["type"] == "image" and block["mimeType"] == "image/png"
            assert "pngBase64" not in view
            view["png"] = base64.b64decode(block["data"], validate=True)
            assert view["png"].startswith(b"\x89PNG")
    if (value.get("schema") in ("diometra.screenshot/1","diometra.crop/1","diometra.overview/1")
            or (name == "tab_order" and "visualSummary" in value)
            or (value.get("schema") == "diometra.responsive/1" and any("panelPixels" in r for r in value.get("rows", [])))):
        assert content[1]["mimeType"] == "image/png"
        value["png"] = base64.b64decode(content[1]["data"], validate=True)
        assert value["png"].startswith(b"\x89PNG")
    return value, 1000 * (time.perf_counter()-start), len(wire.encode())


def tool(name, **args):
    return call(name, **args)[0]


def check():
    first = tool("screenshot")
    shot = first["shotId"]
    x = 70 * first["width"] / first["clip"]["width"]
    y = 110 * first["height"] / first["clip"]["height"]
    def hit():
        return tool("locate", shotId=shot, x=x, y=y)
    original = hit()
    el = next(c["element"] for c in original["candidates"] if c["tag"] == "h1")
    ref = dict(source="live", shotId=shot, element=el, fields=fields)
    before = tool("inspect", **ref)
    data = before["data"]
    assert data["fonts"][0]["glyphCount"] > 0 and data["typography"]["font-size"] == "48px"
    assert "color" not in json.dumps(before) and len(data["lines"]["fragments"]) >= 2
    group = tool("inspect",selector="header small, header h1, header p",fields=fields,limit=3)["data"]
    assert group["matched"]==3 and not group["truncated"] and group["items"][1]==data
    assert tool("inspect",selector="section",limit=4,fields=["geometry"])["data"]["truncated"]
    call("inspect",expect_error=True,selector="section",fields=["geometry"])
    trace = tool("inspect", selector="h1", fields=["trace:font-size"])["data"]["trace"]["font-size"]
    assert trace["variables"][0]["name"] == "--heading"
    assert tool("inspect", selector="h1", fields=["accessibility"])["data"]["accessibility"]["role"] == "heading"
    one = tool("capture", selectors=["title=h1"])["revision"]
    old = tool("scan")["scanId"]
    browser("eval", """document.documentElement.style.setProperty('--heading','2rem');
        document.querySelector('header').style.paddingTop='200px'; true""")
    after = tool("inspect", **ref)
    assert after["data"]["typography"]["font-size"] == "32px" and hit() == original
    assert tool("read", id=shot) == first
    assert tool("read", id=before["inspectionId"]) == before
    diff = tool("diff", before=before["inspectionId"], after=after["inspectionId"])
    assert any(d["path"] == "/typography/font-size" and d["after"] == "32px" for d in diff["changes"])
    two = tool("capture", selectors=["title=h1"])["revision"]
    new = tool("scan")["scanId"]
    for rev, scan, expected in [(one, old, "48px"), (two, new, "32px")]:
        assert tool("show", revision=rev, key="title")["style"]["fontSize"] == expected
        uses = tool("impact", scanId=scan, token="--heading")["edges"]
        assert any(e["use"]["computed"] == expected for e in uses)
    browser("eval", "const h=document.querySelector('h1');h.replaceWith(h.cloneNode(true));true")
    call("inspect", expect_error=True, **ref)
    call("locate", expect_error=True, shotId=shot, x=first["width"], y=0)
    tool("release", id=shot)
    call("read", expect_error=True, id=shot)
    assert tool("read", id=before["inspectionId"]) == before
    browser("eval", "scrollTo(0,100);true")
    crop = tool("screenshot", region={"x":40,"y":110,"width":200,"height":120})
    assert crop["clip"]["y"] == 210
    assert any(c["tag"]=="h1" for c in tool("locate", shotId=crop["shotId"], x=50, y=50)["candidates"])
    whole = tool("screenshot", fullPage=True)
    assert whole["height"] > first["height"]
    shot = tool("screenshot", selector="x-action >>> button")
    hits = tool("locate", shotId=shot["shotId"], x=5, y=5)["candidates"]
    button = next(c for c in hits if c["tag"]=="button")
    assert button["host"] == "x-action"
    assert tool("inspect", source="live", shotId=shot["shotId"],element=button["element"],fields=["layout"])["data"]["tag"] == "button"
    browser("eval", "scrollTo(0,0); true")
    print("Verified frozen shots, identity, edits, replay, diff, crops, shadow, graphs and captures.")


def measure(size):
    browser("eval", "document.querySelector('main').innerHTML='<section></section>'.repeat("+str(size)+"); true")
    stats = {}
    def sample(label, name, **args):
        value, ms, length = call(name, **args)
        stats.setdefault(label, []).append((ms, length))
        return value
    for _ in range(12):
        ids = []
        for label, selection in [("size", ["css:font-size"]), ("type", fields),
                                 ("source", ["trace:font-size"])]:
            v = sample(label, "inspect", selector="h1", fields=selection)
            ids.append(v["inspectionId"])
        titles = sample("group", "inspect",selector="header small, header h1, header p",fields=fields,limit=3)
        ids.append(titles["inspectionId"])
        a = sample("image", "screenshot", index=False)
        ids.append(a["shotId"])
        start = time.perf_counter()
        b = sample("indexed", "screenshot")
        ids.append(b["shotId"])
        r = sample("locate", "locate", shotId=b["shotId"], x=70*b["width"]/b["clip"]["width"],
                   y=110*b["height"]/b["clip"]["height"])
        element = next(c["element"] for c in r["candidates"] if c["tag"] == "h1")
        q = sample("byRef", "inspect", source="live", shotId=b["shotId"], element=element, fields=fields)
        assert q["data"]["typography"]["font-size"] == "48px"
        stats.setdefault("workflow", []).append((1000*(time.perf_counter()-start),
                    sum(stats[k][-1][1] for k in ("indexed","locate","byRef"))))
        ids.append(q["inspectionId"])
        for i in ids:
            tool("release", id=i)
    print(json.dumps({"extraRows":size,"observations":12,"results":{
        label:dict(medianMs=round(statistics.median(t for t,_ in entries),3),
                   medianBytes=statistics.median(n for _,n in entries))
        for label,entries in stats.items()}}),flush=True)


if __name__ == "__main__":
    browser("--engine", "chrome", "open", "about:blank")
    try:
        fixture = Path("examples/header.js").read_text()
        browser("eval", fixture)
        with subprocess.Popen([exe,"mcp",session], stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as server:
            try:
                check()
                browser("eval", fixture)
                for size in [100, 5000]:
                    measure(size)
            finally:
                server.stdin.close()
    finally:
        browser("close")
