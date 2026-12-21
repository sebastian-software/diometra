# Responsive views, reading order and focus

Run `diometra mcp SESSION` in a dedicated local test tab. Each view is a screenshot and a measurement of one layout. View changes can run resize handlers. Use stable test data. Test keyboard interactions in a disposable state. Avoid sensitive content in images, selectors and accessible names.

## Start with an image, then ask for evidence

Each line is an MCP tool name and its arguments. Substitute IDs from the response. The example uses the first measurement and its paired screenshot.

```text
views       {"sizes":[[1440,900],[390,844],[320,800]],"fullPage":true}
read        {"id":2}
attention   {"measurementId":1,"shotId":2,"topics":["rhythm","wrapping"],"limit":5}
report      {"measurementId":1,"instrument":"rhythm","group":"sectionHeading"}
report      {"measurementId":1,"instrument":"wrapping","group":"multiline"}
crop        {"shotId":2,"region":{"x":0,"y":0,"width":300,"height":120}}
release     {"id":1}
release     {"id":2}
```

`views` returns metadata, including shotId and measurementId for each size. Use `read` to fetch an individual PNG. With a matching shotId, each attention item includes ready-to-use `crop` arguments when the target is inside the image. A null crop means the target is outside the captured area. A mismatched pair is rejected.

