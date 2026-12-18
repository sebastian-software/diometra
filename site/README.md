# Build the interactive page for [diometra.dev](https://diometra.dev/)

The [Inspector workflow](../.github/workflows/publish.yml) tests the generated page and deploys it to GitHub Pages on `main`. The custom domain is configured in the repository’s Pages settings.

Run these commands from the repository root with stable Rust and Python 3.

```sh
rustup target add wasm32-unknown-unknown
python3 -B tools/build_site.py
```

Open `target/site/index.html` directly or serve `target/site` with a static host. The template in this directory needs the build step. The portable HTML includes its CSS, JavaScript, WebAssembly, images and fonts.
The second output, `target/pages`, serves fingerprinted photos, textures and
Cinzel Hellenic separately. The live page also loads the licensed Elena face
from Sebastian Software. The offline file uses the family’s local fallback. There are no runtime dependencies, analytics or calls to remote inspection services. The examples inspect only their own DOM. Docs and source links go to GitHub. The spacing diagram links to the W3C explanation.

Choose **Inspect this page** to open the [floating Web Component](../inspector/README.md). It measures the page itself. The portable build includes a second, full Wasm reader for this inspector. WebMCP aggregate counts are available only in supporting browsers while the inspector is open.

The [bridge](../tools/playground.rs) compiles against the same Rust library as the CLI. The target example measures two real 16 px controls and enlarges the diagram. Rhythm compares adjacent groups with fixed internal spacing. Wrapping shares the CLI’s [heading probe](../probes/heading.js). Tab order records actual focus changes on three example fields and checks their positions. The local MCP server supports richer browser evidence, including hit tests, deliberate keyboard steps and paired screenshot crops.

## Verify the build

With Chrome and agent-browser available, run the following from the repository root.

```sh
cargo build --release --locked
python3 -B tools/check_site.py
```

The [test](../tools/check_site.py) loads the built page offline, saves five viewport screenshots under `target/`, compares the examples against the native server and traverses the form using real Tab keys. To test the CLI on the demo itself, open the built file with agent-browser and use `diometra measure demo '#pair' --targets` while Target spacing is selected.


## Visual identity

Diometra uses the plumb bob as its measuring instrument. Keep the numbered
sections independent. The connecting thread belongs to Palamedes.
Align section labels with the copy and set them in green type. Reserve
solid terracotta fills for interactive controls.

## Refresh the Kerameikos components

The static copy in `site/family` comes from `kerameikos/ui`. The source commit
is in `parts.json`. The header, lockups, station labels, signs, sender band
and footer render to HTML at sync time. Diometra handles the scroll position
and the native mobile menu without shipping React to the browser.

After installing dependencies in a Kerameikos checkout with `npm ci`, run
`node tools/sync_family.mjs /path/to/kerameikos` from the Diometra root with
Node 24. Review the generated files, rebuild both editions and run the browser
checks. See [the brand notes](../brand/README.md) for the photographs and marks.
