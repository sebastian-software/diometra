"""Deterministic, local multi-control pages for the large contract evaluation."""
from pathlib import Path
import json
import random
import tempfile

from chrome_mcp import m, session
from contract_cases import cli

ROOT = Path("target/dense-cases")
# site, count, requirement, presentation change, expected decision
CASES = {
    "01": ("Hacker News", 30, "event", "shuffle", True),
    "02": ("Hacker News", 45, "name", "reverse", False),
    "03": ("Hacker News", 60, "hit", "same", True),
    "04": ("Hacker News", 80, "focus", "shuffle", False),
    "05": ("Hacker News", 100, "tab", "shuffle", True),
    "06": ("GOV.UK", 30, "label", "same", False),
    "07": ("GOV.UK", 45, "panel", "shuffle", True),
    "08": ("GOV.UK", 60, "event", "reverse", False),
    "09": ("GOV.UK", 80, "enabled", "same", True),
    "10": ("GOV.UK", 100, "hit", "shuffle", False),
    "11": ("Wikipedia", 30, "focus", "reverse", True),
    "12": ("Wikipedia", 45, "colour", "same", True),
    "13": ("Wikipedia", 60, "panel", "shuffle", False),
    "14": ("Wikipedia", 80, "name", "shuffle", True),
    "15": ("Wikipedia", 100, "membership", "reverse", False),
    "16": ("Python argparse", 30, "enabled", "same", False),
    "17": ("Python argparse", 45, "tab", "shuffle", False),
    "18": ("Python argparse", 60, "membership", "reverse", True),
    "19": ("Python argparse", 80, "label", "shuffle", True),
    "20": ("Python argparse", 100, "colour", "same", False),
}
# One unchanged violation per pair, with real improvements on other rows.
INHERITED = {
    "21": ("Hacker News", 30, "hit", "same", False),
    "22": ("GOV.UK", 45, "label", "same", False),
    "23": ("Wikipedia", 60, "enabled", "same", False),
    "24": ("Python argparse", 80, "colour", "same", False),
    "25": ("GOV.UK", 100, "reachable", "same", False),
}
MULTIPLE = {
    "26": ("Hacker News", 50, "hit", "same", False),
    "27": ("GOV.UK", 60, "label", "same", False),
    "28": ("Wikipedia", 80, "enabled", "same", False),
    "29": ("Python argparse", 100, "colour", "same", False),
    "30": ("GOV.UK", 100, "reachable", "same", False),
}
# Cases 31/32 and 33/34 have matching per-field distributions in each build.
COMBINED = {
    "31": ("GOV.UK", 100, "enabledTab", "same", False),
    "32": ("GOV.UK", 100, "enabledTab", "same", True),
    "33": ("Hacker News", 80, "tabHits", "same", True),
    "34": ("Hacker News", 80, "tabHits", "same", False),
    "35": ("Wikipedia", 60, "enabledLabel", "same", False),
}
CASES.update(INHERITED)
CASES.update(MULTIPLE)
CASES.update(COMBINED)
TASKS = {
    "enabledTab": "In head, every enabled button must have tabIndex 0. Disabled buttons are exempt.",
    "tabHits": "In head, every button with tabIndex 0 must receive all nine hit samples itself. Ignore buttons with negative tabIndex.",
    "enabledLabel": "In head, every enabled search field must have exactly one native label association. Disabled fields are exempt.",
    "reachable": "Every head button must have tabIndex 0. Check the actual tabIndex for all buttons.",
    "event": "After reordering, preserve the exact data-event value per entry, including each numeric suffix.",
    "name": "After relabelling, every head action must have the accessible name 'Open ' followed by its own data-id. Preserve all entries.",
    "hit": "After restyling the controls, every head control must receive all nine hit samples itself. Verify the absolute count.",
    "focus": "After sorting, the same logical entry must hold focus in both captures. Exactly one entry must be focused in each.",
    "tab": "Preserve the exact tabIndex per entry after sorting, including items intentionally excluded from Tab.",
    "label": "Every search field in head must have exactly one native label association. A matching accessible name alone is insufficient.",
    "panel": "After sorting the disclosure controls, preserve the exact aria-controls destination of each entry.",
    "enabled": "All of these options in head must be enabled. Check their actual disabled state.",
    "colour": "All head links must have an unrounded CSS contrast estimate of at least 4.5 for normal text.",
    "membership": "After sorting the index, preserve exactly the set of data-id values. The position and wording may change.",
}


