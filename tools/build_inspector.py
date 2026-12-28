"""Assemble shared inspector sources for the ESM, standalone site and Chrome."""
import base64
import json
from pathlib import Path
import subprocess


def wasm_bytes():
    triple = "wasm32-unknown-unknown"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", triple, "-p", "diometra-wasm"], check=True)
    return Path("target", triple, "release", "diometra_wasm.wasm").read_bytes()


def source(name):
    return Path("inspector", name).read_text()


def capture():
    probes = ["const " + name + " = " + Path("probes", name + ".js").read_text().strip()
              for name in ["heading", "measure", "path"]]
    return "\n".join(probes + [source("draw.js"), source("capture.js")])


def panel():
    markup = '<style>' + source("panel.css") + '</style><div class="sheet">' + source("view.html") + '</div>'
    mark = Path("brand/mark-small-on-dark.svg").read_text().replace("<svg ", '<svg width="30" height="30" aria-hidden="true" ', 1)
    markup = markup.replace("<!-- MARK -->", mark)
    return source("element.js").replace("/* MARKUP */", json.dumps(markup)) + "\n" + source("ui.js")


def bundle():
    wasm = base64.b64encode(wasm_bytes()).decode()
    return "\n".join([capture(), panel(), source("embed.js").replace("/* WASM */", wasm)])


if __name__ == "__main__":
    out = Path("inspector/dist")
    out.mkdir(exist_ok=True)
    code = bundle()
    (out / "index.js").write_text(code + "\nexport { define, mount, unmount }\n")
    (out / "NOTICE.txt").write_bytes(Path("LICENSES/impeccable.txt").read_bytes())
    for name in ("LICENSE", "LICENSE-APACHE", "LICENSE-MIT"):
        (out / name).write_bytes(Path(name).read_bytes())
    # Same portable code for deliberate injection into a caller-owned CDP tab.
    launch = """if (document.querySelector('diometra-inspector')) return {open:true,existing:true}
const host=mount()
host.setAttribute('data-diometra-cli','')
return {open:true,existing:false}"""
    Path("target/diometra-inspector.js").write_text("(()=>{\n"+code+"\n"+launch+"\n})()")
