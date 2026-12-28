"""Small multi-field inspect calls fit one reply and keep the original evidence."""
import json
from pathlib import Path
import tempfile

from chrome_mcp import m, session


def check():
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "batch.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
            <style>
            input {display:block;width:200px;height:24px;
              font-family:Arial,Helvetica,Verdana,Tahoma,Georgia,system-ui,sans-serif}
            </style>
            <h1>Batch</h1>""" + "".join(
                f'<label for="q{i}">Search {i}</label><input id="q{i}">'
                for i in range(6)))
        with session(page.as_uri(), width=900, review="--review"):
            view, = m.tool("page_review")["views"]
            controls = m.tool("inspect", selector="input", limit=6,
                              fields=["geometry"])["data"]["items"]
            refs = []
            for item in reversed(controls):
                rect = item["geometry"]
                hits = m.tool("locate", shotId=view["shotId"], x=rect["x"]+5, y=rect["y"]+5)
                refs.append(next(h["ref"] for h in hits["candidates"] if h["tag"] == "input"))
            assert len(set(refs)) == 6
            common = ["geometry", "accessibility", "layout", "css:display"]
            for source, targets, extra in [
                ("live", refs[:5], ["labels"]),
                ("live", refs, ["typography", "contrast", "visibility"]),
            ]:
                result = m.tool("inspect", refs=targets, source=source, fields=common+extra)
                rows = result["data"]["items"]
                assert [r["ref"] for r in rows] == targets and "page" not in result, result
                assert len(json.dumps(result, ensure_ascii=False, separators=(",", ":")).encode()) <= 6656
                assert result["details"] == {"tool":"read", "id":result["inspectionId"], "offset":0}
                original = m.tool("read", id=result["inspectionId"], full=True)
                assert "compactFields" not in original and "details" not in original
                first = m.tool("read", id=result["inspectionId"], offset=0)
                assert first["data"]["items"] == original["data"]["items"][:first["page"]["returned"]]
                for i, row in enumerate(rows):
                    detail = original["data"]["items"][i]
                    assert row["accessibility"]["name"] == f"Search {5-i}"
                    for field in detail.keys() - set(result["compactFields"]):
                        assert detail[field] == row[field]
                    if "labels" in extra:
                        assert row["labels"]["comparison"] == detail["labels"]["comparison"]
                        assert detail["labels"]["accessible"]["sources"]
                    else:
                        assert row["typography"]["font-size"] == detail["typography"]["font-size"]
                        assert row["contrast"] == detail["contrast"] and row["visibility"] == detail["visibility"]


if __name__ == "__main__":
    check()
