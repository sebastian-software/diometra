"""Regression cases for horizontal overhangs and inline heading actions."""
from pathlib import Path
import tempfile

from chrome_mcp import m, session


def check():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "edges.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
        <style>
        body,h1,h2,p {margin:0}
        header {width:240px;font:16px/28px sans-serif}
        h2 {display:inline;font-size:22px}
        header + p {margin-top:20px}
        main {display:flex;justify-content:flex-end}
        main a {width:40px}
        @media(min-width:700px){main{min-width:50rem}}
        .overlap {margin-top:-10px}
        </style>
        <h1>Overview</h1>
        <main><a href="#a" style="visibility:hidden">hidden</a>
        <a href="#b">home</a><a href="#c">help</a><a href="#d">login</a></main>
        <header><h2>Long heading<br>title</h2><span><span>[</span><a href="#e">edit</a><span>]</span></span></header>
        <p>Body</p>
        <header><h2>Long heading<br>two</h2><a href="#x">edit</a></header>
        <p class="overlap">Overlapping text</p>""")
        with session(page.as_uri(), width=900, review="--review=responsive"):
            desktop, _ = m.tool("page_review")["views"]
            headings = m.tool("report", measurementId=desktop["measurementId"],
                              instrument="rhythm", group="heading")["items"]
            first, second = [row["facts"] for row in headings if row["tag"] == "h2"]
            assert first["inlineAction"]["tag"] == "span" and first["inlineAction"]["inline"], first
            assert first["following"]["tag"] == "p" and not first["following"]["inline"], first
            assert first["headingToBody"] >= 20, first
            assert second["inlineAction"]["tag"] == "a" and second["headingToBody"] < 0, second
            before, after = m.tool("boundary", **desktop["breakpoints"]["capture"])["views"]
            assert "overflowX" not in before
            scan = after["overflowX"]
            assert scan["controlsObserved"] == 3 and not scan["controlsLimited"], scan
            assert [(item["text"], item["state"]) for item in scan["offscreenControls"]] == [
                ("home", "partial"), ("help", "outside"), ("login", "outside")], scan
            partial = scan["offscreenControls"][0]
            assert partial["ref"] == f"s{after['shotId']}e{partial['element']}"
            item = scan["items"][0]
            assert item["cascadeStatus"] == "declared", item
            assert item["declarations"]["min-width"]["winnerStatus"] == "matched", item
            assert m.tool("read", id=after["shotId"])["overflowX"] == scan


if __name__ == "__main__":
    check()
