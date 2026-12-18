"""Cross-check the portable WebAssembly examples with the native MCP server."""
import json
from pathlib import Path
import subprocess
import bench_header as m


def evaluate(script):
    return json.loads(m.browser("eval", script))


def check():
    assert evaluate("document.querySelector('#finding').innerText.includes('4 px of overlap')")
    for width in [1440, 900, 768, 390, 320]:
        m.browser("set", "viewport", str(width), "900")
        assert evaluate("document.documentElement.scrollWidth <= innerWidth"), width
        shot = m.tool("screenshot", fullPage=True, index=False)
        Path(f"target/site-{width}.png").write_bytes(shot["png"])
    m.browser("click", "#enlarge-plus")
    assert evaluate("document.querySelector('#gap').valueAsNumber") == 5
    for gap in [0, 4, 7, 8, 24]:
        assert evaluate(f"""document.querySelector('#gap').value = {gap};
            document.querySelector('#gap').dispatchEvent(new Event('input'));
            document.querySelector('#figure').classList.contains('clear')""") == (gap >= 8)
        native = m.tool("measure", scope="#pair", targets=True)
        assert native["summary"]["targets"]["intersectingTargets"] == (2 if gap < 8 else 0)
    assert evaluate("""document.querySelector('#reset').click(); document.querySelector('#pair button').click();
        document.querySelector('#gap').valueAsNumber""") == 3
    for demo in ["rhythm", "wrap", "order"]:
        assert evaluate(f"""document.querySelector('#t-{demo}').click();
            document.querySelector('#{demo}').hidden === false""")
        if demo == "order":
            break
        for edge in ["min", "max"]:
            assert evaluate(f"""(() => {{
              const r = document.querySelector('#{demo} input')
              r.value = r.{edge}
              r.dispatchEvent(new Event('input'))
              return document.documentElement.scrollWidth <= innerWidth
            }})()""")
            name = "wrapping" if demo == "wrap" else "rhythm"
            mid = m.tool("measure", scope="#" + demo)["measurementId"]
            if demo == "wrap":
                item = m.tool("report", measurementId=mid, instrument=name, group="all")["items"][0]
                lines = item["facts"]["lines"]
                assert evaluate(f"document.querySelector('#finding').innerText.startsWith('{lines} line')")
            else:
                hints = m.tool("attention", measurementId=mid, topics=[name])
                assert (hints["total"] > 0) == (edge == "min"), hints
                assert evaluate("document.querySelector('#finding').innerText.includes('previous')") == (edge == "min")
    for aligned in [False, True]:
        if aligned:
            m.browser("eval", "document.querySelector('#align').click();true")
        m.browser("eval", "document.querySelector('#begin').click();true")
        m.browser("press", "Tab")
        m.browser("press", "Tab")
        assert evaluate("document.querySelector('#detail').innerText.includes('moved up')") != aligned
    m.browser("eval", "document.querySelector('#t-order').focus();true")
    m.browser("press", "ArrowRight")
    assert evaluate("document.activeElement.id === 't-spacing' && !document.querySelector('#spacing').hidden")
    print("Verified four instruments, native spacing, rhythm, line counts and real keyboard navigation.")


if __name__ == "__main__":
    m.browser("--engine", "chrome", "open", Path("target/site/playground/index.html").resolve().as_uri())
    try:
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                check()
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
