"""Run paired UI reviews through the same MCP tools an agent can call."""
from html import escape
import json
from pathlib import Path

import bench_header as m
from chrome_mcp import session

ROOT = Path("examples/review").resolve()
OUTPUT = Path("target/review-cases")


def save(name, value):
    path = OUTPUT / name
    if isinstance(value, bytes):
        path.write_bytes(value)
    else:
        path.write_text(json.dumps(value, indent=2) + "\n")


def inspect(shot, x, y, tag, fields, source="snapshot"):
    sid = shot["shotId"]
    hit = m.tool("locate", shotId=sid, x=x, y=y)
    element, = [c["element"] for c in hit["candidates"] if c["tag"] == tag]
    result = m.tool("inspect", shotId=sid, element=element, source=source, fields=fields)
    assert result["source"] == source and not result["unavailable"], result
    return result


def layout(case, prefix, fixed):
    spacing = case == "spacing"
    if spacing:
        topic, group, target, reason = "rhythm", "labelledBy", "#access", "group-gap-inversion"
    else:
        topic, group, target, reason = "wrapping", "all", "#exhibit", "many-heading-lines"
    sizes = [[390, 540], [960, 540]]
    views = m.tool("views", sizes=sizes)["views"]
    assert len(views) == len(sizes)
    for (width, height), view in zip(sizes, views):
        sid, mid = view["shotId"], view["measurementId"]
        assert (view["width"], view["height"]) == (width, height)
        name = f"{prefix}-{width}"
        save(name + ".png", m.tool("read", id=sid)["png"])
        report = m.tool("report", measurementId=mid, instrument=topic, group=group)
        hints = m.tool("attention", measurementId=mid, shotId=sid, topics=[topic])
        save(name + ".json", dict(view=view, report=report, attention=hints))
        row, = report["items"]
        assert row["selector"] == target and "attention" not in row, row
        x, y, w, h = row["rect"]
        result = inspect(view, x + w / 2, y + h / 2, row["tag"], ["geometry", "css:font-size"])
        save(name + "-inspection.json", result)
        assert result["data"]["geometry"] == dict(x=x, y=y, width=w, height=h), result
        expected = [(reason, target)] if not fixed and (spacing or width == 390) else []
        assert [(a["reason"], a["evidence"]["selector"]) for a in hints["items"]] == expected, hints
        for hint in hints["items"]:
            crop = m.tool("crop", **hint["crop"])
            region = crop["sourcePixels"]
            assert region["x"] <= x and region["y"] <= y
            assert region["x"] + region["width"] >= x + w
            assert region["y"] + region["height"] >= y + h
            save(name + "-context.png", crop["png"])
        facts = row["facts"]
        if spacing:
            assert facts["previous"]["selector"] == "#hours" and facts["section"]["selector"] == "#visit"
            assert facts["beforeGroup"] == (40 if fixed else 4) and facts["headingToBody"] == 16, facts
            caption = f'{facts["beforeGroup"]:g} px between sections · {facts["headingToBody"]:g} px below the heading'
        else:
            assert not facts["hardBreak"] and not facts["truncated"]
            assert facts["lines"] is not None
            if width == 390:
                assert facts["lines"] == (2 if fixed else 4), facts
                assert facts["fontSize"] == (34 if fixed else 66)
                caption = f'{facts["lines"]} lines · {facts["fontSize"]:g} px type'
            else:
                assert facts["fontSize"] == 66 and facts["lines"] <= 2, facts
            assert result["data"]["css"]["font-size"] == f'{facts["fontSize"]:g}px'
    return caption, prefix + "-390"


def keyboard(case, prefix, fixed):
    shot = m.tool("screenshot", selector="main")
    save(prefix + ".png", shot["png"])
    if case == "label":
        result = inspect(shot, shot["width"] // 2, shot["height"] - 50, "input",
                         ["labels:attention", "accessibility"], source="live")
        save(prefix + ".json", result)
        assert result["matchesShotViewport"]
        labels = result["data"]["labels"]
        assert labels["target"] == "#contact >>> #email", labels
        name = result["data"]["accessibility"]["name"]
        assert name == ("Email" if fixed else ""), labels
        assert labels["comparison"]["status"] == ("contains" if fixed else "no-visible-text")
        expected = [] if fixed else [{"reason": "unnamed-textbox"}]
        assert labels["attention"]["items"] == expected, labels
        return f'Accessible name · {name or "(empty)"}', prefix

    path = m.tool("tab_order", steps=3, annotate=True, attention=True)
    save(prefix + ".json", path)
    assert path["stop"] == "limit" and path["coverage"] == "partial"
    order = [s["selector"] for s in path["steps"][1:]]
    assert order == (["#date", "#tickets", "#next"] if fixed else ["#tickets", "#date", "#next"]), order
    expected = [] if fixed else [dict(step=2, reason="visual-backtrack")]
    assert path["attention"]["items"] == expected, path
    image, = path["images"]
    assert image["annotated"]
    crop = m.tool("crop", shotId=image["shotId"],
                  region=dict(x=0, y=0, width=shot["width"], height=shot["height"]))
    save(prefix + "-path.png", crop["png"])
    names = [s["accessibility"]["name"] for s in path["steps"][1:]]
    return " → ".join(names), prefix + "-path"


def compare(case, title, explanation):
    figures = []
    for variant in ("before", "after"):
        fixed = variant == "after"
        url = (ROOT / (case + ".html")).as_uri() + ("?fixed" if fixed else "")
        prefix = case + "-" + variant
        print("Checking", prefix, flush=True)
        with session(url, ready="body[data-ready]", width=580):
            if case in ("spacing", "heading"):
                caption, stem = layout(case, prefix, fixed)
            else:
                caption, stem = keyboard(case, prefix, fixed)
        evidence = prefix if case == "tabs" else stem
        figures.append(f'<figure><figcaption><b>{variant.title()}</b> {escape(caption)}</figcaption>'
                       f'<img src="{stem}.png" alt="{escape(title)} · {variant}">'
                       f'<a href="{evidence}.json">Measurement JSON</a></figure>')
    # Compare controls from the same Chrome run. Never pin raster output across OS versions.
    if case != "spacing":
        suffix = "-960.png" if case == "heading" else ".png"
        assert (OUTPUT / (case + "-before" + suffix)).read_bytes() == (
            OUTPUT / (case + "-after" + suffix)).read_bytes(), case
    return f'<section><h2>{title}</h2><p>{explanation}</p><div>{"".join(figures)}</div></section>'


if __name__ == "__main__":
    OUTPUT.mkdir(exist_ok=True, parents=True)
    sections = [
        compare("spacing", "Section spacing", "Only the space above Getting here changes. Both views are 390 px wide."),
        compare("heading", "Heading wrap", "At 390 px the title uses a smaller type size. At 960 px the images match."),
        compare("tabs", "Tab order", "The controls stay put. Numbers show where each of three Tab presses lands."),
        compare("label", "Field label", "The images match. Associating the label inside the shadow root changes the name Chrome exposes."),
    ]
    template = (ROOT / "report.html").read_text()
    (OUTPUT / "index.html").write_text(template.replace("<!-- cases -->", "\n".join(sections)))
    print("Verified four before and after pairs. Open", OUTPUT / "index.html")
