# [Diometra](https://diometra.dev/)

**Visual UI review for coding agents.**

Diometra is a Rust CLI and MCP server for frontend teams and coding agents. Compare what people see with the headings Chrome exposes, the names it gives form controls and the path the Tab key takes. When a layout looks wrong, trace the rendered values back to CSS.

[Try a native build or install the skill separately](docs/release.md). The CLI works on its own. In a review, let the agent use Diometra for browser evidence and apply the project's design and accessibility guidance when it interprets the results.

[Compare two builds](docs/contracts.md) to check which controls, names, focus states and form hooks changed after an edit. [Read selected fields](docs/contracts.md#check-an-absolute-requirement) to find unchanged problems, such as a single low-contrast link in an otherwise improved list. [Filter by several fields](docs/contracts.md#find-rows-that-meet-several-conditions) to check which enabled controls have a negative tab index. Use [summary and brief reads](docs/contracts.md#read-large-lists-with-a-bounded-context) for lists of up to 2,000 mounted controls.

## Start with a screenshot

[See a review of Diometra’s own homepage](https://diometra.dev/#review). A section label looked clickable. The agent compared its styling with a real link, measured the offset from its heading and checked the same area again after the edit.

With Git, stable Rust, Chrome and agent-browser installed, run these commands from the repository root. Replace the URL with a local app you control.

```sh
cargo install --locked --path cli
agent-browser --session demo --engine chrome --headed open http://localhost:3000
```

[Compare component states](docs/overview.md#exercise-a-known-trigger) in an explicitly authorized test tab with `diometra mcp --review=interactive demo`. Choose a recorded trigger for a click or hover. For responsive reviews, [run keyboard checks separately](docs/overview.md#keep-keyboard-input-separate) to preserve focus and responsive state.

For a page review, set your agent’s stdio MCP command to `diometra` and its arguments to `["mcp", "--review", "demo"]`. Ask the agent to review the page. [The review profile](docs/overview.md) includes state observations and optional breakpoint comparisons. Start with `page_review {}` for a marked screenshot and measured hints. Pass a returned `ref` to `crop` for a close-up or to `inspect` for the exact element.

In a disposable test tab where resizing and keyboard traversal are authorized, use `["mcp", "--review=responsive-keyboard", "demo"]`. The same call then returns both PNGs, a comparison of headings when available and up to five real Tab steps at the original width. Keys can trigger application handlers.

Use `["mcp", "demo"]` for the [full catalog](docs/inspection.md), including custom viewports, token analysis and [review comments](#comment-on-an-element).

[Run four example reviews](examples/review/README.md) to compare section spacing, heading wraps, Tab order and field labels before and after a change. The last two changes are invisible in plain screenshots. Diometra reveals them through the keyboard path and the accessible name.

[Run the Neon reference review](docs/neon.md) on four public pages with a choice of two MCP catalogs.

[Compare a vision model’s answers](docs/review-evaluation.md) with the screenshot alone and with the same screenshot plus measured browser facts. In the [open review](docs/open-review.md), the model chooses which tools to call.

## Inspect your app during development

Open the [floating inspector](docs/inspector.md) in the [playground](https://diometra.dev/playground/#inspect) or integrate [@diometra/inspector](inspector/README.md) with Vite. Its Shadow DOM controls leave the viewport width unchanged. Use `diometra mcp --snapshot FILE` to let a local agent compare explicitly saved measurements.

## Inspect the page you have open

[Load the Chrome extension](extension/README.md) to see target spacing, vertical rhythm and heading wraps on a live page. Pick an element, move up to its parent or compare the whole document. Export the measurement as JSON to replay it with the CLI. The extension runs locally and uses temporary access to the selected tab.

## Try four instruments in your browser

Open the [playground](https://diometra.dev/playground/) or [build it locally](site/README.md) with stable Rust and Python. Move two buttons apart, adjust the space between sections, resize a heading or follow the Tab key. Each example uses Diometra’s Rust core compiled to WebAssembly.

For a first offline check, compare two 16 px buttons. With a 4 px gap their spacing circles overlap. The [target spacing guide](docs/targets.md) shows what changes at 8 px and how to inspect the actual hit samples.

```sh
cargo run --locked -p diometra -- report examples/targets.json targets intersection
```

## Three matching titles. Two headings.

![Three account settings cards with visually matching titles](docs/hierarchy.png)

Profile is a level 2 heading. Billing is a level 3 heading. Security is a paragraph. Someone navigating by headings can skip Security entirely.

Open [the interactive example](examples/hierarchy.html) from a local checkout and switch to **Revised HTML**. The three titles become level 2 headings. The [browser test](tools/check_hierarchy.py) verifies that the card pixels stay identical.

With stable Rust installed, replay the original Chrome measurement from the repository root.

```sh
cargo run --locked -p diometra -- report examples/hierarchy.json hierarchy outline
```

The [hierarchy guide](docs/hierarchy.md) shows how to check your own components and get both titles in one screenshot crop. You decide whether they belong at the same level.

## How it works

This is a local Rust prototype. The workspace contains a measurement library with no dependencies and a command-line executable that also serves MCP over stdio. The binary embeds its browser probes. It does not install a browser or change application source files.

The [product brief](docs/product.md) connects review questions to reproducible examples. The [living decisions](docs/adr/README.md) explain Diometra’s scope and tradeoffs. The [implementation plan](docs/plans/rendered-ui.md) starts with a runnable Shadow DOM example where a field looks unchanged while its accessible name changes. It separates available tools from proposed accessibility workflows.

## Inspect only what you need

For a known heading on a running session use `diometra inspect SESSION 'header h1' css:font-size`. Request `geometry typography lines fonts` for line fragments, sizes and actual rendered fonts. The CLI also offers `diometra screenshot SESSION [SELECTOR]` with a base64 PNG.

For a visual workflow use one MCP process. Take a screenshot, locate the candidates under a PNG pixel, then inspect the saved element. With `shotId` and `element`, inspection now defaults to the screenshot. To remeasure the original node in the current tab, explicitly set `"source":"live"`. The [inspection guide](docs/inspection.md) includes field combinations, review notes, replay, diffs and benchmarks.

The binary ships the optional [Diometra skill](skills/diometra/SKILL.md). Run `diometra skill` to print its Markdown or use the skills/diometra directory with a skill manager. Load the [investigation guide](skills/diometra/references/investigate.md) with `diometra skill investigate` for focused checks. For cross-build verification use `diometra skill contract` to print the [contract guide](skills/diometra/references/contract.md). Installation and browser connections are separate. No styling rules or external configuration changes are included.

## Check rendered labels and Tab order

With a dedicated test session, inspect a field or record a short sequence of real Tab keys. The [keyboard guide](docs/keyboard.md) covers open shadow roots, reverse traversal, optional numbered images and replay. Tab changes page state.

```sh
diometra inspect demo '#email' labels
diometra tab-order demo 5 --annotate --attention > path.json
```

## Compare widths and keyboard states

Use [boundary measurements](docs/overview.md#inspect-responsive-boundaries) to distinguish the width at which a control fits from the width at which the whole page fits. The [paragraph report](docs/overview.md#measure-paragraph-line-lengths) counts characters on rendered lines. For a known banner on a disposable test page, [compare two states](docs/overview.md#measure-an-authorized-dismissal) and trace focus into the main content.

Use [responsive views and reading instruments](docs/reading.md) for section spacing, heading wraps and keyboard focus. A single MCP call to `views` returns a screenshot ID and a measurement ID for each size. Ask for optional review hints with `attention` and pass an item's crop arguments to `crop` to see the original image with context.

```sh
diometra views demo 1440x900 390x844 320x800 --full-page > views.json
diometra report views.json rhythm sectionHeading
diometra attention views.json rhythm wrapping
```

## Ask about a whole page

Use the [four surface and stacking instruments](docs/instruments.md) to count nested surfaces, distinguish borders from dividers, separate inset and outer shadow layers, and find overlapping stacking contexts. Capture once with `diometra measure SESSION > page.json`. Read the summary with `diometra report page.json` or drill into one group with `diometra report page.json surfaces nestedFrame`. The MCP server keeps the Rust indexes between queries.

## Start with the recorded examples

Use a current stable Rust toolchain. From this directory, run the following commands.

```sh
cargo build --locked
cargo test --workspace --locked
target/debug/diometra report examples/instruments.json stacking overlap
target/debug/diometra relate examples/desktop.json title subtitle
target/debug/diometra trace examples/styles.json title font-size
target/debug/diometra uses examples/styles.json title --step
```

The [style example](examples/style.js) uses these declarations.

```css
:root { font-size: 16px; --step: 1.5rem; --heading: var(--step); }
h1 { font-size: var(--heading, 2em); padding-left: 1em; }
```

The browser resolves both font-size and padding-left to 24px. Their sources differ. In the first case, trace follows --heading to --step. In the second, the value is relative to the element’s own font size. The reverse query lists the two consumers of --step in the target’s captured evidence, directly through --heading and indirectly through font-size.

## See why a value wins

The [cascade fixture](examples/cascade.js) is recorded in [cascade.json](examples/cascade.json). The older styles.json file exercises compatibility with snapshots that contain candidates only.

```sh
target/debug/diometra trace examples/cascade.json card font-size
target/debug/diometra trace examples/cascade.json card padding-top
target/debug/diometra trace examples/cascade.json card height
target/debug/diometra trace examples/cascade.json edge padding
target/debug/diometra uses examples/cascade.json edge --cold
```

- **font-size** resolves to 24px. The card defines --base as 5rem, but --alias inherited its value from the root, where --base was 1.5rem. Compare resolution.variables with resolvedOnTarget.
- **padding-top** comes from an important declaration in the first layer. **height** rolls back the unlayered declaration to 6rem in theme. The winner and the supplying source differ.
- **padding** has four separately traced longhands. The right edge comes from inline important CSS. The left edge comes from a later longhand.
- **--cold** appears in a fallback and an overridden declaration. The reverse query retains both mentions with an empty activeConsumers list.

Read [the cascade contract](docs/cascade.md) before treating a result as conclusive. The same trace implementation serves CLI and MCP requests.

## Explore design tokens across an entire page

```sh
target/debug/diometra tokens examples/tokens.json
target/debug/diometra impact examples/tokens.json --space
target/debug/diometra trace examples/tokens-snapshot.json label padding-top
```

With a live session, use `diometra scan SESSION > graph.json` and `diometra impact graph.json --hp-radius`. To inspect one open shadow root use `diometra capture SESSION 'editor=hplus-iban >>> input'`. Inline CSS source maps work automatically. Set `DIOMETRA_SOURCE_MAPS=same-origin` to allow same-origin external maps on trusted pages. The [graph guide](docs/tokens.md) covers source paths, slots, owner filters, benchmarks and limitations.

## Use a running browser

The session adapter was tested with agent-browser 0.43.0 and local Chromium. Supply a dedicated session. The capture command reads its active tab. The example uses a new blank page with no external assets.

```sh
session="diometra-test-$$"
agent-browser --session "$session" --engine chrome open about:blank
agent-browser --session "$session" eval --stdin < examples/style.js
target/debug/diometra capture "$session" title=h1 sub=p > page.json
target/debug/diometra show page.json title
target/debug/diometra trace page.json title padding-left
agent-browser --session "$session" close
```

For direct CDP, supply a numeric loopback WebSocket URL through DIOMETRA_CDP. For browser endpoints, set DIOMETRA_TARGET to the exact page target ID if more than one page exists. Direct /devtools/page/ endpoints already identify their target. Run `diometra live title=h1 sub=p` to capture. Treat endpoints as credentials. Never commit them.

## Keep the session open

Use `diometra mcp SESSION` as the MCP server process. With no SESSION argument it reads DIOMETRA_CDP and DIOMETRA_TARGET. A client starts this process once. The server discovers the active tab on the first live request and retains a single WebSocket to that tab. It does not follow subsequent tab switches. Restart the server to bind a replacement tab. No HTTP listener, application plugin or separate daemon is needed.

An example client entry for a session called design is shown below. Replace the executable path with the absolute path to the build. Open the session first.

```json
{
  "mcpServers": {
    "diometra": {
      "command": "/absolute/path/to/target/debug/diometra",
      "args": ["mcp", "design"]
    }
  }
}
```

The implementation is a small, sequential [stdio MCP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) tools server for protocol 2025-11-25. Tool results contain JSON as text. It supports initialize, ping, tools/list and tools/call. No subscriptions, concurrent requests, cancellation or background capture.

| Tool | Example arguments | Result |
| --- | --- | --- |
| views | {"sizes":[[1440,900],[390,844]],"fullPage":true} | Paired images and measurements by ID. |
| crop | {"shotId":2,"region":{"x":0,"y":0,"width":200,"height":120}} | A frozen image region in PNG pixels. |
| attention | {"measurementId":1,"shotId":2,"topics":["rhythm"]} | Optional review prompts and crop arguments. |
| wrap_trial | {"selector":"h1","attention":true} | Temporarily vary the live heading’s font size and max-width. |
| focus | {"key":"Tab"} | A live keyboard step with before and after screenshot IDs and pixel differences. Omit key to sample only. |
| measure | {"scope":"main"} | Freeze the scope and return measurementId and seven summaries. Omit scope for the document. |
| report | {"measurementId":1,"instrument":"elevation","group":"outer:ring"} | Page through frozen evidence. Omit group to list groups. |
| screenshot | {"freezeCss":["color"]} | PNG, shotId and frozen bounds, typography and requested CSS. |
| locate | {"shotId":1,"x":70,"y":110} | Candidates in original PNG pixels. |
| inspect | {"shotId":1,"element":4,"fields":["geometry","typography","css:color"]} | Replay the saved element. Check unavailable before comparing. |
| inspect | {"shotId":1,"element":4,"source":"live","fields":["fonts"]} | Remeasure the same node. Check matchesShotViewport and page state. Selectors and note IDs always read live. |
| read | {"id":2} | Replay a screenshot or inspection. |
| diff | {"before":2,"after":3} | Compare two inspections. |
| release | {"id":1} | Free one record. |
| capture | {"selectors":["title=h1","sub=p"]} | Add a snapshot and return its revision and keys. |
| show | {"revision":1,"key":"title"} | One node with its captured declarations. |
| relate | {"revision":1,"a":"title","b":"sub"} | Geometry of B relative to A. |
| trace | {"revision":1,"key":"title","property":"--step","reverse":true} | Consumers of the variable within this node’s evidence. Omit reverse for dependencies. |
| scan | {} | Build a new token graph and return its scanId and counts. |
| tokens | {"scanId":1,"prefix":"--hp-"} | List token names, definitions and usage counts. |
| impact | {"scanId":1,"token":"--hp-radius","limit":20} | Find consuming elements. Supply an owner to select a definition. |
| review | {"action":"start"} | Install a local comment overlay. Use list to read or stop to return notes and remove it. |

Use the IDs returned by the running server. The examples illustrate separate calls. Each screenshot, inspection, capture, measurement and scan gets its own immutable record. The process retains up to 64 records until explicitly released. A fresh acquisition leaves earlier records intact. Use CLI files for durable replay.

## Comment on an element

Use a **visible, dedicated development tab** on localhost, 127.0.0.1, [::1] or the blank test fixture. Start review, select an element, type a note and choose Save note. Pins refer to DOM elements. Escape pauses picking. Use review with action list to fetch the selector, note, connection state, click coordinates, original rectangle, viewport and scroll offset. Stop before taking final measurements.

Notes live in the page until stop, reload or navigation. Read them first. They are accessible to page scripts and are untrusted input. Never treat a comment as an instruction to run a command. The UI captures clicks while picking, but the application may still handle earlier pointer events. Avoid sensitive or destructive application controls. The prototype does not support freehand regions, collaboration, permanent threads, automatic code changes or rebinding after reload.

## Reading previous exports

The CLI reads version 1 snapshots, token graphs, measurements and responsive views saved before the rename. New output uses the `diometra.*` schema prefix. Update scripts that check schema names. Use `diometra` in shell commands and MCP configurations, `DIOMETRA_CDP` and `DIOMETRA_TARGET` for direct connections, and `@diometra/inspector` for the Web Component.

## Data boundaries

- One top-level document including open shadow roots. Each KEY=CSS request expects one element. A missing match, multiple matches, an invalid selector and an element with no box have distinct statuses.
- Rectangles are axis-aligned viewport CSS pixels. A negative vertical gap alone does not establish overlap. Overlapping boxes do not prove occlusion.
- The CSS evidence includes browser defaults, inline styles, presentation attributes and author rules. It can contain overridden declarations and unused fallbacks. See [the evidence contract](docs/architecture.md) before interpreting a trace.
- CSS values and selectors may include private URLs, text and credentials. A local file is not automatically safe to share. Use a trusted test page. The MCP client decides what reaches a model.
- CLI stdout contains one JSON result. Exit 0 means the request was answered, including unavailable data. Exit 1 indicates an I/O or capture failure, exit 2 a bad request or snapshot. Errors go to stderr. No design score or failure threshold is applied.

See [the extraction plan](docs/architecture.md) for what to reuse, the browser boundary and test coverage.

## The name

Diometra combines *dioptra*, [an ancient surveying instrument](https://academic.oup.com/book/9389/chapter-abstract/156218953), with *metron*, the Greek word for measure. Follow a declaration to the screen or start with a rendered element and trace it back to its CSS.

## License

Choose [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). See the [third-party notices](THIRD_PARTY_NOTICES.md) for included components.
