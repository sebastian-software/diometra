"""Selector replay resolves a fresh live target and always restores the viewport."""
from pathlib import Path
import tempfile

from chrome_mcp import m, session


def check():
    with tempfile.TemporaryDirectory() as folder:
        page = Path(folder) / "menu.html"
        page.write_text("""<!doctype html><meta charset="utf-8">
            <style>
            #menuToggler { display: none }
            @media (max-width: 500px) { #menuToggler { display: block; width: 40px } }
            </style>
            <h1>Help</h1>
            <input id="menuToggler" type="checkbox">
            <label for="menuToggler">Menu</label>""")
        query = dict(selector="#menuToggler", source="live", atShotViewport=True,
                     fields=["geometry", "accessibility", "labels"])
        with session(page.as_uri(), width=900, review="--review=responsive"):
            _, mobile = m.tool("page_review")["views"]
            query["shotId"] = mobile["shotId"]

            def current():
                return m.tool("inspect", selector="h1", fields=["geometry"])["viewport"]

            original = current()
            result = m.tool("inspect", **query)
            assert result["source"] == "live" and result["matchesShotViewport"]
            assert result["shotIdentity"] == "unverified" and "ref" not in result["data"]
            assert result["viewport"]["width"] < 500 < original["width"]
            assert result["data"]["geometry"]["width"] == 40
            assert result["data"]["accessibility"]["name"] == "Menu"
            assert result["data"]["labels"]["comparison"]["text"] == "Menu"
            assert current() == original
            many = m.tool("inspect", limit=2, **query)
            assert many["shotIdentity"] == "unverified"
            assert many["data"]["items"][0]["geometry"]["width"] == 40
            assert current() == original
            for change in (dict(selector="#absent"), dict(selector="input, h1"),
                           dict(source="snapshot"), dict(atShotViewport=False), dict(element=0)):
                m.call("inspect", **(query | change), expect_error=True)
                assert current() == original
            m.tool("release", id=query["shotId"])
            m.call("inspect", **query, expect_error=True)
        with session(page.as_uri(), width=900, review="--review"):
            query["shotId"] = m.tool("page_review")["views"][0]["shotId"]
            m.call("inspect", **query, expect_error=True)


if __name__ == "__main__":
    check()
