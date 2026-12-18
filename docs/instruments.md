# Four questions about a rendered page

Use `measure` once for a whole document or one unique scope. `report` answers questions about that moment. These four indexes share rows with the [rhythm, wrapping and focus instruments](reading.md). The caller chooses what deserves attention.

## Reproduce the workflow

With a release build and a running agent-browser session named demo, run these commands from the workspace root.

```sh
target/release/diometra measure demo > page.json
target/release/diometra report page.json
target/release/diometra report page.json surfaces nestedFrame
target/release/diometra report page.json borders - 0 100
target/release/diometra report page.json elevation outer:hardOffset
target/release/diometra report page.json stacking overlap
```

Use `examples/instruments.json` in place of page.json for offline replay. To narrow acquisition use `measure demo '#panel'` or `measure demo '#host >>> #surface'`. A scope includes itself. Ancestors outside it are unavailable for grouping. Use the full document for stacking questions that cross component boundaries.

The CLI writes a versioned `diometra.measurement/1` snapshot. Each offline report rebuilds the indexes. For repeated queries keep `diometra mcp demo` running. One browser evaluation creates the snapshot and one Rust pass builds the indexes. The MCP client receives a summary and an ID. The raw rows stay in the server.

| MCP tool | Arguments | Evidence |
| --- | --- | --- |
| measure | `{}` | Summary across all captured instruments and a measurementId |
| report | `{"measurementId":1,"instrument":"borders"}` | Available groups with distinct element and occurrence counts |
| report | `{"measurementId":1,"instrument":"borders","group":"frame","limit":3}` | Selectors and all four edges for the first three frames |
| report | `{"measurementId":1,"instrument":"elevation","group":"inset:hardOffset"}` | Ordered shadow layers and their placement |
| inspect | `{"selector":"#action","fields":["trace:box-shadow"]}` | New live declaration and variable evidence |
| release | `{"id":1}` | Free the measurement |

Use the returned ID. A report without an instrument replays the summary. Groups are sorted by exact key. Within each group, elements follow the original traversal. The default page size is 25 groups or five elements. Use offset and limit (1–100) and check total. The CLI accepts `report FILE INSTRUMENT GROUP OFFSET LIMIT`. The group `-` pages through the group list. A missing exact key yields `observed: false` and an empty list. Check the spelling against the list before interpreting absence.

IDs and example numbers are zero-based **row offsets within this measurement**. The measurementId itself is a separate server record ID. A selector locates the same DOM position only while the page is stable. Inspect the returned selector for original units, layers, variables and source maps while that state is still present. Verify the computed value still matches. After a resize, focus change or mutation acquire another measurement. A report never refreshes old evidence.

## What to measure

