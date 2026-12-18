"""Exercise scoped hierarchy through MCP and the offline CLI on an isolated page."""
import argparse
import json
from pathlib import Path
import subprocess
import bench_header as m


def live(record):
    m.browser("set", "viewport", "1024", "920")
    html = Path("examples/hierarchy.html").read_text()
    m.browser("eval", "document.open();document.write(" + json.dumps(html) + ");document.close();true")
    scope = "#settings"
    plain = m.tool("measure", scope=scope)
    assert "hierarchy" not in plain["summary"]
    m.call("report", expect_error=True, measurementId=plain["measurementId"], instrument="hierarchy")
    m.call("attention", expect_error=True, measurementId=plain["measurementId"], topics=["hierarchy"])
    m.call("measure", expect_error=True, scope="article", hierarchy=True)

    def capture():
        return m.tool("measure", scope=scope, hierarchy=True)

    def hints(mid):
        return m.tool("attention", measurementId=mid, topics=["hierarchy"])

    before = capture()
    mid = before["measurementId"]
    review = hints(mid)
    print(before["summary"]["hierarchy"])
    assert [h["reason"] for h in review["items"]] == ["peer-heading-levels", "peer-heading-roles"], review
    for item in review["items"]:
        e = item["evidence"]
        ax = m.tool("inspect", selector=e["selector"], fields=["accessibility"])["data"]["accessibility"]
        observed = e["facts"]["title"]["ax"]
        assert ax["role"] == observed["role"] and ax.get("level") == observed["level"]
    outline = m.tool("report",measurementId=mid,instrument="hierarchy",group="outline")
    assert [t["level"] for t in outline["items"]] == [2,3,None]
    views = m.tool("views", sizes=[[1024, 920], [390, 844]], scope=scope,
                   hierarchy=True, fullPage=True)["views"]
    for view in views:
        evidence = m.tool("attention", measurementId=view["measurementId"],
                          shotId=view["shotId"], topics=["hierarchy"])
        assert evidence["total"] == 2, evidence
        for item in evidence["items"]:
            crop = m.tool("crop", **item["crop"])
            assert crop["png"]
    for v in views:
        Path(f"target/demo-{v['width']}.png").write_bytes(m.tool("read", id=v["shotId"])["png"])
    first = m.tool("screenshot", selector=scope)["png"]
    path = Path("target/hierarchy.json")
    path.write_bytes(subprocess.check_output([m.exe, "measure", m.session, scope, "--hierarchy"]))
    assert json.loads(subprocess.check_output([m.exe, "attention", path, "hierarchy"]))["items"] == review["items"]
    assert b"Account settings" not in path.read_bytes() and b"Password and sign-in" not in path.read_bytes()
    m.browser("eval", "document.querySelector('#revised').click();true")
    after = capture()
    assert after["summary"]["hierarchy"]["pairs"] == 2 and hints(after["measurementId"])["total"] == 0
    assert hints(mid) == review
    second = m.tool("screenshot", selector=scope)["png"]
    assert first == second, "rendered PNG changed after the semantic repair"
    print("Two differences, then none. Identical PNGs. Frozen replay verified.")
    if record:
        Path("examples/hierarchy.json").write_text(json.dumps(json.loads(path.read_bytes()), indent=2)+"\n")
        Path("docs/hierarchy.png").write_bytes(first)

    # The same typography can serve different purposes. A subtitle has its
    # own card heading, and a bare price supplies no title text.
    m.browser("eval", """document.body.innerHTML=`
       <x-settings></x-settings><article id="outside"><h2>Outside scope</h2></article>`
       const root=document.querySelector('x-settings').attachShadow({mode:'open'})
       root.innerHTML=`<style>article{padding:10px} h2,p,div{margin:0;font:600 24px/30px system-ui}</style>
         <section id="settings" aria-labelledby="primary">
           <article><h2 id="primary" style="letter-spacing:-.6px">Overview</h2><p>Subtitle</p></article>
           <article aria-labelledby="secondary"><div id="secondary" role="heading" aria-level="3">Details</div></article>
           <article><p>€49</p></article>
           <article><h2 aria-hidden="true">Hidden</h2></article>
         </section>`;true""")
    scope = "x-settings >>> #settings"
    sample = capture()
    assert sample["summary"]["hierarchy"]["titles"] == 3, sample
    assert sample["summary"]["hierarchy"]["unknown"] == 1, sample
    review = hints(sample["measurementId"])
    assert review["total"] == 1, review
    facts = review["items"][0]["evidence"]["facts"]
    assert facts["title"]["ax"]["level"] == 3
    assert facts["title"]["labels"][0]["tag"] == "article"
    assert facts["peer"]["title"]["labels"][0]["tag"] == "section"
    scope = "x-settings >>> article:first-child"
    assert capture()["summary"]["hierarchy"]["unpaired"] == 1
    m.browser("eval", "document.body.innerHTML='<h2>Title</h2>'.repeat(129);true")
    m.call("measure", expect_error=True, hierarchy=True)
    print("Verified open roots, label ownership, scope, missing AX, subtitle, price and candidate cap.")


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
