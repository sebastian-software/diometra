"""Build the portable site with stable Rust, wasm32-unknown-unknown and Python 3."""
import base64
import build_inspector as inspector
from pathlib import Path
import subprocess
import re

triple = "wasm32-unknown-unknown"
build = Path("target/site-build")
build.mkdir(exist_ok=True, parents=True)
output = Path("target/site")
output.mkdir(exist_ok=True)
flags = ["--edition=2024", "--target", triple, "-Copt-level=z", "-Cpanic=abort", "-Cstrip=symbols"]
lib = build / "libdiometra_core.rlib"
wasm = build / "diometra.wasm"
subprocess.run(["rustc", *flags, "--crate-name=diometra_core", "--crate-type=rlib",
                "core/src/lib.rs", "-o", lib], check=True)
subprocess.run(["rustc", *flags, "--crate-type=cdylib", "-Clto", "--extern", f"diometra_core={lib}",
                "tools/playground.rs", "-o", wasm], check=True)
page = Path("site/index.html").read_text()
for token, value in {
    "/* INSPECTOR */": inspector.bundle(),
    "/* STYLE */": Path("site/style.css").read_text(),
    "/* APPLICATION */": Path("site/app.js").read_text(),
    "/* HEADING */": Path("probes/heading.js").read_text().strip(),
    "WASM_BASE64": base64.b64encode(wasm.read_bytes()).decode(),
}.items():
    assert page.count(token) == 1, token
    page = page.replace(token, value)
# Keep the offline demo portable, including the font and its license.
def embed(match):
    path = Path(match.group(1))
    mime = {".webp": "image/webp", ".svg": "image/svg+xml", ".woff2": "font/woff2"}[path.suffix]
    return "data:" + mime + ";base64," + base64.b64encode(path.read_bytes()).decode()


page = re.sub(r"asset:((?:brand|site/photos)/[A-Za-z0-9.-]+)", embed, page)
license_text = Path("LICENSES/CinzelHellenic-OFL.txt").read_text()
page = page.replace("</head>", "<!--\n" + license_text + "\n-->\n</head>")
(output / "index.html").write_text(page)
print(f"Built {output}/index.html ({len(page.encode()):,} bytes including both Wasm modules)")
