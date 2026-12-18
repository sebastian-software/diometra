"""Exercise the label example with the existing Eupal tools in a disposable tab."""
from pathlib import Path
import subprocess

import bench_header as m


def live():
    m.browser("eval", Path("examples/labels.js").read_text())
    target = "#contact >>> #email"

    def inspect():
        return m.tool("inspect", selector=target, fields=["accessibility", "geometry"])

    before = inspect()
    first = m.tool("screenshot", selector="#contact")
    assert before["data"]["accessibility"]["name"] == "Phone", before
    m.browser("eval", """document.querySelector('#contact').shadowRoot
        .querySelector('#email').removeAttribute('aria-label'); true""")
    after = inspect()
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
