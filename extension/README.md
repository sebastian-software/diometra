# Diometra for Chrome

Open the side panel on a page you control. Choose a measurement, pick a component or inspect the whole page. Export the current measurement to share a reproducible question with someone using the CLI.

## Build and load

From the repository root with stable Rust, Python 3 and Chrome 116 or later, run the following.

```sh
rustup target add wasm32-unknown-unknown
python3 -B tools/build_extension.py
```

1. Open `chrome://extensions` in a test profile and enable Developer mode.
2. Choose **Load unpacked** and select `target/extension`. This directory contains the compiled Wasm, probes and icons. For another machine, extract `target/diometra-extension.zip` first. See [Chrome’s loading guide](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world#load-unpacked).
3. Open an ordinary web page and click Diometra in the extensions menu or toolbar. Click it again to reconnect after changing tabs or navigating. The panel shows the current viewport dimensions after it opens. Docking a side panel can change the layout.

## Try a review

Pick a measurement and select a result to scroll the corresponding element into view. **Overlay** hides the drawing while measurements continue. **Pick element** restricts the next measurement to the clicked subtree. Escape cancels. **Parent** widens the scope one level at a time and **Page** restores the whole document. Choose a container that includes the peers needed for comparison.

| Instrument | What appears on the page | What to check |
| --- | --- | --- |
| [Target spacing](../docs/targets.md) | Rectangles, 24 px circles for small controls and orange intersections | Nearby candidates, actual hit samples and exceptions. An isolated button has no peers. |
| [Rhythm](../docs/reading.md) | Blue marks the preceding gap and green marks the inner gap | Group meaning, separators and missing neighbors. When a lead heading represents its section, the panel shows that boundary once. |
| [Wrapping](../docs/reading.md) | Rendered text fragments and line counts | Hard breaks, available width and font size. Fragment rectangles can overlap on tightly set lines. |

Changes to DOM content, scroll position, viewport, font loading and selected layout events schedule a fresh snapshot. The observer groups bursts over 160 ms. Use **Refresh** after an unobserved change such as a stylesheet edit, hover state or transform. Continuous animation can move ahead of the drawing. Long pages can take longer to measure. Scopes are limited to 10,000 rows and 12 million serialized UTF-16 code units.

## Replay the same question

**Save for agent** opens a local file picker where supported. **Update file** replaces that file on request. The [snapshot MCP workflow](../docs/inspector.md) gives the agent access to the chosen measurement. The extension runs no local server.

**Export JSON** saves the current `diometra.measurement/1` snapshot. The file includes all three instruments at that instant. Rename the download to `page.json` to follow the example.

```sh
cargo build --release --locked
target/release/diometra report page.json
target/release/diometra report page.json targets intersection
target/release/diometra report page.json rhythm sectionHeading
target/release/diometra report page.json wrapping multiline
target/release/diometra attention page.json targets rhythm wrapping
```

Treat files as potentially sensitive. They include CSS selectors, geometry, style facts and hit selectors. Short text labels used to navigate the panel stay separate from the file. The extension sends no data to an inspection service and stores no history. It requires neither an agent-browser session nor a local server.

## Boundaries

The Manifest V3 extension uses [activeTab](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab), scripting and the [side panel](https://developer.chrome.com/docs/extensions/reference/api/sidePanel). It has no debugger or persistent site permissions. The content script uses the same [measurement probe](../probes/measure.js) as the CLI. The panel runs the shared [Rust reader](../measurement/src/lib.rs) through the [Wasm bridge](../wasm/src/lib.rs). A fixed canvas inside a closed shadow root displays the measurements and is excluded from capture. The host is still a DOM insertion that can affect structural selectors. Browser top-layer content can cover it.

The prototype inspects the main document and open shadow roots. It omits iframe contents, closed component internals and browser accessibility nodes. Picking suppresses ordinary click activation during selection, but application listeners can still observe pointer events. Use a disposable page for stateful workflows.

## Verify the extension

Use Node 22 or later and a current Chrome for Testing with `Extensions.triggerAction`. The test starts a temporary profile, loads the unpacked extension, invokes its toolbar action, exports through the panel, replays via the CLI and writes screenshots under `target/extension-*.png`. The test harness uses the DevTools Protocol to drive its own test browser. The installed extension has no such dependency.

```sh
cargo build --release --locked
python3 -B tools/build_site.py
python3 -B tools/build_extension.py
(cd inspector && npm pack --pack-destination ../target)
CHROME="/path/to/chrome" node tools/check_extension.mjs
```

For the real-page trial, pass the local Effective Agent `site` directory as an extra argument. The [test](../tools/check_extension.mjs) serves it on loopback. On Chrome for Testing 160 with Effective Agent at `3efc2ce7` and a 1274 × 899 viewport, 326 rows produced 46 control candidates, 21 small boxes, no spacing intersections, 22 headings, seven multiline headings and nine paired rhythm observations. Only 12 controls had viewport hit samples. A separate controlled case changes a button gap, selects inside an open shadow root, changes wrapping and verifies cleanup on tab switch.
