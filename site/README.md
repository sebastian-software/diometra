# Build the site and playground for [diometra.dev](https://diometra.dev/)

The [Inspector workflow](../.github/workflows/publish.yml) tests the generated page and deploys it to GitHub Pages on `main`. The custom domain is configured in the repository’s Pages settings.

Run these commands from the repository root with stable Rust and Python 3.

```sh
rustup target add wasm32-unknown-unknown
python3 -B tools/build_site.py
```

Open `target/site/index.html` for the agent review and `target/site/playground/index.html` for the experiments. Keep the two files in this layout for offline navigation. Each file embeds its own assets. Only the playground loads the WebAssembly experiments and Inspector. For the hosted build, serve `target/pages` as a directory. Both routes share fingerprinted images, textures and Cinzel Hellenic. The hosted pages load the licensed Elena face from Sebastian Software. The offline pages use the local fallback.

## Evidence for the homepage

The three PNGs in `site/review` are actual Diometra captures. We replayed the marker feedback with an English example note in a dedicated local Chrome tab. The review overlay belongs to MCP `review`, separate from the optional Inspector.

- Rebuild the portable page at `2d85573` and `96543ac` in separate linked worktrees and serve each locally. Wait for fonts, use DPR 1 and scroll to y = 500 at 1440 × 900. For each viewport screenshot, call MCP `crop` with the same region `{"x":40,"y":470,"width":592,"height":237}`.
- Inspect `#workbench .station > span` and `#question` with `geometry`. The two left edges were 79.703125 and 154.390625 CSS px, then 104 and 104. Compare `css:background-color` with `#try` in the first version. Both used `rgb(169, 75, 41)`. Texture and shadow also affect the rendered color.
- For the comment replay, use the earlier version at 1000 × 492. Place the workbench 140 px below the viewport top, start review, click the numeral and enter the example note. Capture the region at (0, 94) with size 1000 × 398. Save, list notes and inspect the returned note ID before stopping review. This shot illustrates the feedback path. The desktop pair supplies the measurements.

## Playground

Choose **Open inspector** under [Inspect this page](https://diometra.dev/playground/#inspect). The floating [Web Component](../inspector/README.md) measures the page itself. Its WebMCP aggregate counts are available only in supporting browsers while the Inspector is open.

The [bridge](../tools/playground.rs) compiles against the same Rust library as the CLI. The target example measures two real 16 px controls and enlarges the diagram. Rhythm compares adjacent groups with fixed internal spacing. Wrapping shares the CLI’s [heading probe](../probes/heading.js). Tab order records actual focus changes on three example fields and checks their positions. The local MCP server supports richer browser evidence, including hit tests, deliberate keyboard steps and paired screenshot crops.

## Verify the build

With Chrome and agent-browser available, run the following from the repository root.

```sh
cargo build --release --locked
python3 -B tools/check_site.py
```

The [test](../tools/check_site.py) loads the playground offline, saves five viewport screenshots under `target/`, compares the examples against the native server and traverses the form using real Tab keys. To test the CLI on the demo itself, open the playground file with agent-browser and use `diometra measure demo '#pair' --targets` while Target spacing is selected.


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