`crop` decodes the frozen PNG in Rust, without a second browser capture or a second image record. Coordinates are original image pixels. Add the returned sourcePixels x and y to points in the crop before calling `locate` on the original shotId. Pass the element and shotId to `inspect` to read the saved geometry and typography. Add `"freezeCss":["color","gap"]` to `views` to save those additional computed properties. The page returns to its original width after views. Explicit `"source":"live"` reads the node at that current width. See [snapshot and live inspection](inspection.md#snapshot-or-live). Never pass a measurement row ID as an indexed screenshot element.

For a [desktop and mobile comparison](overview.md#compare-desktop-and-mobile), check `responsive.headings` on the second view or call `compare` with an earlier element ref and the new shotId.

Views default to viewport images and DPR 1. Supply 1–6 pairs in CSS px, each axis 1–8192, integer dpr 1–3, and at most 32 million raster pixels per shot. The optional scope restricts the measurement only. Screenshots can include content outside that scope. Each view uses two of the session’s 64 records.

The browser starts each requested size at the top of the document. Diometra waits for fonts and two animation frames, brackets each screenshot with two measurement reads, and discards changing pairs for up to five attempts. A retry waits 120, 240, 480 or 960 ms before settling again. Only passive capture is retried. The stored shot reports `attempts`. This samples stability. Paint-only changes, lazy content, animations and asynchronous application activity can still affect the image. Use a settled page. Diometra restores dimensions, device scale and window scroll on success and on capture errors. Resizes can cause persistent app state changes. The test emulates window dimensions, with no attempt to restore another client's full device profile, touch behavior, selection or internal scroll containers.

## Three additional instruments

All three are included in new `measure` and `views` records. The four original indexes remain available for older recordings. A missing readingVersion yields an explicit error for the new queries.

### Rhythm

`sectionPair` compares adjacent in-flow sections, articles, fieldsets and explicit group or region roles under the same composed parent. `sectionHeading` follows the section’s labelled heading where present, otherwise the first in-flow heading. A heading can be inside extra wrappers. `labelledBy` exposes explicit references. `heading` also includes other headings and legends. `paired` and `incomplete` separate available and missing comparisons.

`boxGap` is the signed separation of the border boxes. `beforeGroup` adds facing border widths and padding to estimate the distance between content boxes. These are geometric measurements. A centered child, extra internal wrapper, transform or text leading may change the visually perceived gap. `headingToBody` measures the gap to the following flow box, looking through enclosing wrappers without leaving the section. In a pair without a heading, `insideGroup` can use the first two in-flow child boxes of the second group. Side-by-side boxes without horizontal overlap have no vertical gap. Hidden or out-of-flow peers do not establish adjacency. The algorithm follows composed traversal order, which can differ from CSS visual order. A section boundary is evidence of a relationship, never a required minimum spacing.

### Wrapping

`all`, `multiline`, `lines:4` and `unknown` expose heading measurements. The probe reads text node Range fragments, including inline spans, without returning their strings. Rust merges coincident bands with a center tolerance of 35% of the smaller fragment height. Widths are horizontal extents in CSS px. Non-horizontal, missing, truncated (512 fragments) or ambiguous measurements can have null line counts. Superscripts, columns and large font differences may need a visual check. The explicit break flag denotes a br element.

`wrap_trial {"selector":"h1","attention":true}` is a separate live experiment. One visible heading is measured at its original style, 85% font size, no max-width, and both changes. It restores the inline style and window scroll and checks the resulting heading. Inline mutations can trigger observers and layout effects. Use only in a controlled tab. Compare the returned effective widths and font sizes to verify that the changes took effect. The experiment is never run by measure, views or attention.

### Focus

`report` with instrument `focus` and group `active` reads the measured focus target, open shadow chain, focus-visible status, outline, shadow and five candidate hit points. These are point samples. Pointer targeting cannot prove painted visibility. A missing element in a scoped or hidden subtree can leave the group empty.

`focus {}` captures the current state, including a screenshot ID and Chrome’s accessible name, role and ignored state. `focus {"key":"Tab","attention":true}` sends one real navigation key between two states. Supported keys are Tab, Shift+Tab, Escape and the four arrow keys. This action may change page state. Repetition and exit decisions belong to the caller. The pixel delta covers the entire viewport. The bounds array is [x,y,width,height] in image pixels. Scroll changes are reported as viewport-changed. Other movement on the page may contribute to the difference. Use `read` or `crop` on the returned shots. Focus evidence alone cannot establish WCAG conformance or screen reader behavior.

## Optional attention profile

For [title comparisons](hierarchy.md), opt in to hierarchy during capture. Those measurements use reading/2 and add the hierarchy topic. The following defaults describe captures without hierarchy.

Plain measurement and report contain facts. Call `attention` explicitly for the versioned `reading/1` review hints. The default is all three topics, up to 25 items in traversal order. Use limit 1–100. The optional boolean on focus and wrap_trial enables their own hints.

| Observation | Trigger |
| --- | --- |
| group-gap-inversion, equal-group-gaps | The outer gap is smaller than or equal to the inner gap. Suppress this prompt when a facing border, a horizontal rule or a change in fill suggests separation. |
| overlapping-flow-boxes | A signed gap is negative. Check ordering, transforms and intended overlap. |
| many-heading-lines, short-final-line | At least four measured lines or a final line shorter than 45% of the widest. Ignore explicit br breaks for this prompt. |
| combined-change-only, line-count-sensitive | The combination alone or one individual variation reduced the number of lines in an explicit trial. |
| focus-hit-mismatch, partial-focus-hit, no-in-viewport-samples | No hits, some misses, or no points available in the viewport. |
| active-outside-measured-boxes, focus-moved-without-pixel-change | A live active target was absent from the box inventory, or the target selector changed without a viewport pixel change. |

These thresholds are provisional. A short last line, tight spacing or a covered point can be appropriate. Inspect the surrounding image and the task before proposing changes.

## CLI and offline replay

```sh
diometra views demo 1440x900 390x844 320x800 --full-page > views.json
diometra report views.json rhythm sectionHeading
diometra report views.json wrapping multiline
diometra attention views.json rhythm wrapping
diometra focus demo Tab --attention > focus.json
diometra wrap-trial demo h1 --attention
diometra report examples/reading.json rhythm sectionPair
diometra attention examples/reading.json focus
```

CLI views writes a JSON bundle with PNGs and raw measurements. Use `--dpr=2` for denser rasters. Both report and attention can read a bundle or a single measurement offline. CLI focus embeds its PNGs. Use MCP for incremental image retrieval and offline cropping. Run `cargo build --release --locked` and `python3 -B tools/check_reading.py` to test Chrome. Pass `--record` only when replacing the reading fixture.
