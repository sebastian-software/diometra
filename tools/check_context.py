"""Check frozen Chrome AX evidence on recurring and interactive elements."""
from pathlib import Path
import tempfile

from chrome_mcp import m, session


def check():
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "context.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
            <style>.action {padding:4px} #odd {padding:10px}</style>
            <h1>Context</h1>
            <button class="action" aria-expanded="false" aria-label="Open orders">Open</button>
            <button class="action" aria-expanded="false">Inbox</button>
            <button class="action" aria-expanded="false">Profile</button>
            <div style="height:1400px"></div>
            <div id="filler"></div>
            <span id="label">Account settings</span>
            <button id="odd" class="action" aria-expanded="false"
                    aria-labelledby="label">Open</button>
            <script>
            // The final control is beyond both the screenshot and the first 128 AX samples.
            document.querySelector('#filler').innerHTML = '<button>Other</button>'.repeat(130)
            </script>""")
        with session(page.as_uri(), review="--review=responsive"):
            view = m.tool("page_review")["views"][0]
            args = dict(measurementId=view["measurementId"], instrument="document")
            actions = m.tool("report", group="components", **args)["items"]
            assert [x["name"] for x in actions] == [
                "Open orders", "Inbox", "Profile", "Account settings"
            ], actions
            groups = m.tool("report", group="componentFamilies", **args)["items"]
            family = next(g for g in groups if g["class"] == "action")
            assert family["name"] == "Open orders" and family["role"] == "button", family

            def difference():
                items = m.tool("report", group="componentOutliers", **args)["items"]
                return next(i for i in items
                            if i["family"] == family["family"] and i["property"] == "padding")

            odd = difference()
            assert "ref" not in odd and odd["peerRef"] == family["ref"], odd
            assert odd["role"] == odd["peerRole"] == "button", odd
            assert (odd["name"], odd["peerName"]) == ("Account settings", "Open orders"), odd
            m.tool("release", id=view["shotId"])
            saved = difference()
            assert "peerRef" not in saved and "recapture" not in saved
            assert (saved["name"], saved["peerName"]) == ("Account settings", "Open orders"), saved


if __name__ == "__main__":
    check()
