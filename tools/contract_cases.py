"""Local, deterministic reductions of four public reviews. Never label versions in the DOM."""
from pathlib import Path
import json
import subprocess
import tempfile

from chrome_mcp import session, m

# The answer key stays local. The model receives only the task and rendered evidence.
CASES = {
    "news-login": ("Hacker News", "At the tablet breakpoint, remove horizontal scrolling and keep login reachable in the header.", False),
    "news-votes": ("Hacker News", "Make each vote link identifiable by its story to assistive technology. Preserve the mapping to each story after sorting.", True),
    "news-search": ("Hacker News", "Give the footer search a native label and preserve the existing form submission parameters.", True),
    "gov-label": ("GOV.UK", "Make the visible Search GOV.UK label agree with the accessible name. The visible label must still target the search input.", False),
    "gov-filter": ("GOV.UK", "In the expanded Filter and sort state, expose the correct expansion state and keep the panel and filter field available.", True),
    "gov-submit": ("GOV.UK", "Enlarge the small Apply filters button. Preserve the existing form and analytics hooks.", False),
    "wiki-search": ("Wikipedia", "Keep keyboard focus on the search field after the suggestions widget initializes. Preserve the suggestions for the seeded query.", False),
    "wiki-colour": ("Wikipedia", "Raise normal text contrast of the Parasports link to at least 4.5 in both supplied themes without changing font size.", True),
    "wiki-citations": ("Wikipedia", "Give citation return links distinct accessible names identifying their numbered references. Preserve all references.", True),
    "docs-colour": ("Python argparse", "Raise normal text contrast of the optparse code link to at least 4.5 in light and dark themes. Preserve text size.", False),
    "docs-skip": ("Python argparse", "After following the skip link and pressing Tab, focus should be on the source link inside the main content. Preserve normal tab navigation.", True),
    "docs-menu": ("Python argparse", "Remove horizontal overflow around the navigation breakpoint. Keep the menu visible and keyboard reachable at both widths.", False),
}


def conditions(case):
    if case.endswith("colour"):
        return [(800, "light"), (800, "dark")]
    if case == "news-login":
        return [(750, "default"), (751, "default")]
    if case == "docs-menu":
        return [(1023, "default"), (1024, "default")]
    return [(640 if case.startswith("gov-") else 800, "default")]


