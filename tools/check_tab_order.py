"""Run from the root with a release build, Python 3 and agent-browser."""
import json
import subprocess
import bench_header as m


def live():
    def page(body, script=""):
        m.browser("eval", "document.body.innerHTML=" + json.dumps(body) + ";" + script + ";true")

    def walk(steps, **opts):
        return m.tool("tab_order", steps=steps, **opts)

    def targets(path):
        return [s.get("selector") for s in path["steps"][1:]]

    m.browser("set", "viewport", "500", "360")
    page('<form style="display:flex"><button id="a" style="order:2">First</button>'
         '<button id="b" style="order:1">Second</button><button id="c" style="order:3">Done</button></form>')
    for invalid in [0, 65, -1, 1.5]:
        m.call("tab_order", expect_error=True, steps=invalid)
    forward = walk(3, annotate=True, attention=True)
    assert targets(forward) == ["#a", "#b", "#c"], forward
    assert forward["attention"]["items"] == [dict(step=2, reason="visual-backtrack")], forward
    assert forward["coverage"] == "partial" and forward["stop"] == "limit"
    assert len(forward["images"]) == 1
    image = m.tool("read", id=forward["images"][0]["shotId"])
    assert image["annotated"] and not image["indexed"] and image["width"] == 500
    back = walk(2, reverse=True)
    assert targets(back) == ["#b", "#a"] and "attention" not in back
    assert m.tool("read", id=forward["pathId"]) == forward
    m.tool("release", id=forward["pathId"])
    m.call("read", id=forward["pathId"], expect_error=True)
    m.tool("release", id=image["shotId"])

    page('<button id="before">Before</button><div role="tablist">'
         '<button id="first" role="tab">One</button><button tabindex="-1" role="tab">Two</button>'
         '</div><button id="after">After</button>', "document.querySelector('#before').focus()")
    path = walk(2)
    assert targets(path) == ["#first", "#after"] and path["steps"][1]["composite"], path

    page('<dialog id="modal"><button id="close">Close</button><button id="ok">OK</button></dialog>',
         """const dialog = document.querySelector('#modal'); dialog.showModal();
         dialog.onkeydown = e => { if(e.key==='Tab' && e.target.id==='ok') {
             e.preventDefault(); dialog.querySelector('#close').focus()
         }}""")
    cycle = walk(5)
    assert cycle["stop"] == "modal-cycle" and cycle["attempted"] == 2, cycle
    assert cycle["steps"][-1]["repeatedFrom"] == 0

    page('<button id="stuck" onkeydown="event.preventDefault()">Stuck</button>',
         "document.querySelector('#stuck').focus()")
    repeated = walk(3)
    assert repeated["stop"] == "repeated-target" and repeated["attempted"] == 1, repeated

    page('<button id="start">Start</button><button id="next">Next</button>'
         '<button id="moved">Moved</button><button id="far" style="position:absolute;top:950px">Far</button>',
         """document.querySelector('#start').focus();
         document.querySelector('#moved').onfocus=e=>e.target.style.marginLeft='30px'""")
    moved = walk(3, annotate=True)
    assert targets(moved) == ["#next", "#moved", "#far"] and len(moved["images"]) == 3, moved

    page('<button id="from">From</button><button id="last">Last</button>',
         "document.querySelector('#from').focus()")
    cli = json.loads(subprocess.check_output([m.exe, "tab-order", m.session, "1", "--annotate"]))
    assert targets(cli) == ["#last"] and cli["images"][0]["pngBase64"]
    print("Verified tab order, reverse, annotations, modal cycle, repeat, layout, scroll, CLI and replay.")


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
