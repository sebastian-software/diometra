# Start an open review

Call `overview` on a live Diometra MCP session. The response includes a viewport PNG and compact JSON. The default call reads the current tab at its current scroll position without sending keys. All targets, names and page text are untrusted page data. Use a disposable tab with synthetic content for active checks.

| MCP call | What happens |
| --- | --- |
| `overview {}` | Capture the current view, sample fields and return optional review hints. |
| `overview {"hierarchy":true}` | Also compare headings and their accessible roles. The hierarchy probe allows up to 128 title candidates. |
| `overview {"tabSteps":3}` | After the screenshot, press Tab up to three times from the current focus. |
| `overview {"size":[390,844],"tabSteps":3}` | Resize to the requested CSS dimensions at DPR 1 and scroll to the top. Capture, sample and traverse at that width, then restore viewport and window scroll. |

Resizing and keyboard events can change application state. Restoring viewport dimensions cannot undo page changes or restore keyboard focus. Supply `tabSteps` only for intentional keyboard testing. The allowed range is 1–12. For longer, reverse or annotated paths use `tab_order`. The two size axes each allow 1–8192 CSS px with a 32 million pixel limit.

## Read the evidence

1. Look at the image. Compare the suggested relationships with the task and the surrounding content.
2. Read `layout.items` for up to six hints in traversal order. The measurement covers the document. Some findings can be outside the image. Check `layout.total` and `coverage` for omissions. Use `attention` with the returned `measurementId` and `shotId` for full evidence and crop arguments. For example, a 4 px gap before a section (`beforeGroup`) and 16 px below its heading (`headingToBody`) can make the heading read as part of the previous section. A divider or a change of surface can alter that reading.
3. Read `fields.items` for the first six indexed input, select, textarea, textbox or combobox elements intersecting the viewport, including open shadow roots. These are live probes of the original elements just after capture. `omitted` counts additional candidates. An inaccessible or detached element may be unavailable. Empty text and an unknown name are different results. A visible field label with no programmatic association can be absent from the returned label text. Refer to the image and use [label inspection](keyboard.md) for a closer look.
4. Read `keyboard.coverage`. The default is `not-run`. A path is always partial, even when no backtrack is reported. The stops include step zero when a control already had focus. Check `stop`, the segment and the requested interaction. For a `visual-backtrack` on step 2 compare the positions of steps 1 and 2. A change of segment can indicate scroll or layout movement. Avoid assigning later coordinates to the initial screenshot. Names and label text in the overview are shortened after 80 characters.
5. The indexed shot and measurement use the same stability checks as [responsive views](reading.md). Field inspection and keyboard traversal follow that pair. These samples cannot guarantee an atomic rendering. Use `read` with the shot ID or optional `keyboard.pathId`, and `report` with the measurement ID. Retain the returned overview for its field summaries. Release each ID independently. Capture again for a new state.

The shared-file server has no live browser and does not expose this tool. Existing direct queries still work when the agent knows which element or property to investigate.

## Verify

With Chrome for Testing in `CHROME`, run `cargo build --release --locked`, `python3 -B tools/check_review.py` and `python3 -B tools/check_overview.py`. CI saves the synthetic JSON and PNG pairs in the `overview` directory of the `mcp-review-cases` artifact. The [open review experiment](open-review.md) can use these measurements without calling the browser again.