| Instrument | Question suggested by Effective Agent | Groups to read |
| --- | --- | --- |
| surfaces | [Does each level add a distinct grouping or action?](https://github.com/sebastian-software/effective-agent/blob/3efc2ce7949bd7039ec245fd4ebe0387862297f8/skills/effective-web/references/layout-spacing.md#L55-L66) | `nestedFrame`, `directNestedFrame`, `nestedFrameControl`, `nestedFrameOther`, `depth:N`, `combination:…` |
| borders | [Which lines divide sections, and which enclose them?](https://github.com/sebastian-software/effective-agent/blob/3efc2ce7949bd7039ec245fd4ebe0387862297f8/skills/effective-web/references/fundamentals.md#L67-L75) | `frame`, `mixedFrame`, `single`, `partial`, `sides:bottom`, `line:…`, `recipe:…`, `outline` |
| elevation | [Which signals change across themes or states?](https://github.com/sebastian-software/effective-agent/blob/3efc2ce7949bd7039ec245fd4ebe0387862297f8/skills/effective-web/references/dark-mode.md#L104-L156) | `outer:ring`, `inset:hardOffset`, `outer:offsetBlur`, `multiple`, `layer:…`, `recipe:…`, `unparsed` |
| stacking | [What context and overflow ancestors surround an overlay?](https://github.com/sebastian-software/effective-agent/blob/3efc2ce7949bd7039ec245fd4ebe0387862297f8/skills/effective-web/references/dialog-modal.md#L99-L115) | `numeric`, `inactiveZ`, `parent:ID:z:VALUE`, `reason:transform`, `underOverflow`, `topLayer`, `overlap` |

### Counting rules

- **Scope.** The top document, open shadow roots and assigned nodes are traversed in composed order. Selectors follow DOM ownership. A slotted button still has a light DOM selector. Rows include potential context ancestors without positive area. Boxes require positive bounding dimensions, visible computed visibility and browser box availability. Hidden subtrees and zero-opacity branches are excluded. Offscreen boxes count. This is a layout inventory. It cannot certify visibility through clipping or other layers. No iframe contents, closed-root internals, pseudo-elements, SVG strokes or text shadows are measured.
- **Surfaces.** Any nontransparent background color, background image reference, four-sided border or candidate shadow qualifies. Body and root can qualify. A surface can match several signals. Background image pixels and URLs are omitted. Nesting requires a composed ancestor whose bounding rectangle contains the child rectangle. Depth starts at one. Insets refer to the nearest enclosing surface. The nearest enclosing frame is tracked separately for framed children. Direct nesting means that the nearest surface is that frame. Control labels come from a short list of native tags, links and explicit roles in the [probe](../probes/measure.js). Other elements may also be interactive.
- **Borders.** Count computed nontransparent edges with positive width and a style other than none or hidden. A single edge, two or three edges, and a frame are disjoint categories. A mixed frame has unequal edge tuples. Line groups count both edges and elements. A recipe includes the ordered sides. Edges and insets run top, right, bottom, left. Each line is [width in CSS px, style, color]. Radius values start at top left and run clockwise. Outlines and border image references are independent. The border inventory does not simulate image paint or collapsed table borders.
- **Elevation.** One computed box-shadow list is one recipe. Repeated layers increase occurrences. Color, inset, x, y, blur and spread remain available. Zero-alpha layers and unblurred layers whose offset distance plus spread is at most zero are retained and excluded from candidates. A ring has zero offset and blur with positive spread. Inset and outer layers may coexist. An offset without blur could mark a selected tab. No style score follows from the shape. See [the adapted Impeccable functions and license](../THIRD_PARTY_NOTICES.md#impeccable).
- **Stacking.** Numeric z-index values include static non-items, reported separately as inactiveZ. Context triggers are inferred from computed properties and modal, popover and fullscreen states. See [MDN on stacking contexts](https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/Positioned_layout/Stacking_context). These are candidates, especially for animations, containment, generated boxes, transforms on inline elements and will-change. Each context reports its nearest inferred parent and nearest non-visible overflow setting. The top layer is compared separately. Only peer context bounding boxes with positive area are compared. After 50,000 comparisons the report flags incomplete results. Up to five peer examples per element carry intersection area in square CSS pixels. Overlap and overflow are clues. Confirm actual clipping and paint order in the browser.

The probe avoids page text, input values and image URLs. IDs, selectors and styles can still identify private content. Keep recordings local when needed.

## Checks and timings

Run `cargo test --workspace --locked` for replay. Run `cargo build --release --locked` and `python3 -B tools/check_instruments.py` for a dedicated local Chromium session with a slotted button, closed details, visible popover and overlapping contexts. Pass `--record` to replace the example snapshot.

Local release build with agent-browser 0.43.0 and Chrome 151.0.7922.71. Six warm MCP requests per synthetic size. Each report retrieved the first three frames. The round trip includes JSON transport and client decoding.

| Repeated framed divs | Median acquisition | Median report | Summary response |
| ---: | ---: | ---: | ---: |
| 100 | 5.44 ms | 0.12 ms | 981 bytes |
| 5,000 | 199.27 ms | 0.36 ms | 989 bytes |

The summary size measures the MCP response to the agent. The browser still transfers computed rows to Rust. Page structure, nesting and style variety affect both time and memory. Use `inspect` for a known single property.