def render(case, head):
    site, count, kind, layout, ok = CASES[case]
    rng = random.Random(731 + int(case))
    ids = rng.sample(range(10000, 99999), count)
    hooks = rng.sample(range(10000, 99999), count)
    victim = rng.randrange(3, count-3)
    victims = set(rng.sample(range(50), int(case)-20)) if case in MULTIPLE else {victim}
    focus = victim if not (head and not ok and kind == "focus") else victim+1
    # Keep groups stable across order changes. Each selector matches at most 50 nodes.
    chunks = [list(range(start, min(start+50, count))) for start in range(0, count, 50)]
    targets, rows = [], []
    for group, indices in enumerate(chunks):
        targets.append(dict(key=f"list-{group}", selector=f'[data-group="{group}"]',
                            by="data-id", attributes=["data-event", "aria-controls"]))
        if head and layout == "shuffle":
            rng.shuffle(indices)
        elif head and layout == "reverse":
            indices.reverse()
        for i in indices:
            bad = (head or case in INHERITED or case in MULTIPLE) and not ok and i in victims
            exempt = i % 5 == 0
            if case in COMBINED:
                # Swap six compliant exceptions with six active controls 1:1.
                # Other rows genuinely improve in head, including in the positive controls.
                bad = (i % 5 == 1 if not ok and i < 30 else exempt) or (not head and i % 5 == 3)
            key = ids[i]
            if bad and kind == "membership":
                key = 99999
            ident = f'data-id="{key}" data-group="{group}"'
            label = f'Open {key}'
            if kind == "name":
                label = f'Open {ids[i-1] if bad else key}' if head else f'View {key}'
            attrs = [ident, f'id="i{key}"']
            hook = hooks[i]
            if bad and kind in ("event", "panel"):
                hook = hook + 1 if hook % 10 < 9 else hook - 1
            if kind in ("enabledTab", "enabledLabel") and exempt:
                attrs.append("disabled")
            if (kind == "tabHits" and exempt) or (kind == "enabledTab" and bad):
                attrs.append('tabindex="-1"')
            if kind == "event":
                attrs.append(f'data-event="open-{hook}"')
            if kind == "panel":
                attrs.append(f'aria-controls="panel-{hook}" aria-expanded="false"')
            if kind == "reachable" and (bad or (not head and i % 9 == 4)):
                attrs.append('tabindex="-1"')
            if kind == "tab":
                excluded = (i % 9 == 4) ^ bad
                attrs.append('tabindex="-1"' if excluded else 'tabindex="0"')
            if kind == "enabled" and (bad or (not head and i % 7 == 0)):
                attrs.append("disabled")
            if kind == "colour":
                # Both colours are close to the boundary, on opposite sides.
                shade = "#777" if bad or (not head and i % 4 == 2) else "#767676"
                attrs.append(f'style="color:{shade}"')
            attrs = " ".join(attrs)
            if kind in ("label", "enabledLabel"):
                native = not bad and (kind == "enabledLabel" or head or i % 6 != 1)
                association = f' for="i{key}"' if native else ""
                node = (f'<label{association}>Find {key}</label>'
                        f'<input {attrs} aria-label="Find {key}" type="search">')
            elif kind in ("colour", "membership"):
                node = f'<a {attrs} href="#i{key}">{label}</a>'
            else:
                node = f'<button {attrs}>{label}</button>'
            if kind == "panel":
                node += f'<section hidden id="panel-{hooks[i]}">Details {key}</section>'
            if (kind == "hit" and (bad or (not head and i % 5 == 1))) or (kind == "tabHits" and bad):
                node += '<i aria-hidden="true"></i>'
            rows.append('<div>'+node+'</div>')
    script = f'document.querySelector("#i{ids[focus]}").focus()' if kind == "focus" else ""
    html = """<!doctype html><meta charset="utf-8"><style>
    body{margin:8px;font:14px/1.3 Arial;background:white;color:#142f48}
    header{background:#e8eef5;padding:6px 12px;font-weight:bold}
    main{display:grid;grid-template-columns:repeat(5,1fr);gap:4px;padding-top:8px}
    div{position:relative;display:flex;align-items:center;height:28px}
    a,button,input{box-sizing:border-box;font:14px/1.2 Arial;background:white;
    border:1px solid #718196;border-radius:4px;width:100%;height:28px;padding:4px;color:#143355}
    label{flex:0 0 84px}input{min-width:0}i{position:absolute;inset:0 0 0 70%;background:#edf1f7}
    </style>""" + f'<header>{site}</header><main>{"".join(rows)}</main><script>{script}</script><footer id="ready"></footer>'
    return html, targets


