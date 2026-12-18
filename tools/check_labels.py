"""Exercise the label example with the existing Diometra tools in a disposable tab."""
import json
from pathlib import Path
import subprocess

import bench_header as m


def live():
    m.browser("set", "viewport", "640", "480")
    m.browser("eval", Path("examples/labels.js").read_text())
    target = "#contact >>> #email"

    def inspect():
        return m.tool("inspect", selector=target, fields=["accessibility", "geometry", "labels"])

    cli = json.loads(subprocess.check_output([m.exe, "inspect", m.session, target, "labels:attention"]))
    assert cli["labels"]["attention"]["items"] == [{"reason": "label-name-mismatch"}]
    before = inspect()
    labels = before["data"]["labels"]
    assert labels["comparison"]["status"] == "mismatch", labels
    assert labels["comparison"]["text"] == "Email"
    assert "attention" not in labels
    first = m.tool("screenshot", selector="#contact")
    assert before["data"]["accessibility"]["name"] == "Phone", before
    hits = m.tool("locate", shotId=first["shotId"], x=first["width"] // 2, y=first["height"] // 2)
    ref = dict(source="live", shotId=first["shotId"], element=next(c["element"] for c in hits["candidates"] if c["tag"] == "input"))
    assert m.tool("inspect", **ref, fields=["labels"])["data"]["labels"] == labels
    m.browser("eval", """document.querySelector('#contact').shadowRoot
        .querySelector('#email').removeAttribute('aria-label'); true""")
    after = inspect()
    assert after["data"]["labels"]["comparison"]["status"] == "contains"
    assert m.tool("diff", before=before["inspectionId"], after=after["inspectionId"])["changes"]
    hint = m.tool("inspect", selector=target, fields=["labels:attention"])
    assert hint["data"]["labels"]["attention"]["items"] == []
    second = m.tool("screenshot", selector="#contact")
    assert after["data"]["accessibility"]["name"] == "Email", after
    assert before["data"]["geometry"] == after["data"]["geometry"]
    assert m.tool("read", id=before["inspectionId"]) == before
    print("Accessible name changed from Phone to Email. Geometry stayed the same.")
    print("Identical PNG bytes in this run:", first["png"] == second["png"])

    for key, name in (("Tab", "Email"), ("Tab", "Continue"), ("Shift+Tab", "Email")):
        step = m.tool("focus", key=key)["shots"][1]["focus"]
        assert step["inspection"]["accessibility"]["name"] == name, step
        if name == "Email":
            assert step["active"]["facts"]["chain"] == ["#contact", target], step
        print(key, name)


    m.browser("eval", """const old=document.querySelector('#contact').shadowRoot.querySelector('input');
        old.replaceWith(old.cloneNode(true)); true""")
    m.call("inspect", expect_error=True, **ref, fields=["labels"])
    m.browser("eval", """document.body.innerHTML=`
        <label for="extra">First name</label><input id="extra" value="PRIVATE" aria-label="First name (required)">
        <button id="icon" aria-label="Search"><svg></svg></button>
        <label hidden for="hidden">Password</label><input id="hidden">
        <input id="missing" aria-labelledby="unknown">
        <label for="slotted">Address</label><x-field><input id="slotted"></x-field>
        <span id="one">Postal</span> <span id="two">code</span><input id="ref" aria-labelledby="one two">
        <label>City<input id="city"></label>`;
        document.querySelector('x-field').attachShadow({mode:'open'}).innerHTML='<slot></slot>';true""")
    for selector, status in [("extra", "contains"), ("icon", "no-visible-text"),
                             ("hidden", "unknown"), ("missing", "unknown"),
                             ("slotted", "contains"), ("ref", "contains"), ("city", "contains")]:
        saved = m.tool("inspect", selector="#" + selector, fields=["labels"])
        result = saved["data"]["labels"]
        if status == "unknown":
            assert m.tool("read", id=saved["inspectionId"]) == saved
        assert result["comparison"]["status"] == status and "PRIVATE" not in str(result), result
        if selector == "slotted":
            assert result["slot"]
    print("Verified label associations, uncertainty, replay and detached references.")


if __name__ == "__main__":
    m.browser("--engine", "chrome", "open", "about:blank")
    try:
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                live()
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
