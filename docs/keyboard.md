# Inspect field labels and Tab order

Use a dedicated Chromium test session. Label inspection is passive. Tab traversal sends real keys from the current focus. It leaves focus and scroll at the final state and can trigger application handlers. Never start a walk on a page where changing focus could cause unintended actions.

## Inspect one control

```sh
diometra inspect demo '#email' labels
diometra inspect demo '#account >>> input' labels:attention geometry
```

For MCP use `inspect {"selector":"#account >>> input","fields":["labels"]}`. From a regular indexed screenshot use `locate` first, then `inspect` with `shotId`, `element`, `"source":"live"` and the same fields. Labels require the current DOM. It rejects a detached reference. Use `read` on the inspection ID to replay the original answer and `diff` to compare two inspections. Both label fields require a single target.

`labels.candidates` contains native labels, explicit naming references, relevant host labels and supported button or link content. Each item reports its owner, selector, text and Range fragments in viewport CSS pixels. `host` and `slot` retain component context. `accessible` records Chrome's role, name, ignored state and available source metadata. Field values are excluded from the text probe. Names, related text, selectors and screenshots can still be sensitive.

`comparison` prefers rendered native labels or control content, then host labels, direct ARIA references and host ARIA references. `hostContext` identifies a comparison against host evidence. A host may own several fields, so verify that association. Text normalization collapses whitespace and lowercases both strings. The Rust comparison checks substring containment, without guessing word boundaries, paraphrases or punctuation equivalence.

| Status | Meaning |
| --- | --- |
| `contains` | The normalized name includes the candidate text. Additional context is allowed. |
| `mismatch` | Both strings were observed and differ under this test. |
| `missing-name` | Chrome returned an empty name for an observed label. |
| `no-visible-text` | No supported visible text candidate was found. An icon button may legitimately have a name. |
| `unknown` | Evidence is incomplete, ambiguous, ignored, hidden, potentially clipped or truncated. |

`labels:attention` also requests the optional `labels/2` hints for mismatches and missing names. This profile adds `unnamed-textbox` when Chrome exposes a textbox with a known empty name and no supported visible label. The comparison remains `no-visible-text`. A named control, an ignored node, an unresolved reference or an unavailable name produces no such hint. See the [paired example](../examples/review/README.md). A visible text fragment indicates layout. It cannot prove unobscured pixels. Unassociated nearby text, generated content, complex naming relationships and closed roots may need manual review. Check the original crop before drawing conclusions.

## Record a bounded path

```sh
diometra tab-order demo 8 --annotate --attention > path.json
diometra tab-order demo 4 --reverse > reverse.json
diometra tab-order demo 20 --until-main > main.json
```

With `--until-main` or MCP `untilMain: true`, the first focused node in a `main` or `[role="main"]` subtree ends the path with `stop: "main"`. Step zero counts if focus is already inside. This follows composed parents through slots and open shadow roots. The step limit and other stop reasons still apply. Keyboard review profiles also accept a [bounded main-landmark walk](overview.md#review-profile).

For a specific focus stop from MCP `tab_order`, pass its stored path ID and step to `inspect`. Use the real IDs from the path.

```text
inspect {"pathId":7,"step":5,"fields":["geometry","visibility","control","accessibility"]}
```

The response describes the node at that step, even after another key or a viewport restoration. It reads no live DOM and sends no keys. The recorded `view` contains scroll X, scroll Y, width, height and DPR. Other available fields are `dom`, `identity`, `attributes`, `typography` and CSS `contrast`. Unfocused steps, embedded overview paths and unsupported fields return an explicit error. Release the path to discard these samples.

For MCP call `tab_order {"steps":8,"annotate":true,"attention":true}`. Pass `reverse:true` for Shift+Tab. Use `read` on `pathId` for the frozen path or on an individual `images[].shotId` for the numbered PNG. For a long path, follow `page.nextOffset` as `offset` with the same `read` ID. Offsets count records, including step zero. A read never sends additional keys. Use `full: true` for offline exports. Release each ID independently. The CLI embeds the optional PNGs as `pngBase64` in the JSON file.

- Use `start:"document"` (CLI `--from-start`) for each entry path. This temporarily focuses the document root, releases focus and scrolls to the top. It can trigger page handlers. Check step zero. A modal, focused frame, fullscreen document or failed reset can prevent traversal before any key is sent.
- `start:"current"` resumes at the existing focus. Forward MCP paths with `size` default to `document`. All other paths default to `current`. A resize starts at the top even when continuing. Use fresh tabs for independent application state.
- Set `followReplacement:true` or `--follow-replacement` to allow a single [bounded continuation](overview.md) after a widget replaces a focused control between keys. Each entry in `replacements` identifies where the new node took over. This permits a role change such as a searchbox becoming a combobox. A replacement has its own identity and does not add a keystroke.
- `steps[0]` describes the starting point. Each subsequent step follows one real key. Request 1–64 keys. `attempted` counts attempts including a final failed acquisition. Every result describes **partial coverage**.
- A node number refers to identity within one run. Compare selectors, names and page state across runs. `chain` follows focus through open shadow roots. `domMove` is relative to the previous node in the same DOM tree. Groups, modal context, composite widgets, `aria-activedescendant` and `:focus-visible` help interpret the path. Rectangles use viewport CSS pixels in x, y, width, height order.
- `stop` distinguishes `limit`, `focus-left-document`, `focus-unobserved`, `unsupported-frame`, `repeated-target`, `modal-cycle`, `unstable` and `capture-error`. If the document retains focus without an observable focused node, `focus-unobserved` stops the walk. Check `lastSample` and the path for the active element and whether the previous node detached. A return to a previous target can be intentional. Check `repeatedFrom`, the modal context and the available exit. Use the existing [focus tool](reading.md) for individual arrows and Escape.
- `attention` opts into `tab-order/1`. Inspect positive tabindex, group reentry, DOM backtracking and horizontal-writing visual backtracking within a group. The comparison accounts for reverse traversal and RTL. Multi-column layouts can have several logical orders. The hints do not determine conformance.
- `annotate` reserves room for up to four viewport PNGs in addition to the path. Markers start at step 1 and omit repeats. Each badge is centered along the top edge of its target and constrained to the image. Small or overlapping targets can still yield overlapping badges. Each image represents the first recorded stop of a segment with later numbers overlaid in Rust. Scroll, viewport changes and detected changes to target boxes split segments. Animation or paint changes can still occur. Check `omittedSegments` and `error`. Images support `read` and `crop`. Use an ordinary screenshot for indexed point lookup.

## Reproduce the checks

From the repository root with Python 3, agent-browser and Chrome available, run the following in a local test environment.

```sh
cargo build --release --locked
python3 -B tools/check_labels.py
python3 -B tools/check_tab_order.py
```

The optional [html+ test](../tools/check_htmlplus.py) uses a separate source checkout with installed dependencies and generated element modules. It bundles three entries in memory with that project's esbuild. No html+ source ships with Diometra.

```sh
python3 -B tools/check_htmlplus.py ../htmlplus --output target/htmlplus
```

The fixture exercises a light-DOM email input inside `hplus-field`, the inner editor of `hplus-iban`, `hplus-switch` and a native button. Expect Email → IBAN → Product updates → Continue and the reverse path back to Email. The test deliberately overrides the email name after the baseline and verifies a mismatch. The optional output contains the numbered image and JSON evidence. Its MCP IDs expire with the session.
