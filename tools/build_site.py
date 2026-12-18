"""Build the portable site with stable Rust, wasm32-unknown-unknown and Python 3."""
import base64
import hashlib
import json
import shutil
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
family = Path("site/family")
parts = json.loads((family / "parts.json").read_text())["html"]
for name, markup in parts.items():
    marker = f"<!-- family:{name} -->"
    assert page.count(marker) == 1, name
    page = page.replace(marker, markup)

for token, value in {
    "/* FAMILY */": (family / "ui.css").read_text(),
    "/* INSPECTOR */": inspector.bundle(),
    "/* STYLE */": Path("site/style.css").read_text(),
    "/* APPLICATION */": Path("site/app.js").read_text(),
    "/* HEADING */": Path("probes/heading.js").read_text().strip(),
    "WASM_BASE64": base64.b64encode(wasm.read_bytes()).decode(),
}.items():
    assert page.count(token) == 1, token
    page = page.replace(token, value)

# Serve separate, versioned images on Pages so below-the-fold photos can load lazily.
pages = Path("target/pages")
pages.mkdir(exist_ok=True)
assets = re.compile(r"asset:((?:brand|site/(?:photos|family))/[A-Za-z0-9.-]+)")


def external(match):
    path = Path(match.group(1))
    digest = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
    name = f"{path.stem}-{digest}{path.suffix}"
    shutil.copyfile(path, pages / name)
    return name


license_text = Path("LICENSES/CinzelHellenic-OFL.txt").read_text()
page = page.replace("</head>", "<!--\n" + license_text + "\n-->\n</head>")
online = assets.sub(external, page)
(pages / "index.html").write_text(online)


def embed(match):
    path = Path(match.group(1))
    mime = {".webp": "image/webp", ".svg": "image/svg+xml",
            ".woff2": "font/woff2", ".jpg": "image/jpeg"}[path.suffix]
    return "data:" + mime + ";base64," + base64.b64encode(path.read_bytes()).decode()


# Elena is licensed for hosted use. Keep the family's local fallback in the offline edition.
portable = re.sub(r"@font-face\s*{[^{}]*https://assets\.sebastian-software\.com/[^{}]*}", "", page)
portable = assets.sub(embed, portable)
(output / "index.html").write_text(portable)
print(f"Built {pages}/index.html ({len(online.encode()):,} bytes) and "
      f"{output}/index.html ({len(portable.encode()):,} bytes, offline)")
