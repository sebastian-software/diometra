"""Build the unpacked Manifest V3 extension and its ZIP from the same files."""
from pathlib import Path
import struct
import subprocess
import zipfile
import zlib

triple = "wasm32-unknown-unknown"
subprocess.run(["cargo", "build", "--locked", "--release", "--target", triple, "-p", "eupal-wasm"], check=True)
out = Path("target/extension")
out.mkdir(parents=True, exist_ok=True)
files = {name: Path("extension", name).read_bytes() for name in
         ["manifest.json", "worker.js", "panel.html", "panel.js", "panel.css"]}
files["eupal.wasm"] = Path("target", triple, "release", "eupal_wasm.wasm").read_bytes()
probes = ["const " + name + " = " + Path("probes", name + ".js").read_text().strip()
          for name in ["heading", "measure", "path"]]
source = "\n".join(probes + [Path("extension", name + ".js").read_text() for name in ["draw", "content"]])
files["content.js"] = ("(() => {\n" + source + "\n})()\n").encode()


def icon(size):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    def pixel(x, y):
        if 3 <= x < (10 if 6 <= y < 10 else 13) and (3 <= y < 5 or 7 <= y < 9 or 11 <= y < 13):
            return b"\xff\xfe\xf9"
        if 11 <= x < 14 and 6.5 <= y < 9.5 and (11.9 <= x < 13 or 7 <= y < 8.5):
            return b"\xff\x8d\x51"
        return b"\x12\x39\x2f"

    rows = b"".join(b"\0" + b"".join(pixel(x*16/size, y*16/size) for x in range(size)) for y in range(size))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


for size in [16, 48, 128]:
    files[f"icon{size}.png"] = icon(size)
with zipfile.ZipFile("target/eupal-extension.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    for name, data in files.items():
        (out / name).write_bytes(data)
        archive.writestr(name, data)
print("Load target/extension in Chrome or unpack target/eupal-extension.zip.")
