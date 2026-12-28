"""Mixed, mounted controls for large selections. Local Chrome only."""
import json
from pathlib import Path
import random
import tempfile

from chrome_mcp import m, session
from dense_cases import indexed
from neon_contracts import load

ROOT = Path("target/bulk-cases")
TASKS = {
    "edge": (["control.tabIndex"], "No control may have a positive tabIndex."),
    "over": (["attributes.data-mode"], "Every control must have data-mode equal to current."),
    "links": (["tag", "attributes.data-event"], "Only links need data-event equal to open. Ignore buttons."),
    "joint": (["tag", "control.tabIndex", "attributes.data-mode"],
              "Among buttons only, flag positive tabIndex OR data-mode equal to old, once per ID."),
    "clear": (["tag", "control.tabIndex"], "Links must have tabIndex 0. Ignore all buttons."),
    "null": (["tag", "attributes.aria-controls"], "Every button must have aria-controls present. Ignore links."),
    "missing": (["tag", "contrast.ratio"], "All links must have a CSS contrast estimate of at least 4.5. "
                "Decide uncertain if no definite violation is known but any link estimate is missing."),
    "all": (["attributes.data-state"], "Every control must have data-state equal to verified."),
}
TARGET = dict(key="mixed", selector="a,button", by="data-id",
              attributes=["data-state", "data-event", "data-mode", "aria-controls"])


def render():
    rng = random.Random(5291)
    nodes = []
    for i, key in enumerate(rng.sample(range(100000, 999999), 2000)):
        tab = 1 if i < 64 else 0
        mode = "old" if 40 <= i < 105 else "current"
        event = "legacy" if i < 1500 else "open"
        control = "" if i < 127 else f'aria-controls="panel-{key}"'
        style = 'style="opacity:.8"' if 1100 <= i < 1110 else ""
        attrs = (f'data-id="{key}" data-state="draft" data-mode="{mode}" '
                 f'data-event="{event}" tabindex="{tab}" {control} {style}')
        node = (f'<button {attrs}>Open {key}</button>' if i < 1000 else
                f'<a href="#ready" {attrs}>Open {key}</a>')
        nodes.append(node + f'<div id="panel-{key}" hidden></div>')
    rng.shuffle(nodes)
    return ('<!doctype html><meta charset="utf-8"><style>main{display:grid;grid-template-columns:repeat(8,1fr)}'
            'button,a{color:#123;background:white;font:14px Arial;height:30px}</style>'
            '<main>' + "".join(nodes) + '</main><footer id="ready"></footer>')


def cases(folder=ROOT):
    path = folder / "mixed.json"
    rows = indexed(load(path))
    assert len(rows) == 2000
    assert all(v["accessibility"]["name"] == "Open " + k for k, v in rows.items())
    bad = {name: [] for name in TASKS}
    unknown = []
    for key, row in rows.items():
        a = row["attributes"]
        link = row["tag"] == "a"
        tab = row["control"]["tabIndex"]
        contrast = row["contrast"].get("ratio")
        if link and contrast is None:
            unknown.append(key)
        flags = dict(edge=tab > 0, over=a["data-mode"] != "current",
                     links=link and a["data-event"] != "open",
                     joint=not link and (tab > 0 or a["data-mode"] == "old"),
                     clear=link and tab != 0, null=not link and a["aria-controls"] is None,
                     missing=link and contrast is not None and contrast < 4.5,
                     all=a["data-state"] != "verified")
        for name, flag in flags.items():
            if flag:
                bad[name].append(key)
    assert len(unknown) == 10
    assert {k: len(v) for k, v in bad.items()} == dict(
        edge=64, over=65, links=500, joint=105, clear=0, null=127, missing=0, all=2000)
    result = {}
    for name, (fields, task) in TASKS.items():
        gaps = sorted(unknown) if name == "missing" else []
        verdict = "reject" if bad[name] else "uncertain" if gaps else "accept"
        result["bulk-" + name] = (path, fields, task, dict(decision=verdict, keys=sorted(bad[name]), unknown=gaps))
    return result


def collect(folder=ROOT, check=None):
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        page = Path(work) / "mixed.html"
        page.write_text(render())
        with session(page.as_uri(), ready="#ready", width=1280):
            cid = m.tool("contract", fixture="mixed", state="loaded", build="head", targets=[TARGET])["contractId"]
            snapshot = m.tool("read", id=cid, full=True)
            (folder / "mixed.json").write_text(json.dumps(snapshot))
            data = cases(folder)
            if check:
                check(cid, data)


if __name__ == "__main__":
    collect()