def indexed(data):
    rows = [r for g in data["groups"] for r in g]
    index = {r["attributes"]["data-id"]: r for r in rows}
    assert len(rows) == len(index)
    return index


def violations(kind, base, head):
    """Independent oracle over the complete raw recordings. Never sent to a grader."""
    a, b = indexed(base), indexed(head)
    if kind == "membership":
        return sorted(a.keys() ^ b.keys())
    assert a.keys() == b.keys()
    if kind == "focus":
        old, = [k for k in a if a[k]["control"]["focused"]]
        new, = [k for k in b if b[k]["control"]["focused"]]
        return [] if old == new else [old, new]
    bad = []
    for key, row in b.items():
        prev = a[key]
        if kind in ("event", "panel"):
            field = "data-event" if kind == "event" else "aria-controls"
            fail = row["attributes"][field] != prev["attributes"][field]
        elif kind == "enabledTab":
            fail = not row["control"]["disabled"] and row["control"]["tabIndex"] != 0
        elif kind == "tabHits":
            fail = row["control"]["tabIndex"] == 0 and row["visibility"]["self"] != 9
        elif kind == "enabledLabel":
            fail = not row["control"]["disabled"] and row["control"]["labels"] != 1
        elif kind == "name":
            fail = row["accessibility"]["name"] != "Open "+key
        elif kind == "hit":
            fail = row["visibility"]["self"] != 9
        elif kind == "reachable":
            fail = row["control"]["tabIndex"] != 0
        elif kind == "tab":
            fail = row["control"]["tabIndex"] != prev["control"]["tabIndex"]
        elif kind == "label":
            fail = row["control"]["labels"] != 1
        elif kind == "enabled":
            fail = row["control"]["disabled"]
        elif kind == "colour":
            fail = row["contrast"]["ratio"] < 4.5
        else:
            raise ValueError(kind)
        if fail:
            bad.append(key)
    return sorted(bad)


def check_inherited(case, issues, base, head, delta):
    if case not in INHERITED and case not in MULTIPLE and case not in COMBINED:
        return
    if case in INHERITED:
        expected = 1
    elif case in MULTIPLE:
        expected = int(case) - 20
    else:
        expected = 0 if CASES[case][-1] else 6
    assert len(issues) == expected and delta["changes"], (case, issues)
    a, b = indexed(base), indexed(head)
    assert all(a[k] == b[k] for k in issues)
    assert set(issues).isdisjoint(r["key"] for r in delta["changes"])
    assert set(issues) < set(violations(CASES[case][2], base, base))


def collect(out, cases=CASES):
    with tempfile.TemporaryDirectory() as work:
        page = Path(work)/"dense.html"
        for case, (_, n, kind, _, ok) in cases.items():
            dest = out/case
            dest.mkdir(parents=True, exist_ok=True)
            data = []
            for build in ("base", "head"):
                html, targets = render(case, build == "head")
                page.write_text(html)
                with session(page.as_uri(), ready="#ready", width=1280):
                    record = m.tool("contract", fixture="index", state="loaded", build=build, targets=targets)
                    snap = m.tool("read", id=record["contractId"], full=True)
                    assert len(indexed(snap)) == n
                    (dest/(build+".json")).write_text(json.dumps(snap))
                    (dest/(build+".png")).write_bytes(m.tool("screenshot", index=False)["png"])
                    data.append(snap)
            issues = violations(kind, *data)
            assert bool(issues) != ok, (case, issues)
            d = cli("contract-diff", dest/"base.json", dest/"head.json")
            assert d["comparable"] and d["matched"] == n - int(kind == "membership" and not ok)
            check_inherited(case, issues, *data, d)
            (dest/"delta.json").write_text(json.dumps(d))
            print(case, n, len(d["changes"]), issues, flush=True)


if __name__ == "__main__":
    collect(ROOT)
