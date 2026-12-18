# Page-wide token dependencies

A scan builds a reverse index for a single rendering of a document. It answers which CSS properties currently depend on a given custom property and where the engine found its definition. A dependency can survive a token edit without any visible change, for example when a value is clamped. To verify a change, take another measurement after editing the page.

## Try the included recordings

```sh
cargo build --release --locked
target/release/diometra tokens examples/tokens.json
target/release/diometra impact examples/tokens.json --space
target/release/diometra impact examples/tokens.json --space 0
target/release/diometra trace examples/tokens-snapshot.json label padding-top
```

The [test page](../examples/tokens.js) contains three open roots, a slotted label, a shared stylesheet created with CSSStyleSheet and a mapped inline stylesheet. Two elements define --space. Element 0 supplies four uses on three elements. Element 10 supplies the nested button's left margin. The right margin of that same button reads an alias defined at the root and stays at 24px even though the local --space is 3rem. A lookup by name alone would miss this distinction.

To record the page again, run these commands from the project root.

```sh
set -eu
session="diometra-tokens-$$"
agent-browser --session "$session" --engine chrome open about:blank
trap 'agent-browser --session "$session" close' EXIT
agent-browser --session "$session" eval --stdin < examples/tokens.js
target/release/diometra scan "$session" > target/tokens.json
target/release/diometra capture "$session" 'editor=x-editor >>> input' \
  'nested=x-outer >>> x-inner >>> button' 'label=strong' > target/details.json
target/release/diometra impact target/tokens.json --size
target/release/diometra trace target/details.json editor width
```

## Two views of a page

Use **scan** for discovery. The browser enumerates elements in the current document and recursively visits open roots. Diometra keeps temporary object handles, pipelines CDP requests in groups of 32 and reads computed context in batches. The browser supplies ordered matches for each element. Rust resolves the cascade, records winning custom declarations and indexes dependencies of consuming CSS properties. Only the compact graph survives a scan. A final check rejects a change to the sequence of elements. Concurrent edits to attributes, slot assignment or styles can still race capture.

Use **capture** for selected elements, including the selectors returned by **impact**. A space-delimited ` >>> ` starts a query inside each matching host's open root. This separator is reserved by Diometra. The returned positional selectors are valid for that document structure. The detailed snapshot holds geometry, CSS rules, source ranges and variable branches. It can be replayed independently of the graph.

For MCP, call scan once and pass its scanId to tokens or impact. An optional prefix filters token names. The default page contains 50 entries. Use offset and limit (1–500) to paginate. A successful rescan adds an immutable graph. Previous scan IDs and capture revisions remain usable until released. See [session storage](inspection.md) for limits.

## Read the graph

- **elements** is a zero-based array. Each entry identifies its tag, position, DOM parent, nearest shadow host, assigned slot, part names and inheritance parent. All IDs are local to a scan. Form values and text nodes are outside the projection.
- **definitions** is keyed by the defining element within each token name. The declaration includes the authored value and source coordinates if available. Its references list includes syntactically mentioned fallback names. An owner filter on impact selects one definition. MCP pages include relevant definitions when the complete list would exceed the page size.
- **active** records var() calls that supplied a value to a winning property, including transitive aliases. **fallback** records calls that selected their fallback and includes the fallback expression. Overridden declarations and skipped fallback branches do not produce active edges. A token used only as a default can therefore have zero definitions.
- Each edge identifies the receiving element and property, computed value, the element where the CSS property was applied, and the immediate referencing declaration (from, fromElement). Definition points to the effective supplying element when one exists. Inherited properties and individual shorthand longhands may produce multiple edges. Impact counts distinct elements separately per branch. An element can occur in both counts.
- **unresolved** stores element, property and reason for cases the resolver could not confidently attribute. Inspect the [cascade limitations](cascade.md). The graph indexes paths to CSS properties. It does not simulate changes to inactive selectors, unused aliases, media conditions, paint, layout or JavaScript consumers.

## Web Components

The [CSS Shadow specification](https://drafts.csswg.org/css-shadow-1/) defines the inheritance path through a slot. The probe follows assignedSlot before parentElement and crosses an open root via its host. The trace retains the tree ID exposed by Blink, which is independent of graph element IDs. It uses Blink's rule order and handles common :host, ::slotted and ::part interactions with inline styles. Complex selector combinations, forwarded parts, nesting and multiple encapsulation levels with competing !important declarations can still yield incomplete or incorrect attribution. Missing tree information for known boundary selectors makes selection ambiguous. Closed and browser-internal roots, iframe documents and pseudo-elements are outside the scan. A closed host can look like an ordinary element. The review overlay has no new shadow selection support.

## Source maps

The [source map standard](https://tc39.es/ecma426/) defines zero-based lines and UTF-16 columns. Diometra decodes regular v3 maps from the sourceMapURL in Chrome's stylesheet header using oxc_sourcemap. It looks up each declaration's start within the CSS file. It honors sourceRoot and resolves paths relative to the map, or to the stylesheet for an inline map. Original reports exact for a segment starting at the same column, precedingSegment for a preceding mapping on the same line, or unmapped when no usable segment covers the position. Exact describes the mapping coordinates. A compiler may map several declarations to one mixin.

Inline data URLs work by default. To allow external maps, set DIOMETRA_SOURCE_MAPS=same-origin on the capture, scan or MCP process. Only enable this for trusted pages. The page performs an HTTP(S) fetch restricted to its own origin, with credentials omitted, no redirects and a three-second timeout. CSP or authentication can prevent a load. The decoded map limit is 4 MiB. Disabled, invalid and unavailable maps have explicit statuses. No link means no original field. Map bodies, original source contents and map URLs are not exported. Treat paths, CSS values and selectors as potentially private. Diometra does not read local source files, compose map chains, decode indexed sections or infer positions in JavaScript template strings from a JavaScript bundle map.

## Performance

Run `python3 tools/bench.py` after building in release mode. The script starts a dedicated blank Chrome tab and a persistent MCP process. It creates rows plus one shadow input for every ten rows. Each size uses three scans and thirty impact calls requesting the first twenty results for --space. Timings include local stdio round trips and client decoding. Browser startup and server discovery are outside the measurements.

| Elements | Open roots | Active elements | Median scan | Median impact |
| ---: | ---: | ---: | ---: | ---: |
| 124 | 10 | 110 | 70 ms | 0.48 ms |
| 1,204 | 100 | 1,100 | 759 ms | 0.59 ms |
| 6,004 | 500 | 5,500 | 3,629 ms | 0.89 ms |

Local macOS run with Chrome 151.0.7922.71, agent-browser 0.43.0 and Rust 1.100.1. The largest scans took 3.63, 3.56 and 3.88 seconds. In an earlier run of the optimized scan the median was 4.30 seconds. Expect machine and load variance. Each scan still requests matching CSS for every element. Impact visits the requested token's edges and serializes the selected page.

A second local fixture bundled the iban, field and switch entry points from html+ commit 387ed96 with esbuild. The page repeated 100 groups of hplus-iban, hplus-field wrapping a native input, and hplus-switch, alongside a small slot and part test. The complete 812-element page had 301 open roots and 101 assigned elements. Three scans with same-origin source maps enabled took 1.59, 1.63 and 1.62 seconds. The graph found 200 active elements for --hp-radius and 300 for --hp-shadow-inset. CSS complexity and the number of declarations matter as well as element count. No html+ code is bundled in Diometra.
