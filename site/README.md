# Build the interactive page for eupal.dev

Run these commands from the repository root with stable Rust and Python 3.

```sh
rustup target add wasm32-unknown-unknown
python3 -B tools/build_site.py
```

Open `target/site/index.html` directly or serve `target/site` with a static host. The template in this directory needs the build step. The output is one portable HTML file with inline CSS, JavaScript and WebAssembly. There are no runtime dependencies, analytics or calls to remote inspection services. The examples inspect only their own DOM. Docs and source links go to GitHub. The spacing diagram links to the W3C explanation.

Choose **Inspect this page** to open the [floating Web Component](../inspector/README.md). It measures the page itself. The portable build includes a second, full Wasm reader for this inspector. WebMCP aggregate counts are available only in supporting browsers while the inspector is open.

The [bridge](../tools/playground.rs) compiles against the same Rust library as the CLI. The target example measures two real 16 px controls and enlarges the diagram. Rhythm compares adjacent groups with fixed internal spacing. Wrapping shares the CLI’s [heading probe](../probes/heading.js). Tab order records actual focus changes on three example fields and checks their positions. The local MCP server supports richer browser evidence, including hit tests, deliberate keyboard steps and paired screenshot crops.

## Verify the build

With Chrome and agent-browser available, run the following from the repository root.

```sh
cargo build --release --locked
python3 -B tools/check_site.py
```

The [test](../tools/check_site.py) loads the built page offline, saves five viewport screenshots under `target/`, compares the examples against the native server and traverses the form using real Tab keys. To test the CLI on the demo itself, open the built file with agent-browser and use `eupal measure demo '#pair' --targets` while Target spacing is selected.
