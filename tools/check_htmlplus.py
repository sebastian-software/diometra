"""Integration test against a separate html+ source checkout. No fixture code is installed."""
import argparse
import json
from pathlib import Path
import subprocess
import bench_header as m


def live(root, output):
    bundle = subprocess.check_output(
        [root / "node_modules/.bin/esbuild", "--bundle", "--minify", "--format=iife", "--define:import.meta.env.DEV=false"],
        input="".join(f'import "./src/elements/{name}.ts";' for name in ("iban", "field", "switch")),
        text=True, cwd=root)
    m.browser("set", "viewport", "640", "510")
    subprocess.run(["agent-browser", "--session", m.session, "eval", "--stdin"],
                   input=bundle + "\ntrue", text=True, stdout=subprocess.DEVNULL, check=True)
    m.browser("eval", """document.body.innerHTML=`
        <style>
        body {background:#f4f6fb; font:16px system-ui; color:#15274a}
        form {margin:24px auto; width:460px; padding:32px 42px; border-radius:16px;
              background:white; box-shadow:0 6px 24px #1020500a}
        h1 {font-size:26px;margin:6px 0 22px}
        small {font-size:12px;letter-spacing:1.6px;color:#425893;font-weight:650}
        label {display:block;margin:18px 0 8px;font-size:15px;font-weight:500}
        hplus-iban,hplus-field {display:block;width:100%}
        div {display:flex;align-items:center;gap:12px;margin:22px 0}
        div label {margin:0}
        button {background:#123d9a;color:white;border:0;border-radius:8px;
                padding:12px 24px;font:600 16px system-ui}
        </style>
        <form><small>HTML+ &nbsp; / &nbsp; DIOMETRA</small><h1>Payment details</h1>
        <label for="email">Email</label><hplus-field><input type="email" id="email"></hplus-field>
        <label for="account">IBAN</label><hplus-iban id="account"></hplus-iban>
        <div><hplus-switch id="updates"></hplus-switch><label for="updates">Product updates</label></div>
        <button type="button">Continue</button></form>`;true""")
    assert m.browser("eval", """['field','iban','switch'].every(n => {
        const el=document.querySelector('hplus-'+n);return el.matches(':defined') && !!el.shadowRoot
    })""").strip() == "true"
    selectors = ["#email", "#account >>> input", "#updates", "button"]
    titles = ["Email", "IBAN", "Product updates", "Continue"]
    evidence = {}
    for selector, text in zip(selectors, titles):
        data = m.tool("inspect", selector=selector, fields=["labels"])["data"]["labels"]
        print(selector, data["comparison"], data["accessible"]["name"])
        assert data["comparison"]["text"] == text and data["comparison"]["status"] == "contains", data
        evidence[selector] = data
    assert evidence[selectors[1]]["comparison"]["hostContext"]
    assert evidence["#updates"]["accessible"]["role"] == "switch"
    forward = m.tool("tab_order", steps=4, annotate=True, attention=True)
    reverse = m.tool("tab_order", steps=3, reverse=True)
    for result, names in [(forward, titles), (reverse, titles[-2::-1])]:
        actual = [step.get("accessibility", {}).get("name") for step in result["steps"][1:]]
        print(result["key"], actual, result["stop"])
        assert actual == names and result["stop"] == "limit", result
    assert forward["steps"][2]["chain"][0] == "#account"
    # Both runs start at Email and end at Continue. Exclude reset and image reads.
    batch, elapsed, size = m.call("tab_order", steps=3)
    expected = [s["selector"] for s in forward["steps"][2:]]
    assert [s["selector"] for s in batch["steps"][1:]] == expected, batch
    m.tool("tab_order", steps=3, reverse=True)
    total_ms = total_bytes = stored_png = 0
    for selector in expected:
        step, ms, length = m.call("focus", key="Tab")
        assert step["shots"][1]["focus"]["active"]["selector"] == selector
        total_ms += ms
        total_bytes += length
        for shot in step["shots"]:
            stored_png += len(m.tool("read", id=shot["shotId"])["png"])
    print(f"tab_order: 1 call, {elapsed:.1f} ms, {size} wire bytes, 0 stored PNG bytes")
    print(f"focus: 3 calls, {total_ms:.1f} ms, {total_bytes} wire bytes, {stored_png} stored PNG bytes")
    image = m.tool("read", id=forward["images"][0]["shotId"])["png"]
    m.browser("eval", "document.querySelector('#email').setAttribute('aria-label','Phone');true")
    broken = m.tool("inspect", selector="#email", fields=["labels"])["data"]["labels"]
    assert broken["comparison"]["status"] == "mismatch"
    assert m.tool("read", id=forward["pathId"]) == forward
    if output:
        output.mkdir(exist_ok=True, parents=True)
        (output / "htmlplus.png").write_bytes(image)
        (output / "htmlplus.json").write_text(json.dumps(dict(labels=evidence, forward=forward,
             reverse=reverse, injectedMismatch=broken), indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("checkout", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    m.browser("--engine", "chrome", "open", "about:blank")
    try:
        with subprocess.Popen([m.exe, "mcp", m.session], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as m.server:
            try:
                live(args.checkout.resolve(), args.output)
            finally:
                m.server.stdin.close()
    finally:
        m.browser("close")
