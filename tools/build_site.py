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
family = Path("site/family")
parts = json.loads((family / "parts.json").read_text())["html"]
license_text = Path("LICENSES/CinzelHellenic-OFL.txt").read_text()
# Serve separate, versioned images on Pages so below-the-fold photos can load lazily.
pages = Path("target/pages")
pages.mkdir(exist_ok=True)
assets = re.compile(r"asset:((?:brand|site/(?:photos|family|review))/[A-Za-z0-9.-]+)")


def external(match):
    path = Path(match.group(1))
    digest = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
    name = f"{path.stem}-{digest}{path.suffix}"
    shutil.copyfile(path, pages / name)
    return name


def embed(match):
    path = Path(match.group(1))
    mime = {".png": "image/png", ".webp": "image/webp", ".svg": "image/svg+xml",
            ".woff2": "font/woff2", ".jpg": "image/jpeg"}[path.suffix]
    return "data:" + mime + ";base64," + base64.b64encode(path.read_bytes()).decode()


def render(template, route, styles, scripts, **extra):
    page = Path(template).read_text()
    page = re.sub(r"<!-- family:(\w+) -->", lambda m: parts[m[1]], page)
    tokens = {
        "/* FAMILY */": (family / "ui.css").read_text(),
        "/* STYLE */": "\n".join(Path(f"site/{name}.css").read_text() for name in styles),
        "/* APPLICATION */": "\n".join(Path(f"site/{name}.js").read_text() for name in scripts),
        **extra,
    }
    for token, value in tokens.items():
        assert page.count(token) == 1, token
        page = page.replace(token, value)
    page = page.replace("</head>", "<!--\n" + license_text + "\n-->\n</head>")
    # Both pages share one set of fingerprinted assets.
    prefix = "../" if route else ""
    online = assets.sub(lambda m: prefix + external(m), page)
    # Elena is licensed for hosted use. Keep the family's local fallback offline.
    portable = re.sub(r"@font-face\s*\{[^{}]*https://assets\.sebastian-software\.com/[^{}]*}", "", page)
    portable = assets.sub(embed, portable)
    portable = portable.replace('href="playground/"', 'href="playground/index.html"')
    portable = portable.replace('href="../"', 'href="../index.html"')
    for directory, content in [(pages, online), (output, portable)]:
        path = directory / route / "index.html"
        path.parent.mkdir(exist_ok=True)
        path.write_text(content)
        print(f"Built {path} ({path.stat().st_size:,} bytes)")


render("site/index.html", "", ["style", "home"], ["app"])
render("site/playground.html", "playground", ["style", "playground"], ["app", "playground"], **{
    "/* INSPECTOR */": inspector.bundle(),
    "/* HEADING */": Path("probes/heading.js").read_text().strip(),
    "WASM_BASE64": base64.b64encode(wasm.read_bytes()).decode(),
})
