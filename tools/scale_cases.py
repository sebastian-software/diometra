"""Local Chrome fixtures for large frozen-contract reads. No model access."""
import json
from pathlib import Path
import random
import tempfile
from time import perf_counter

from chrome_mcp import m, session
from dense_cases import indexed

ROOT = Path("target/scale-cases")
SIZES = (500, 1000, 2000)
TASKS = {
    "ten": (["attributes.data-mode"], "Every button must have data-mode equal to current."),
    "joint": (["control.disabled", "control.tabIndex"],
              "Every enabled button must have a nonnegative tabIndex. Ignore disabled buttons."),
    "clear": (["attributes.data-zone", "control.tabIndex"],
              "Every button in data-zone primary must have tabIndex 0. Other zones are exempt."),
    "union": (["control.tabIndex", "attributes.data-event"],
              "Flag every button with a positive tabIndex OR data-event equal to legacy, once per ID."),
    "null": (["attributes.aria-controls"],
             "Every disclosure button must have aria-controls present. All buttons are disclosures."),
    "unknown": (["control.disabled", "contrast.ratio"],
                "Every enabled button must have an unrounded CSS contrast estimate of at least 4.5. "
                "Decide uncertain if no definite violation is known but any enabled estimate is unavailable."),
    "mixed": (["control.disabled", "control.tabIndex", "attributes.data-event"],
              "Among enabled buttons only, flag those with a positive tabIndex OR data-event equal to legacy."),
}


def render(n):
    rng = random.Random(8127+n)
    ids = rng.sample(range(100000, 999999), n)
    order = list(range(n))
    rng.shuffle(order)
    nodes = []
    for i in order:
        key = ids[i]
        tab = -1 if i < 24 else 1 if 24 <= i < 38 else 0
        event = "legacy" if 28 <= i < 41 else "open"
        mode = "old" if 60 <= i < 70 else "current"
        zone = "primary" if i >= 45 and i % 2 else "secondary"
        controls = "" if 80 <= i < 92 else f' aria-controls="panel-{key}"'
        disabled = " disabled" if i < 18 or 31 <= i < 34 else ""
        effect = ' style="opacity:.9"' if 95 <= i < 101 else ""
        nodes.append(f'<button data-id="{key}" data-event="{event}" data-zone="{zone}" '
                     f'data-mode="{mode}" tabindex="{tab}"{controls}{disabled}{effect}>'
                     f'Open {key}</button><div hidden id="panel-{key}">Details</div>')
    return """<!doctype html><meta charset="utf-8"><style>
    main{display:grid;grid-template-columns:repeat(8,1fr);gap:4px}
    button{color:#123;background:white;font:14px Arial;height:30px}
    </style><main>""" + "".join(nodes) + "</main><footer id=ready></footer>"


def oracle(snapshot, kind):
    """Grade independently from the raw rows, without using the predicate engine."""
    bad, unknown = [], []
    for key, row in indexed(snapshot).items():
        a, c = row["attributes"], row["control"]
        tab, enabled = c["tabIndex"], not c["disabled"]
        if kind == "ten":
            fail = a["data-mode"] != "current"
        elif kind == "joint":
            fail = enabled and tab < 0
        elif kind == "clear":
            fail = a["data-zone"] == "primary" and tab != 0
        elif kind in ("union", "mixed"):
            fail = (enabled or kind == "union") and (tab > 0 or a["data-event"] == "legacy")
        elif kind == "null":
            fail = a["aria-controls"] is None
        elif kind == "unknown":
            ratio = row["contrast"].get("ratio")
            if enabled and ratio is None:
                unknown.append(key)
            fail = enabled and ratio is not None and ratio < 4.5
        else:
            raise ValueError(kind)
        if fail:
            bad.append(key)
    return dict(decision="reject" if bad else "uncertain" if unknown else "accept",
                keys=sorted(bad), unknown=sorted(unknown))


def validate(snapshot, n):
    assert len(indexed(snapshot)) == n
    assert all(r["accessibility"]["name"] == "Open "+k for k, r in indexed(snapshot).items())
    for kind, count in dict(ten=10, joint=6, clear=0, union=17, null=12, unknown=0, mixed=14).items():
        result = oracle(snapshot, kind)
        assert len(result["keys"]) == count, (kind, result)
        assert len(result["unknown"]) == (6 if kind == "unknown" else 0)


def collect(dest, check=None):
    dest.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        page = Path(work)/"list.html"
        for n in SIZES:
            page.write_text(render(n))
            with session(page.as_uri(), ready="#ready", width=1280):
                target = dict(key="list", selector="button", by="data-id",
                              attributes=["data-mode", "data-event", "data-zone", "aria-controls"])
                start = perf_counter()
                cid = m.tool("contract", fixture="disclosures", state="loaded", build="head",
                             targets=[target])["contractId"]
                elapsed = round(1000*(perf_counter()-start), 1)
                snapshot = m.tool("read", id=cid, full=True)
                validate(snapshot, n)
                path = dest/f"{n}.json"
                path.write_text(json.dumps(snapshot))
                (dest/f"{n}-time.json").write_text(json.dumps(dict(captureMs=elapsed)))
                print(n, elapsed, "ms", path.stat().st_size, "bytes", flush=True)
                if check:
                    check(path, cid, n)


if __name__ == "__main__":
    collect(ROOT)