def render(case, head, state):
    targets = []

    def watch(key, selector, *attributes, by=None):
        target = dict(key=key, selector=selector, attributes=list(attributes))
        if by:
            target["by"] = by
        targets.append(target)

    brand = CASES[case][0]
    colour = {"Hacker News": "#ff6600", "Wikipedia": "#eaecf0",
              "GOV.UK": "#164377", "Python argparse": "#345574"}[brand]
    ink = "black" if brand in ("Hacker News", "Wikipedia") else "white"
    css = f"""body{{margin:8px;font:16px/1.5 Arial;background:white;color:#172131}}
        header{{background:{colour};color:{ink};padding:8px;font-weight:bold}}
        button,input,select{{font:inherit}} a{{color:#0645ad}} main,form,section{{margin-top:12px}}"""
    js = ""
    if case == "news-login":
        watch("login", "#login")
        css += """@media(min-width:751px){main{min-width:796px}}
            main{position:relative} #login{position:absolute;right:6px;width:32px}"""
        if head:
            css += "section{overflow-x:hidden}"
        body = '<section><main><a id="login" href="#login">login</a>new | past | comments | ask | show | jobs | submit</main></section>'
    elif case in ("news-votes", "wiki-citations"):
        votes = case == "news-votes"
        watch("vote" if votes else "return", "a", by="data-id")
        entries = [(42, "Browser layout"), (15, "Interface design"), (27, "Type systems")]
        if votes and head:
            entries.reverse()
        body = "<main>"
        for n, title in entries:
            label = f"Upvote {title}" if votes else f"Return to reference {n}"
            attr = f'aria-label="{label}"' if head else ""
            body += (f'<p><a data-id="{n}" href="#item{n}" {attr}><span aria-hidden="true">'
                     f'{"▲" if votes else "↑"}</span></a> {title} [{n}]</p>')
        body += "</main>"
    elif case in ("news-search", "gov-label"):
        watch("query", "input", "name", "type")
        watch("form", "form", "method")
        if case == "news-search":
            label = '<label for="q">Search:</label>' if head else "Search:"
            attribute = ""
        else:
            label = ('<span>Search GOV.UK</span>' if head else
                     '<label for="q">Search <span style="position:absolute;clip-path:inset(50%)">all content on </span>GOV.UK</label>')
            attribute = 'aria-label="Search GOV.UK"' if head else ""
        body = f'<form method="get">{label} <input id="q" name="keywords" type="search" {attribute}></form>'
    elif case == "gov-filter":
        watch("trigger", "button", "aria-controls")
        watch("panel", "#filters", "id")
        watch("filter", "select", "name")
        expanded = str(head).lower()
        body = (f'<main><button aria-controls="filters" aria-expanded="{expanded}">Filter and sort</button>'
                '<section id="filters" aria-label="Filters"><label>Type <select name="type"><option>All</option></select></label></section></main>')
    elif case == "gov-submit":
        watch("submit", "button", "name", "data-event")
        watch("filter", "input", "name")
        attrs = '' if head else 'name="apply" data-event="apply-filter"'
        height = 48 if head else 27
        body = ('<form><label>Topic <input name="topic"></label>'
                f'<p><button style="height:{height}px" {attrs}>Apply filters</button></p></form>')
    elif case == "wiki-search":
        watch("query", "input", "aria-controls")
        watch("suggestions", "#results", "id")
        body = ('<form><input type="search" aria-label="Search Wikipedia" value="Web" aria-controls="results">'
                '<ul id="results" role="listbox"><li role="option">Web accessibility</li></ul></form>')
        js = "const q=document.querySelector('input');q.focus();"
        js += ("document.querySelector('ul').hidden=true" if head else
               "q.replaceWith(q.cloneNode(true))")
    elif case.endswith("colour"):
        watch("link", "a")
        wiki = case == "wiki-colour"
        label = "Parasports" if wiki else "optparse"
        bg = "#222222" if state == "dark" else ("#ddddff" if wiki else "#d6d6d6")
        fg = "#9ce0ff" if state == "dark" else ("#3366cc" if wiki else "#0072aa")
        if head and (not wiki or state == "light"):
            fg = "#00406c"
        font = "bold 14.784px Arial" if wiki else "15.44px monospace"
        body = f'<main style="background:{bg};padding:12px"><a style="color:{fg};font:{font}" href="#more">{label}</a></main>'
    elif case == "docs-skip":
        watch("skip", "#skip")
        watch("nav", "nav a")
        watch("source", "main a")
        destination = "content" if head else "top"
        body = (f'<a id="skip" href="#{destination}">Skip to content</a><nav id="top"><a href="#index">Index</a></nav>'
                '<main id="content"><a href="#source">Lib/argparse.py</a></main>')
        js = "document.querySelector('#skip').click()"
    elif case == "docs-menu":
        watch("menu", "button")
        css += '@media(max-width:1023px){button{margin-left:1000px}}'
        if head:
            css += '@media(max-width:1023px){button{display:none}}'
        body = '<main><button>Menu</button><h2>argparse</h2></main>'
    else:
        raise ValueError(case)
    html = (f'<!doctype html><meta charset="utf-8"><style>{css}</style><header>{brand}</header>'
            f'{body}<script>{js}</script><footer id="ready"></footer>')
    return html, targets


def cli(*args):
    return json.loads(subprocess.check_output([m.exe, *args]))


def collect(out):
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        page = Path(work)/"index.html"
        for case in CASES:
            for width, state in conditions(case):
                folder = out/case/f"{width}-{state}"
                folder.mkdir(parents=True, exist_ok=True)
                for build in ("base", "head"):
                    html, targets = render(case, build == "head", state)
                    page.write_text(html)
                    plan = dict(fixture=case, state=state, build=build, targets=targets)
                    with session(page.as_uri(), ready="#ready", width=width):
                        if case == "docs-skip":
                            m.tool("focus", key="Tab")
                        snap = m.tool("contract", **plan)
                        data = m.tool("read", id=snap["contractId"], full=True)
                        assert data["environment"]["width"] == width, (case, data["environment"])
                        (folder/(build+".json")).write_text(json.dumps(data))
                        (folder/(build+".png")).write_bytes(m.tool("screenshot", index=False)["png"])
                delta = cli("contract-diff", folder/"base.json", folder/"head.json")
                assert delta["comparable"], (case, delta)
                (folder/"delta.json").write_text(json.dumps(delta))
                print(case, width, state, len(delta["changes"]), flush=True)


if __name__ == "__main__":
    collect(Path("target/contract-cases"))
