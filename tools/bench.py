"""Run from repo root with a release build, Python 3 and agent-browser."""
import json
import os
import statistics
import subprocess
import time

session = f"diometra-bench-{os.getpid()}"


def browser(*args):
    subprocess.run(["agent-browser", "--session", session, *args], check=True,
                   stdout=subprocess.DEVNULL)


def request(name, **args):
    global counter
    counter += 1
    msg = dict(jsonrpc="2.0", method="tools/call", id=counter,
               params=dict(name=name, arguments=args))
    start = time.perf_counter()
    server.stdin.write(json.dumps(msg) + "\n")
    server.stdin.flush()
    reply = json.loads(server.stdout.readline())["result"]
    assert not reply["isError"], reply
    result = json.loads(reply["content"][0]["text"])
    return result, round((time.perf_counter()-start)*1000, 3)


fixture = """
(n => {
  if (location.href !== "about:blank") throw Error("expected an empty tab")
  document.head.innerHTML = '<style>:root{--space:1rem;--alias:var(--space)} .row{padding-left:var(--alias)}</style>'
  document.body.innerHTML = '<div class=row></div>'.repeat(n)
  const sheet = new CSSStyleSheet()
  sheet.replaceSync(':host{--local:var(--alias)} input{height:var(--local)}')
  for (let i=0; i<n; i+=10) {
    const host = document.createElement('x-field')
    const root = host.attachShadow({mode:'open'})
    root.adoptedStyleSheets = [sheet]
    root.innerHTML = '<input part=editor>'
    document.body.append(host)
  }
})
"""
counter = 0
browser("--engine", "chrome", "open", "about:blank")
try:
    with subprocess.Popen(["target/release/diometra", "mcp", session],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as server:
        request("scan")
        for size in [100, 1000, 5000]:
            browser("eval", fixture + f"({size})")
            scans, reads = [], []
            for _ in range(3):
                result, ms = request("scan")
                scans.append(ms)
                for _ in range(10):
                    page, ms = request("impact", scanId=result["scanId"], token="--space", limit=20)
                    assert page["activeElements"] == size + size // 10, page["activeElements"]
                    reads.append(ms)
            print(json.dumps(dict(**result["summary"], consumers=page["activeElements"],
                                  scansMs=scans, medianScanMs=statistics.median(scans),
                                  medianImpactMs=statistics.median(reads))), flush=True)
        server.stdin.close()
finally:
    browser("close")
