"""Build the unpacked Manifest V3 extension and its ZIP from the same files."""
from pathlib import Path
import struct
import build_inspector as inspector
import zipfile
import zlib

out = Path("target/extension")
out.mkdir(parents=True, exist_ok=True)
files = {name: Path("extension", name).read_bytes() for name in
         ["manifest.json", "worker.js", "panel.html"]}
files["diometra.wasm"] = inspector.wasm_bytes()
files["panel.js"] = (inspector.panel() + "\ndefineInspector()\n" + Path("extension/panel.js").read_text()).encode()
files["content.js"] = ("(() => {\n" + inspector.capture() + "\n" + Path("extension/content.js").read_text() + "\n})()\n").encode()
files["NOTICE.txt"] = Path("LICENSES/impeccable.txt").read_bytes()


def icon(size):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    # Same D and crosshair as the inspector, supersampled for the toolbar.
    def pixel(x, y):
        r2 = max(x - 16, 0)**2 + (y - 18)**2
        if x >= 3 and r2 <= 256 and (x < 9 or r2 >= 100):
            return (255, 254, 249)
        if (abs(x - 17) <= 1.25 and abs(y - 18) <= 6) or (abs(y - 18) <= 1.25 and abs(x - 17) <= 6):
            return (255, 141, 81)
        return (18, 57, 47)

    def sample(x, y):
        scale = 44 / size
        colors = [pixel((x + (i + .5)/4)*scale - 4, (y + (j + .5)/4)*scale - 4)
                  for i in range(4) for j in range(4)]
        return bytes(sum(c)//16 for c in zip(*colors))

    rows = b"".join(b"\0" + b"".join(sample(x, y) for x in range(size)) for y in range(size))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


for size in [16, 48, 128]:
    files[f"icon{size}.png"] = icon(size)
with zipfile.ZipFile("target/diometra-extension.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    for name, data in files.items():
        (out / name).write_bytes(data)
        archive.writestr(name, data)
print("Load target/extension in Chrome or unpack target/diometra-extension.zip.")
