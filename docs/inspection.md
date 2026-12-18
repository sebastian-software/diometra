# Inspect a heading from a screenshot

Run one Diometra MCP process attached to a dedicated Chrome tab. The [bundled skill](../skills/diometra/SKILL.md) describes the available measurements. The agent chooses what to request. It can start with one CSS property, with a group of elements, with an image, or with a review pin.

## Choose a starting point

The examples below show MCP tool names and arguments. Substitute IDs returned by the running server.

```text
inspect    {"selector":"header h1","fields":["css:font-size"]}
inspect    {"selector":"header small, header h1, header p","limit":3,"fields":["geometry","typography","lines","fonts"]}
```

A selector must resolve to one element unless a limit of 1–50 is supplied. With a limit, results include matched, truncated and items in query order. Each item reports the tag and requested fields. For several matches in open shadow trees use the space-delimited >>> separator. Select one target for accessibility, [field labels](keyboard.md) or provenance. For an exact relationship between named elements use capture then relate.

```text
screenshot {}
locate     {"shotId":3,"x":70,"y":110}
inspect    {"shotId":3,"element":4,"fields":["geometry","typography","lines","fonts"]}
inspect    {"shotId":3,"element":4,"fields":["trace:font-size"]}
```

On the [test header](../examples/header.js) the target is an h1. The browser reported Georgia, 28 glyphs, 48px type and 52.8px line height. The two text fragments were 329.19 and 304.72 CSS pixels wide. Its font size came from --heading set to 3rem. A font-family list alone cannot tell you which face rendered the glyphs.

| Field | Observation | Work |
| --- | --- | --- |
| geometry | Bounding rectangle in viewport CSS pixels | DOM geometry |
| layout | Box spacing, parent layout, adjacent element boxes | Selected contextual reads |
| typography | Computed font stack, size, weight, spacing, line height, alignment and wrapping | Selected style reads |
| lines | Rectangles for descendant text fragments in viewport CSS pixels | DOM ranges, no text returned |
| fonts | Faces, custom-font flag and glyph counts for child text | Chrome CSS.getPlatformFontsForNode |
| css:PROPERTY | One resolved value, including custom properties | getComputedStyle |
| trace:PROPERTY | Resolution, winning declaration, variables and original position when known | Full matching CSS evidence for this element, filtered response |
| accessibility | Accessible name, role and ignored state | Partial Chrome accessibility tree |

Request 1–32 fields. Fragment rectangles can represent multiple inline runs on a line. They are not typographic baselines. Chrome can return an empty fonts array when text lives in child elements. Inspect the text-bearing element. Names, style values and images may reveal sensitive content.

## Coordinates and timing

Screenshot returns JSON metadata plus an MCP image block. Default is the viewport. Choose one of fullPage, selector or region. Region uses viewport CSS pixels. For example, `{"region":{"x":40,"y":80,"width":400,"height":120}}`. Pass `{"index":false}` when only the image matters. The standalone CLI screenshot returns pngBase64 in JSON and omits the spatial index. Use MCP to keep references live.

Locate reads frozen bounding boxes. Convert display coordinates to original PNG pixels by multiplying each axis by the ratio of original to displayed image size. Diometra maps those pixels through the clip rectangle into document CSS coordinates. It sorts candidates by DOM depth, including open shadow roots. Overlapping, transparent, clipped or transformed elements can produce ambiguous results. This is a geometric lookup, with no reconstruction of paint order. Select an element from the returned candidates. Always keep its shotId with it.

The index uses weak references. A new inspect call reads the original element at the time of the request. Movement is allowed. A replaced, unavailable or detached target fails even when a new element matches an earlier selector. A framework can repurpose the same DOM node. Check context before assuming it represents the same item. Taking a screenshot samples geometry on either side of the image and rejects observed changes. Sampling cannot guarantee an atomic rendering or detect paint-only changes.

Visible crops are computed locally from a viewport PNG. Chrome's clip mode can reset another CDP client's device emulation. Diometra owns the device metrics during offscreen capture and restores the viewport afterward. Padded narrow rasters are cropped at the observed DPR. See [views and frozen crops](reading.md). Pinch zoom and negative document clip origins are unsupported. The requested raster is limited to 32 million estimated pixels. A full page can include fixed or sticky content whose location differs from the original viewport. No frame traversal or closed-root indexing.

## Revisit a measurement

```text
inspect    {"noteId":1,"fields":["layout","css:font-size"]}
read       {"id":4}
diff       {"before":4,"after":6}
release    {"id":3}
```

The review overlay saves the point, local offset, element rectangle, viewport and scroll at click time. A noteId identifies an element during that overlay's lifetime. No screenshot is taken automatically. Inspect while the pin is active and keep its inspectionId for replay after review stops.

All successful captures, scans, screenshots and inspections share a sequence of IDs scoped to the process. Use revision with show, relate or trace, scanId with tokens or impact, shotId with locate, and inspectionId values with diff. Read replays either a shot or an inspection. Diff compares data fields by JSON pointer and preserves missing fields. Arrays are compared as a whole. Choose comparable targets and fields. It does not infer element identity across independent selections.

The store retains up to 64 records. Release explicitly by id. Reading an earlier record does not cause a browser call or silently refresh it. Release drops its browser handles where applicable. IDs are never reassigned within the same process. Large graphs and images can consume substantial memory. The session ends with the server process.

## Reproduce the workflow benchmark

Build with `cargo build --locked --release` and run `python3 tools/bench_header.py`. The script starts a dedicated blank Chrome tab, injects a local fixture, verifies mutations, identity, replay and shadow selection, then measures twelve iterations for each page size. Measurements include local MCP stdio and client JSON decoding, including PNG base64 decoding when present. Startup, fixture creation, release and agent thinking time are excluded. Rows are empty 24px sections below the header. The larger fixture stresses document traversal while keeping the viewport similar. It does not model a complex production app.

| Median duration | 100 rows | 5,000 rows |
| --- | ---: | ---: |
| Single font size | 0.48 ms | 0.83 ms |
| One heading with geometry, typography, lines and fonts | 1.17 ms | 1.86 ms |
| Same fields for three header elements in one request | 1.50 ms | 2.27 ms |
| Font size with cascade provenance | 3.06 ms | 3.94 ms |
| Viewport image only | 28.25 ms | 31.36 ms |
| Viewport image with bounds | 28.81 ms | 41.80 ms |
| Frozen coordinate lookup | 0.07 ms | 0.08 ms |
| Inspect the selected heading by reference | 1.37 ms | 2.03 ms |
| Entire screenshot → locate → inspect workflow | 30.21 ms | 43.83 ms |

Local macOS run, Chrome 151.0.7922.71, 1280 × 577 viewport, DPR 1. The full workflow transferred about 38.8 kB of JSON-RPC responses including the PNG. The single font-size request returned about 236 bytes, the typography request 889 bytes and the three-element request about 2.2 kB. Results vary with fonts, content, compositor scheduling and machine load.
