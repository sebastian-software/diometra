"""Build the unpacked Manifest V3 extension and its ZIP from the same files."""
from pathlib import Path
import build_inspector as inspector
import zipfile

out = Path("target/extension")
out.mkdir(parents=True, exist_ok=True)
files = {name: Path("extension", name).read_bytes() for name in
         ["manifest.json", "worker.js", "panel.html"]}
files["diometra.wasm"] = inspector.wasm_bytes()
files["panel.js"] = (inspector.panel() + "\ndefineInspector()\n" + Path("extension/panel.js").read_text()).encode()
files["content.js"] = ("(() => {\n" + inspector.capture() + "\n" + Path("extension/content.js").read_text() + "\n})()\n").encode()
files["NOTICE.txt"] = Path("LICENSES/impeccable.txt").read_bytes()


for name in ("LICENSE", "LICENSE-APACHE", "LICENSE-MIT"):
    files[name] = Path(name).read_bytes()

for size in [16, 48, 128]:
    files[f"icon{size}.png"] = Path("brand", f"icon{size}.png").read_bytes()
with zipfile.ZipFile("target/diometra-extension.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    for name, data in files.items():
        (out / name).write_bytes(data)
        archive.writestr(name, data)
print("Load target/extension in Chrome or unpack target/diometra-extension.zip.")
