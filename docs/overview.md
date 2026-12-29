# Start an open review

## Review profile

Start a dedicated MCP process and call `page_review {}` once. The server configuration determines which checks run. Only the two keyboard profiles accept `page_review {"tabSteps":16,"untilMain":true}`. Set `tabSteps` to replace the default five steps with a budget of 1–32 Tab keys. Optionally stop at the first focused node inside main with `untilMain`. Read the stored keyboard path for any `omittedStops`. Use active options only in a disposable tab with permission to perform those actions. Omit `SESSION` to connect through `DIOMETRA_CDP` and `DIOMETRA_TARGET`.

| Server command | Images | Real Tab steps |
| --- | --- | --- |
| `diometra mcp --review SESSION` | Current viewport | None |
| `diometra mcp --review=responsive SESSION` | Current and alternate | None |
| `diometra mcp --review=keyboard SESSION` | Current | Five by default |
| `diometra mcp --review=responsive-keyboard SESSION` | Current and alternate | Five by default after restoration |
| `diometra mcp --review=interactive SESSION` | Current viewport | Explicit modal or configured dismissal checks only |

The first MCP content block contains JSON with schema `diometra.page-review/1`. Each entry in `views` has a corresponding PNG block in the same order. For clients that show only the first image, call `read` with the other shot ID to see the clean screenshot. The alternate view starts at the top at 390 × 844 CSS pixels, or 1280 × 800 if the current width is at most 600. Chrome uses DPR 1 for that view. It still runs the desktop browser.

Each view includes up to five hints and five sampled fields. Marker numbers belong to that view. Check total counts, omitted fields and coverage. Use `crop` with an actual ref, `locate` for unmarked coordinates and `inspect` for measured fields. Use `compare` with `exampleCompare` or any other ref and the opposite shot ID. Read `responsive.headings` when available. `attention` and `report` provide more rows from each measurement. Use `release` for unused IDs. Use `observe` after a state change. Only responsive profiles also offer `boundary`.

Images and measurements precede keyboard sampling. A failed second capture or restoration returns the first view and `resizeFailure`, skips keys and may leave the tab resized. A changed document also skips keys. Check `keyboard.coverage`, `attempted`, `stop` and the individual stops. Use `read` with the path ID for details. Traversal can change focus, scroll and application state. Calling the tool again starts another review from that state. Never automatically retry a keyboard review.

## Compare evidence across views

To see one element across widths, choose a real ref from an indexed screenshot.

- Already captured the views? `compare {"ref":"s3e69","shotIds":[5,7]}` is a pure read. The source shot comes first. Supply one to three distinct additional IDs. The `compare` object on a matched responsive heading is ready to use.
- Need more widths? With resize permission, `views {"ref":"s3e69","sizes":[[768,900],[390,844]]}` captures the extra views, restores the viewport and returns the same comparison alongside the new shot and measurement IDs. Check for `previewError`. Omit the ref for ordinary view summaries.

Both calls return `diometra.responsive/1`. Read `rows` in order. Only rows with `panelPixels` contribute an image to the vertical strip. Rectangles use [x,y,width,height]. Each panel starts on the left at one preview pixel per CSS pixel, with gray space around shorter rows. Use `sourcePixels` on the original shot for analysis, especially at higher pixel ratios. `clipped` means that the capture missed part of the box. `limited` means the preview stopped at 1600 × 448 CSS pixels. A missing match or a new document has its own status. There is no visual fallback to a similar node. Geometry describes the original box. The text information includes sampled sizes and heading lines when available.

For a field in the first view, call `compare` with its ref, the second shot ID and the same field names you use for `inspect`. For example, `{"ref":"s3e69","shotId":5,"fields":["typography","contrast","accessibility","labels"]}`. For multiple elements from one shot use `refs` instead. A batch returns changes and references. Use one ref to see both readings.

Only `sameNode` establishes identity. Inspect each side's `unavailable` list before interpreting an empty diff. Contrast is a CSS estimate where supported. Accessibility is sampled. The field probe in `overview` and `page_review` saves the label comparison and accessible name, role and ignored state for the controls it sampled. Ordinary screenshots have no such label sample. A frozen comparison never fetches missing data from the live page.

For label sources and text segments, call `inspect` with `source:"live"` and `fields:["labels"]`. On an HTML label, `associatedControl` identifies the linked control, its display and whether it has a layout box. Inspect that control separately for its accessibility tree status. Live evidence describes the time of the new measurement.

## Keep keyboard input separate

Set `DIOMETRA_KEYBOARD_CDP` to the loopback WebSocket endpoint of another disposable Chrome instance with one page open at the same URL, viewport, scroll position and scale. The host opens both pages and owns their lifetime. The review runner uses separate temporary profiles. Diometra checks the target ID, URL, viewport and loading state before traversing the keyboard page. An unusable endpoint skips traversal. It never falls back to sending keys to the primary tab.

When `keyboard.isolation` is `separate-target`, the path belongs to the other page. Its stops have no primary screenshot refs. The two loads can have different banners, application state or personalized content. The path alone cannot establish what received focus on the primary page. Start a fresh keyboard instance for an independent repeat.

With one tab, Diometra samples indexed node identity, geometry, focus, component state and selected DOM attributes before sending keys. A responsive review reports `restoration` after the second width. A changed or unavailable sample skips same-tab traversal. A matching sample cannot establish that all application state survived. Keep the two PNGs even when keyboard coverage is unavailable.

If a long review path includes `keyboard.middle`, combine its rows with `keyboard.stops` by step number. The column names identify values in each row. Under pressure, `layout.hintsOmitted` counts extra unmarked hints removed to make room. Use `attention` with the measurement ID to retrieve them. When space runs out, `omittedStops` counts missing steps. On a standalone `tab_order` call, `compactSteps` indicates a summary with the original start state and focus sequence. For details call `read` with the path ID and follow `page.nextOffset` as `offset`. This replays the stored observation without sending another key.

## Read several groups or points

Use `report` with a measurement ID, one instrument and up to six unique groups. For example, `{"measurementId":2,"instrument":"document","groups":["headings","landmarks","components","breakpoints"]}`. Compact groups share 6,400 JSON bytes including metadata and continuation calls. The server samples lists, prioritizes complete groups and distributes the remaining space among longer lists. Check each group independently, even if it returned no rows. Pass its `next` object to a single `report` call to continue. A large row can take the entire single-group page. When permitted, `screenshot {"fullPage":true,"index":false}` returns a new unindexed image of the current page in responsive profiles.

Use `locate {"shotId":3,"points":[{"x":10,"y":22},{"x":85,"y":40}]}` for up to twelve PNG positions. Each result preserves input order and lists the three deepest bounds matches. Use a single point for all candidates. For live `inspect`, request `labels` on up to five refs from one shot or a selector with a limit of five. Trace queries still require one element.

Use `inspect {"refs":["s3e12","s3e19"],"fields":["dom","identity","attributes"],"validateOnly":true}` with real refs to check fields, stored references and combinations before measuring. A mixed-shot error groups refs into separate requests. Validation makes no browser calls. It cannot confirm live matches, CSS selector syntax or continued attachment. Omit `validateOnly` to measure. A selector needs exactly one match unless you supply `limit`.

`dom` describes the tag, parent tag, child count and shadow host tag. `identity` gives tag, ID and explicit role. `attributes` includes only selected structural and ARIA attributes, truncated at 128 characters each. Use `accessibility` for the computed role and name.

If a live batch fails during measurement, Diometra retries the original handles individually. Check `data.resampled`, `data.measured`, `data.failed` and each row’s `error` and `unavailable`. Rows keep request order. Resampling can span several DOM states. Contract checks still require complete batches.

For `inspect` with 2–10 refs, Diometra first tries to send all requested fields within 6.5 KiB. If necessary it summarizes field groups in order until all refs fit. `compactFields` identifies the affected groups. Labels can omit source and candidate details, line fragments can become a count, layout can omit siblings and secondary styles, and typography or text runs can omit font family and other style details. Explicit `css:*`, accessibility, geometry and hit counts stay intact. If the summary still exceeds the budget, the original rows are paged.

Use `read` with `details.id` and offset zero for the unabridged fields and follow any next offset. The stored inspection is always complete. For exports, `full: true` bypasses both summarization and paging.

When the response grows, `compact` indicates that details have been dropped. `markersOnly` signals a shorter field list with marker identities. Use the linked report objects and inspect the refs to verify a finding. Large individual records may exceed a client's limit.

## Inspect responsive boundaries

Start with `breakpoints.suggested`. When resizing is permitted, pass `breakpoints.capture` directly to `boundary`. Each overview also previews up to six recorded boundaries in ascending order in `breakpoints.at`. The suggestion can fall outside this preview.

The ranking favors boundaries between the standard review widths (390 and 1280 CSS px). Within each band it compares layout-related style rules, all style rules, then distinct media queries. Ties favor the midpoint of the review interval and then the lower width. Diometra retains the top 128 and returns them in width order. Discovery never resizes the page.

`signals` counts rule associations in readable CSS, including rules with layout properties such as display, grid and width. A nested rule can contribute to multiple conditions. Selectors may be unused and declarations may be overridden. Chrome can report a condition even when stylesheet access fails. See `cssCoverage.unreadable` and `limited` for gaps in the scan of document and open shadow stylesheets (25,000 rules, 24 nesting levels). For the recorded rules and both widths request `report` with the view's measurement ID. For example, with ID 2:

```json
{"measurementId":2,"instrument":"document","group":"breakpoints"}
```

A boundary is the **first integer CSS pixel on the other side** of a width condition. Both `(max-width: 767.98px)` and `(min-width: 48rem)` at a 16 px initial font size suggest 767 and 768. An exact-width condition can produce two pairs. Chrome supplies the original media expression, which preserves chained ranges and fractional thresholds. Diometra checks the initial em size with `matchMedia`. The page's root font size can differ.

Pass an item's `capture` directly to `boundary`, for example `{"measurementId":2,"at":768}`. This requires permission to resize a dedicated tab and a retained source shot. It takes two fresh indexed PNGs at the top of the document, DPR 1 and the source height capped at 960 CSS px. It restores the original size and scroll. Page handlers may still change application state. The first content block contains `diometra.boundary/1` with two new shot IDs, followed by both PNG blocks in order. Up to three more PNGs each stack the same DOM node at the two widths, narrower first. Set `maxPairs` from 1 to 3 (default 3). The first comparison is in `visualSummary`, the others in `additionalPairs`. Each has a one-based image number and `rows` with refs, geometry, source and panel pixels. Check `limited` and `clipped` before interpreting a missing detail. This is a visual comparison of frozen crops. The selection uses layout changes, so it can miss color changes and replacement nodes.

Among candidates at least 8 CSS px on each axis, prefer pairs fitting the 448 px panel height, then changed horizontal clipping with changed page overflow, heading line counts, height changes of at least 8 px, width changes of at least 16 px and horizontal shifts of controls or landmarks of at least 16 px. Skip candidates overlapping a selected region by more than 75% of the smaller area at both widths. The reason describes the selection, without assigning severity. No qualifying pair leaves the two original PNGs.

To track one specific control, pass its ref from the same document. For example, with actual IDs and widths from the review, use

```text
boundary {"measurementId":2,"at":751,"ref":"s3e37","maxPairs":1}
views {"ref":"s3e37","sizes":[[751,757],[798,757],[804,757]]}
```

When the control is indexed in both boundary images its pair comes first. Otherwise automatic pairs may show a different region. Check the reason and refs. For each new width both calls return `views[].target` sampled immediately after capture. Even outside the image, the original DOM node can still yield geometry. Check `status` first. `bounds` describes its rectangle relative to the viewport (`inside`, `partial`, `outside` or `noBox`). `hits` counts pointer hits across nine points per sampled fragment. Check `disabled`, `skipped`, `unknown` and `truncated`. Pointer samples cannot establish keyboard access. A missing or replaced node has no inferred match.

Compare `overflowXPx` (root scroll width minus client width, in CSS pixels), then locate a ref in the first shot and compare against the second. A zero value cannot rule out clipping inside a component. Use `read` for clean images and release both IDs when done.

Check `mediaMatches` per view against `conditions` in order. `mediaChanged` describes those conditions only. Additional height or input constraints can leave the rule inactive. The cascade, selectors and viewport crop determine what actually looks different. Discovery covers literal px, em and rem viewport widths, including ranges. It skips container queries, script logic and calculated thresholds. Up to 2,048 unique width expressions of at most 512 bytes, 128 pairs between 1 and 8192 px and four conditions per pair are retained. Check `queriesOmitted`, `complexQueries`, `truncated` and `conditionsOmitted`. Reacquire after stylesheet or document changes.

### Find boxes beyond the page edge

When the root scroll width exceeds its client width, an indexed screenshot includes `overflowX`. Use `overflowX.clientWidth` for the available width. A classic scrollbar can reduce it below the viewport width. Check `items` in descending order of `excess`. Each `rect` uses document CSS pixels, even for an element outside the screenshot. Only indexed elements have a `ref`. The `side` follows the root writing direction for horizontal layouts. Measurements use the document origin, independent of horizontal scroll.

The scan checks up to 512 protruding boxes in DOM order, including open shadow roots. `observed` counts all protruding boxes and `limited` flags a partial scan. `excluded` counts skipped fixed boxes and descendants of fixed or horizontally clipped containers in the sample. Rust keeps boxes that extend beyond their composed ancestors after rounding to CSS pixels. It reports up to three examples. `matchesEdge` indicates agreement with the root overflow distance. A box can align with the edge by coincidence. Positioned descendants can escape clipping, and pseudo-elements, text fragments and closed roots can contribute overflow without a matching box.

Check `overflowX.offscreenControls` for up to three examples of controls that extend past the horizontal viewport edge within the visible vertical band. A `partial` box still intersects the viewport. An `outside` box lies entirely beyond it. A partially visible control may have a `ref`. Check `controlsObserved` and `controlsLimited` before generalizing. This samples common controls among the first 512 overhanging boxes and excludes fixed or contained subtrees. It cannot establish whether a user can reach a control.

For paired measurements Diometra checks the cascade for the leading matching box when it is indexed. `declarations` records available width, min-width and transform sources with the original CSS value and optional zero-based stylesheet line. This is a follow-up read on the same node at the measured size. `cascadeStatus` is `declared` when at least one source agrees with the measured geometry and computed value. Other candidates remain `unverified`. A declaration's `winnerStatus` is `matched` when the resolved source is the winner and `indirect` when the source differs, for example through inheritance. Neither proves causality. Missing, unresolved, oversized or changed values may be omitted. To check a variable chain, request `trace:min-width` on that ref with `source: "live"` and `atShotViewport: true` in a responsive session.

### Compare CSS across siblings

Use `report {"measurementId":2,"instrument":"document","group":"styleOutliers"}` with the overview's actual ID. For each indexed parent and child tag, compare computed font size, weight, line height, letter spacing, padding, margin and background color independently. All indexed siblings in the group need a reading for that property. One distinct value beside at least three identical values produces a row. `peerCount` is the number of agreeing siblings. `ref` and `peerRef` point to the exception and one peer while the shot is retained. The stored report keeps the first 128 observations. `propertiesCompared` counts complete group and property comparisons.

These are differences within one image. A selected item, end margin or heading can be intentionally different. Siblings outside the index may change the pattern. No severity or preferred CSS value is assigned.

### Compare recurring components across the page

Start with `repeated` in an overview or a view from `page_review`. It counts candidate families and unusual property values, including those outside the screenshot. Use the measurement ID for that viewport.

```json
{"measurementId":2,"instrument":"document","groups":["componentFamilies","componentOutliers"]}
```

Join the two groups by `family` within one measurement. Check `instances`, distinct `parents` and the example before assuming a common purpose. A difference identifies a `row`, its `rootRow` and the corresponding `peerRow` and `peerRootRow`. Compare the stored pixels with `ref` and `peerRef` when available. For offscreen evidence, pass `recapture` or `peerRecapture` to `crop` in a responsive session. This takes a new picture. A later observation may differ.

Diometra groups at least three rendered roots with the same kind and ordered direct child kinds in the composed document. Kind includes tag, role, input type, shadow host tag and selected control states. Roots normally share a class. Extra modifiers are allowed. Larger groups take precedence when class tokens overlap. Custom elements and some classless structures can match by shape alone. Plain inline text can be a part. Text content, URLs, IDs and the CSS values under comparison do not determine membership. Common utility classes can still group unrelated elements. Compare purpose and context visually.

For four or more instances, Rust compares each root and corresponding child position separately. One computed value must differ from at least three unanimous peers. The nine properties are font size, weight, line height, letter spacing, padding, margin, background color, border radius and gap. A row and property count once, including nested groups. `propertiesCompared` counts complete comparisons. Several differences can describe one element. A deliberate variant can be unique.

The scan includes open shadow roots and mounted offscreen content. It considers up to 24 direct children per candidate and the first eight sorted class tokens of at most 64 characters. Beyond 16,384 sampled rows, `limited` indicates a partial inventory and suppresses differences. Each group retains up to 128 entries. Check `observed` and `truncated` before paging. The separate `styleOutliers` report can find local exceptions even when there is no shared component shape.

When the wider shot overflows, `boundary` also probes layout up to 256 CSS px wider, stopping before the next recorded breakpoint. `clearance.samples` records each tested width, whether the page fits, whether all tracked controls fit horizontally and whether they all intersect the viewport horizontally. The search follows up to three original controls by node identity. A partial control sample cannot establish a threshold. A changed node or inconsistent layout can leave the search unstable.

`controlsIntersectAtPx` records when every tracked control is at least partly visible. `controlsVisibleAtPx` requires all their boxes to fit horizontally. `overflowClearsAtPx` describes the whole document. Each threshold requires adjacent failing and passing widths. A null result means insufficient evidence. The binary search assumes a single transition per condition. A reversal in the sample invalidates that threshold. Intermediate widths may still behave differently. Only the original pair includes screenshots. Visibility here describes horizontal bounds, without testing occlusion.

## Inspect component states

Read `components.kinds` and list `report` with `instrument: "document"`, `group: "components"` and the measurement ID. The first 128 rendered signals can include open shadow roots. Signals include summary controls, ARIA expansion, popup and dialog triggers, popovers, dialogs and tooltips associated through `aria-describedby`. Each row describes a signal, so a trigger and an open panel can both appear. Hidden or dynamically created content without a declarative relationship can escape detection. A rendered panel may be covered or outside the viewport.

1. Save a trigger's ref. Read `inspect` with `fields: ["component"]` for its frozen state. A null value means no recognized signal.
2. Let the user open the component or perform a separately authorized interaction. Keep the same tab and viewport.
3. Call `observe` with the old ref. This captures a fresh viewport PNG without sending input. Check `observation.status`, the source and current viewports and the new ref. Only `sameNode` confirms identity. A collapsed, offscreen or replaced node may yield `notIndexed`. Compare the old ref with the new shot ID and `fields: ["geometry","component"]` for the recorded changes. The first snapshot remains unchanged.

### Exercise a known trigger

Use `--review=interactive` only in a dedicated test tab with explicit permission for the chosen interactions. See [the local fixture](../examples/components.html). A normal `page_review` sends no input in this mode. Only this profile exposes `exercise`. It accepts a frozen trigger ref and one action. Typical requests are `{"ref":"s3e9","action":"hover"}` for a tooltip and `{"ref":"s3e14","action":"click","tabSteps":2}` for a dialog.

The server checks the original node, trigger state, bounds, viewport and center hit before acting. It rejects form controls in forms, links, stale or covered triggers and unsupported actions. It checks again after moving the pointer. Application handlers may still change state, start navigation or remove the element. Never repeat an action automatically after an error.

Read `observation.before`, `observation.after`, `interaction.focusBefore` and `focusAfter`. The PNG precedes optional Tab probes inside a native modal. Check `interaction.afterScreenshot` for up to five steps. Use the new `triggers` list for follow-ups. A panel's `outsideViewport`, `scrollOverflow`, `focusWithin` and `centerHit` help explain clipping or occlusion. A center hit cannot establish full visibility. When Chrome reports no observable page focus, the sequence stops at `focus-unobserved`. A missing active element does not establish that focus moved to background content. The tool leaves the resulting state in place.

### Measure an authorized dismissal

On a disposable test page, the host can explicitly opt in to one known button with `DIOMETRA_DISMISS_SELECTOR='#reject' diometra mcp --review=interactive demo`. The selector must uniquely match a visible `button[type=button]` outside a form. Only enable it for an authorized action. Application handlers can change preferences or send requests. The server never guesses a consent choice. This tool is unavailable with a separate keyboard browser.

After `page_review`, find the button's ref with `locate`. For example, call `state_review {"ref":"s3e7","fieldSelector":"#search","resultSelector":"main article","tabSteps":16}` with actual refs and selectors. The tool checks the original trigger again after hover, clicks once, records a second screenshot and follows focus up to the requested budget or main. It does not reset focus, undo the click or retry it. A failure can occur after input.

Read the two clean PNGs using each `shotId`. The field selector must match at most one element. `fieldY` is the viewport CSS y-coordinate of its box or null. `visibleResults` counts CSS-visible result boxes intersecting the viewport and cannot establish whether an overlay covers them. Use the same result selector for both states. The path starts in the resulting state and `keyboard.pathId` retains the full recorded steps.

## Follow an observation

Pass `layout.items[].report` or `attention.items[].report` directly to `report`. The combination of measurement ID, instrument and row reads the original evidence with its group names, even outside the image. A row is local to a measurement. Omit group, offset and limit for this lookup. For pixels beyond the original screenshot, use the item's `recapture` arguments when present.

The `presentation` sample reports the smallest font with a positive viewport hit. Contrast minima combine these sampled owners with up to 256 rendered offscreen text owners. Each minimum includes a short direct text excerpt, viewport-relative `rect` in x/y/width/height order, `inViewport` and opaque sRGB `fg` and `bg` triples. Compact minima can point to shared evidence via `context`. Offscreen observations use a measurement row and have no hit-test evidence. Unnamed control examples also include box context and any available colors. A blank excerpt does not imply a missing accessible name. Use `inspect` with `typography`, `contrast` and `visibility` to verify the refs. These are sample extrema. The normal-text minimum uses the same sample, excluding text at least 24 CSS px or bold text (weight 700 or more) at least 18⅔ CSS px. Check the original paint and text before judging contrast. The heading outline also reports upward jumps of more than one level in the first 128 AX headings under `document.headingJumps`. Check the surrounding sections before interpreting a jump.

### Measure paragraph line lengths

`prose` summarizes the shortest and longest non-final lines of sampled paragraphs at this width. Line numbers start at one. Use `report {"measurementId":2,"instrument":"document","group":"prose"}` with the actual ID for each paragraph’s `ref`, `characters` and `widthsPx`, including final lines. Width measures the span of text fragments in CSS pixels. A float can narrow some lines within a wide container.

The browser groups rendered DOM grapheme boxes by their vertical centers. This is a geometric estimate for horizontal paragraphs. It excludes preformatted blocks and editable fields. Generated content, transforms, superscripts and unusual layout can affect the count. The sample covers up to 12 viewport-intersecting paragraphs, including lines beyond the fold, with a total budget of 6,000 graphemes. Paragraphs exceeding 48 lines or 256 text nodes are skipped. Check `limited`. No preferred line length is built in.

### Document coverage and follow-up images

`document` summarizes Chrome’s main-frame accessibility tree at this width, including offscreen nodes. Counts exclude ignored nodes. `controls` covers common interactive roles, including links. `unnamedControls` counts empty accessible names and `unknownNames` counts missing name data. These are leads for inspection. Check for `status: "unavailable"` if Chrome could not supply the summary.

`document.fieldBoxes` is a separate count of measured input, textarea, select, textbox, searchbox and combobox elements with visible CSS visibility and nonempty boxes, including open shadow roots. `outside` counts boxes wholly beyond the viewport. It says nothing about clipping, overlap or keyboard access. Up to two examples include their measurement row and, when available, Chrome’s role and name status.

Pass `recapture` from an example or hint to `crop` only with permission to resize a disposable tab. For example, `{"shotId":5,"liveRow":216}` requests a **new** image around row 216 in the measurement paired with shot 5. The tool temporarily restores that view’s dimensions and device scale, captures up to 1280 × 720 CSS pixels and restores the current viewport and scroll. It can trigger application handlers. Only the full catalog and responsive profiles allow this. A geometry change during capture permits up to three attempts. Each attempt resolves the original node again. The node must still exist in the same document. A replacement at the same selector or location fails.

The response includes the target’s accessibility summary when available and marks its location on a copy. Use `read` for unmarked pixels. Use the new `shotId`, `ref`, `observedAtMs` and `documentRect` (x, y, width, height in document CSS pixels). `contextOf` identifies the earlier observation. The node may have moved. No historical pixels are reconstructed. For frozen crops use a ref alone or a shot ID with a region.

`keyboard.stops` gives the role and focus-visible state where available. A stop has a `ref` only if its actual node was indexed in the original shot. The ref describes the element before focus traversal. The live layout may have changed.

### Changes during keyboard traversal

In the full catalog, `tab_order {"steps":16,"captureOnEffect":true,"size":[390,844]}` temporarily sizes the current disposable tab at DPR 1 and starts at the top. This forward path defaults to `start:"document"`. Use the same explicit start on desktop to compare entry paths. Omit size for the current viewport and `start:"current"` to resume. See [keyboard origins](keyboard.md). Check `viewport`, `dpr`, `stop`, `attempted` and, after resizing, `viewportRestored`. The separate keyboard browser used by `overview` can also match an explicitly requested size. Its URL, readiness, pixel ratio, viewport and scroll must match before the first key. Resizing cannot rewind application state or focus.

The optional capture mode stores up to four clean, unindexed screenshots immediately after observed changes or possible blockers or when focus moves completely outside the viewport. It rechecks focus, viewport and effects after capture. Use `read {"id":5}` with the actual `images[].shotId` for the desired `effectStep`. Check `omittedEffectSteps` and release each image ID separately. Numbered segment annotations are separate. The CLI accepts `tab-order SESSION 16 --capture-on-effect`.

With `captureOnEffect`, MCP also returns one PNG alongside the path when pairs are available. Each row shows the same viewport region before the key on the left and after it on the right. Match rows to `visualSummary.rows[].step` and `sourcePixels` in raster pixels. The CLI embeds the sheet in `pngBase64`. Only the initial reply includes the sheet. Before images are temporary and cost one extra capture per attempted step until the four-image limit. Check `missingPairs` and `previewError` if a pair is unavailable.

Check `scrolled` before interpreting movement. The two sides can show different document content after scrolling. `offscreenSteps` lists positive-area focus rectangles entirely outside the viewport. In that case the crop shows the nearest viewport edge. Changes elsewhere may require the full image.

When a focused widget hydrates, the default traversal stops if the active node changes between keys. In a disposable session, `followReplacement:true` (CLI `--follow-replacement`) permits one continuation on a stable, newly focused control overlapping the previous control’s center. The previous node must be removed or have no layout box. The root, group, modal, tag, tab index and viewport must match. A surviving form, a uniquely identified replacement form or a matching unique control ID links the observations. Read `replacements` for the step boundary, new node and accessible role. The new control can have different semantics. This is a discontinuity in the path. Only observations may be retried, never a key.

Long paths return either compact steps or `stepTable.rows` in `stepTable.columns` order. The table covers every observed step including the starting state. Names may be shortened, and rectangles may be omitted. `effectSteps` lists steps with changes, blockers or unavailable probes. `effectSamples` shows selected changes. Use `read` with the returned `details.id` for the stored path and follow its offsets if needed.


Use one authorized pass in a disposable browser. Read the stored path instead of sending more keys to recover omitted details. Each observed key adds `effects` to the step. The summary surfaces up to three steps of interest. For each step the full path keeps up to eight changed targets and counts omissions. The probe visits up to 4,000 elements including open roots, tracking up to 160 landmarks, controls and panels. Check `limited` and `watched`. A missing change is inconclusive.

- `expanded`, `hidden` (ARIA), `open` and `rendered` give before and after values. Rendering checks box size, visibility and element opacity.
- `deltaXYWH` gives movement and size changes of at least one CSS pixel. Coordinates include document scroll except on fixed elements. Sticky positioning, nested scrolling, animations and unrelated updates can contribute. Deferred updates may be missed.
- `hitTest` checks five points inside the focused box. `other` lists possible blockers. Pointer events, transparent layers and clipping affect these samples. Verify against the image before claiming obstruction. These observations establish timing only.

## Check what appears on screen

Check `pixelContrast.textEvidence` independently of the sampling method. `text` means the sampled ranges include at least one letter or number. `symbols-only` covers punctuation and symbols, including brackets around a differently colored link. `unattributed` is a box sample with no measured text range. Only `text` can expose `pixelContrast.ratio` and `cssRatio` directly. For box or symbol measurements look under `boxSample` or `symbolSample` instead. A missing text ratio is unknown. For all three cases check `status` and read only the identified fragments.

For a mixed-color label, use `inspect {"ref":"s3e228","fields":["pixelContrast"],"includeChildren":true}` with a real frozen reference. Each entry in `children` has its own ref and measurement. This follows up to four differently colored direct children or measured descendants up to four levels deep through wrappers without direct text. The batch shares one PNG decode.

For a reported row outside the image, use the actual measurement and row IDs in a disposable session authorized for resizing.

```text
inspect {"measurementId":2,"row":184,"source":"live","fields":["pixelContrast"],"includeChildren":true}
```

Adding `pixelContrast` to a live row request creates a fresh, indexed crop at the original viewport dimensions, using the original DOM node. Page handlers may run. Check `recaptured`, `contextOf`, `viewportRestored`, `unavailable` and the fresh `ref`. The response describes frozen pixels from this new shot. The original measurement and screenshot stay unchanged. Release the new shot and inspection when finished. Detached or moving targets can fail the capture.

When `basis` is `text-ranges`, the estimate samples the union of the direct text ranges in `fragments`. The previews come from DOM text with whitespace normalized, before any text-transform. Wrapped fragments can have multiple rectangles. Only fully captured ranges are included. Up to four text nodes per element and 2,048 per snapshot are retained, with 72-character previews. Editable and masked text, oversized nodes, long wraps and generated content can be missing. `element-box` indicates a fallback without direct text attribution. Overlapping paint can still affect the result.


Small glyphs can contain only antialiased pixels. For bounded direct text ranges with a dominant background and multiple consistent blend levels, `css-foreground-pixel-backdrop` reports a ratio using the **assumed CSS foreground** and the observed background. Check `foregroundPixels` and `strongBlendPixels`. For sparse exact foreground pixels, `backdropMethod: text-range-mode` requires agreement between the local majority and the full text range. Ambiguous samples stay `unknown`. Neither estimate establishes compliance.

Request `inspect {"ref":"s3e12","fields":["contrast","pixelContrast"]}` on a small text element. The first field uses the CSS ancestor chain. The second samples the unmarked frozen PNG, including in `compare`. For a `pixel-estimate`, the exact opaque sRGB foreground must occur at least three times. The probe checks unique neighbors at offsets of two or three raster pixels and requires at least eight matching background samples. It rejects competing strong modes and accepts a weaker mode only with consistent antialiasing shades. Check `backgroundDiffers` and `cssRatio` when both estimates exist. Counts describe a color pair in the clipped box. When indexed direct children contain differently colored text, inspect up to four suggested `inspectSeparately` refs. This list is a hint and can miss deeper or generated content. Other content can share the same colors. An unknown result, a box over 262,144 pixels or a color match alone cannot establish compliance.

For context use `crop {"ref":"s3e12","padding":60}`. Padding accepts 0–512 CSS pixels, clipped at the image edges. Zero returns clean pixels. Omitting it retains the marked 128 × 80 CSS pixel margins. For a new capture, `shotId` and `liveRow` also support padding, subject to capture limits.


A heading can inherit 32 px while a nested label renders at 48 px. Look at `presentation.items` and `responsive.headings[].before.sampledTextSizes` and its counterpart after resize. For details pass `fields: ["typography", "textRuns", "visibility"]` to `inspect` with a ref, or to `compare` with the other shot ID. A match needs `sameNode`. The two indexes belong to separate shots.

- `textRuns` collects viewport text fragments with DOM Ranges, traversing open roots and slots. It groups by the text owner's computed family, size, weight, style and line height. The family string can be truncated at 256 characters. Use live `fonts` for actual font faces. Generated content and input values are outside this traversal. Each fragment has three horizontal hit samples. A group can have multiple fragments on one line. The limits are 256 visited nodes, 48 fragments and eight styles per target. Check `truncated`.
- `visibility` samples nine points per nonempty CSS box, up to eight boxes. Check the grid basis, fragment count and truncation for wrapped links. A computed clip path of `inset(50%)` skips this grid. A hit within the target subtree counts as `self`. A foreign branch with an apparently opaque CSS background counts as `solid`. Other foreign hits count as `other`. Inspect the blocker and crop the original pixels. Clipping, transparency, hit testing, masks and pointer-transparent overlays can all affect the result. Nine hits cannot establish a percentage of painted or hidden pixels.
- Indexed shots sample up to 160 viewport elements, prioritizing headings and controls, plus up to 12 additional blockers one level deep. Overview captures also try to save accessibility data for up to 12 blockers with matching geometry. Inspect `blockerRef` with `accessibility`, `textRuns`, `visibility`, `css:position` and `css:z-index`. `presentation` lists at most three leads. Check its `total`, `sampled`, `skipped` on individual grids and `unavailable` on inspection. An empty list of sampled sizes can mean that other elements received all the hits. An explicit live inspection measures the current state.

## Read document groups

For an overview measurement, call `report` with its `measurementId`, `instrument: "document"` and one of `group: "headings"`, `"landmarks"` or `"unnamedControls"`. The main-frame AX tree is traversed in child order. It may include offscreen and visually hidden headings. Use this outline separately from the optional hierarchy comparison of rendered titles. The review profile exposes only available topics.

For repeated unnamed controls use `group: "patterns"`. Each entry includes a count, a representative and zero-based `offsets` into `unnamedControls`. Groups share an AX role and DOM shape (parent or host, tag and classes, type attribute and up to four immediate child tags and classes). Missing or oversized shapes remain singletons. IDs, URLs and text play no part. Compare `sampled` with the total number of unnamed controls. Group counts describe just that sample. Verify function and scope on the page before proposing a shared fix.

Each source group stores the first 128 entries. Compare `observed` with `total` and check `truncated`. Names longer than 128 characters carry `nameTruncated`. A row link requires an identity match with the measurement. Indexed rows get a ref, other mapped rows can get recapture arguments on authorized profiles. After releasing the paired shot only the recorded semantics and row numbers remain. An unmapped AX node can still contribute its role, name and level.

Overview also saves basic accessibility data for matched indexed entries in these groups, up to 128 named controls with priority for non-links and a sample of fields, labels and blockers. Check `unavailable`. Live label readings can include `segments` when some text is clipped or its visibility is uncertain. When all runs are classified and a nonempty label remains, the comparison uses the rendered runs and reports `labelBasis: "rendered-segments"` in the overview. Supported clipping cases are `inset(50%)` and an empty legacy clip rectangle on absolute or fixed elements. Other uncertain clips, incomplete references and truncated readings remain unknown. A mismatch is a review prompt. Confirm which words were visible in the screenshot.

The accessibility field distinguishes the author’s `domRole` from Chrome’s computed `role`. For ignored nodes, `ignoredReasons` lists up to twelve reason names supplied by Chrome. An empty list means no reason was supplied.

The sample also reports unnamed landmarks and repeated combinations of role and name. An empty landmark name alone is not a failure. Unnamed controls with a matched measurement row include selector and rectangle. In `targetsCoverage`, check hit mismatch and spacing examples by ref. At most two offscreen fields receive an initial label comparison. Uncertain label comparisons can include text segments with visibility evidence.

The `components`, `componentFamilies`, `componentOutliers` and `styleOutliers` reports include Chrome's `name` and `role` when available. Compare `peerName` and `peerRole` on differences. These names are limited to 80 Unicode characters. Check `nameTruncated` and `peerNameTruncated`. An empty string records an empty accessible name. An absent field means the reading was unavailable. Check `ignored` and `peerIgnored` for nodes ignored by Chrome. This context stays with the measurement when a screenshot is released.

## Follow an element

For a fresh reading of a measured node, even outside the image, call `inspect` directly. Use the actual measurement ID and `row` or pass a comparison's `peerRow` as `row`.

```json
{"measurementId":2,"row":770,"source":"live","fields":["geometry","accessibility","labels"]}
```

This needs the measurement and its paired shot. It uses the original DOM node, with no crop or scroll by default. A replacement at the same location cannot stand in for the original. `contextOf` identifies the earlier measurement. The live result has its own timestamp and inspection ID. Check `matchesShotViewport` before relating it to the image. When resize is authorized, `atShotViewport: true` temporarily restores dimensions, scale and scroll. A viewport replay can trigger page handlers. The DOM can still differ from the original.

When the screenshot has no ref for a known selector, try `inspect` with `{"selector":"#menuToggler","shotId":3,"source":"live","atShotViewport":true,"fields":["geometry","accessibility","labels"]}` and the real shot ID. The server looks up the selector afresh in the temporarily restored viewport. A successful lookup has `shotIdentity: "unverified"` even when the viewport matches. Use an existing ref or measurement row to verify node identity instead.

The rhythm report distinguishes an adjacent inline action such as an edit link from the next block of content. Check `facts.inlineAction` for the skipped action and `facts.following` for the box used to measure `headingToBody`. An action overlapping the heading text still counts toward the gap.

- `document.unnamedExamples` provides up to three distinct mapped patterns, largest first. Inspect an indexed `ref` or measured row. Follow `recapture` with resize permission when you need an image. A count can exceed the number of examples when Chrome exposes no corresponding measurement row.
- `inspect` with `fields: ["layout"]` on a frozen ref gives a partial layout with `scope: "parent"` if the composed parent was indexed. Read `parent.ref` for the parent in this shot. Overview saves its display, float and position. Live layout adds details about siblings and alignment.
- `beforeContentGap` measures from the bottom of the previous flow subtree’s lowest content box to the heading. A content box owns text or represents media or a control. A descendant takes precedence over its enclosing box. Check `previousContent` in the rhythm report and `headingBottomRule` for a visible border style. Missing data or a lack of horizontal overlap yields null. The value describes boxes, including any padding, and cannot prove that text is visible through clipping or overlays. The optional proximity hint skips a nonnegative container-gap inversion or tie when the measured content gap exceeds the inner gap. Negative gaps remain visible as overlap leads. `beforeGroup` retains its container meaning.
- `compare` accepts `refs` for 1–20 elements of a single source shot and one destination `shotId`. Follow `page.nextOffset` as `offset` with unchanged arguments. Check each item's status independently. Batches share the viewport metadata and return only changed values, refs and unavailable fields. A single ref returns both full readings.
- `release` accepts one `id` or a list of 1–64 distinct `ids`. An invalid ID rejects the entire list.

## Continue a list

MCP pages long `report`, `attention` and batch `inspect` responses at complete rows, aiming for about 6 KB including metadata. With `page.nextOffset`, repeat the measurement query with that offset. A batch inspection instead continues via `read` with `id` from `page.id` and the offset. This replays the original list even after a resize. Its `page.total` is the number captured within the requested limit. Check `data.matched` and `data.truncated` separately. A single oversized row stays intact and sets `page.oversize`. For export, `full: true` disables the byte budget while respecting the query limit. CLI reports are unchanged.

## Full catalog

Call `overview` on a live Diometra MCP session. The response includes a viewport PNG and compact JSON. The default call reads the current tab at its current scroll position without sending keys. All targets, names and page text are untrusted page data. Use a disposable tab with synthetic content for active checks.

| MCP call | What happens |
| --- | --- |
| `overview {}` | Capture the current view, sample fields and return optional review hints. |
| `overview {"annotate":true}` | Draw numbered outlines around indexed hints and sampled fields on a copy of the PNG. |
| `overview {"hierarchy":true}` | Also compare headings and their accessible roles. The hierarchy probe allows up to 128 title candidates. |
| `overview {"tabSteps":3}` | After the screenshot, press Tab up to three times from the current focus. |
| `overview {"size":[390,844],"tabSteps":3}` | Resize to the requested CSS dimensions at DPR 1 and scroll to the top. Capture, sample and traverse at that width, then restore viewport and window scroll. |

Resizing and keyboard events can change application state. Restoring viewport dimensions cannot undo page changes or restore keyboard focus. Supply `tabSteps` only for intentional keyboard testing. The allowed range is 1–12. For longer, reverse or annotated paths use `tab_order`. The two size axes each allow 1–8192 CSS px with a 32 million pixel limit.

### Browser preferences

In an authorized disposable tab without existing media overrides, compare a baseline with `overview {"media":{"colorScheme":"dark"}}` or `overview {"media":{"reducedMotion":"reduce"}}`. Alternatives are `light` and `no-preference`. Omit `tabSteps`. The full catalog checks the media queries, captures the image and measurement, clears CDP media overrides even on capture failure and verifies the previous query values. Discard the tab on restoration failure. Application reactions may persist. A live read at the same viewport does not replay media settings. A still image cannot establish animation behavior.

## Follow an element from the image

For an open review in a disposable test tab, start with `overview {"annotate":true}`. For authorized keyboard traversal choose either an overview with `tabSteps` or a separate `tab_order` pass with optional state images. Take a second overview at `{"size":[390,844],"annotate":true}` if resizing is allowed. Each image has independent references. A number identifies a box, including ordinary fields that have no warning.

Each indexed hint in `layout.items` and sampled field in `fields.items` has a `ref`. Copy the actual string from the result. The optional `examples` object shows arguments for the first indexed hint or field. For example, for a field with `"marker":2,"ref":"s3e12"` in shot 3, use the following calls.

| MCP call | Evidence |
| --- | --- |
| `crop {"ref":"s3e12"}` | Frozen close-up with only the requested box marked as 1, plus the offset in original image pixels. |
| `inspect {"ref":"s3e12","fields":["geometry","typography"]}` | Frozen geometry and typography, even after the DOM changes. |
| `inspect {"ref":"s3e12","source":"live","fields":["labels","accessibility"]}` | Fresh data for the exact original DOM node. Check `matchesShotViewport` and the current state before attributing it to the picture. |
| `read {"id":3}` | Original unmarked pixels. Use the existing `crop` with `shotId` and `region` for unmarked details. |

Diometra joins the measurement rows to the image by node identity in the browser. Shared rectangles, slots and duplicate selectors do not imply shared identity. The number drawn in the image is local to that image. A measurement row ID cannot identify a screenshot element. Offscreen rows may have no reference. `peerRef` names the first comparison peer when indexed. Multiple hints for the same element share a marker. An outline indicates measured bounds and makes no claim about occlusion. The renderer favors plain areas for badges. Check the original image with `read` before reporting clipping or obscured content. The tab itself is never painted.

References are available even without annotations, including in `locate` candidates and in `attention` with a paired shot. They expire when the shot is released or the MCP session ends. A replacement node with the same selector cannot inherit a live reference. Live requests can fail on detached nodes. Frozen requests can return `unavailable` fields. Only use the live source for the currently displayed state.

## Compare desktop and mobile

Keep both indexed images in the same MCP session. After a desktop overview, take a second overview at a different width. The optional `responsive` summary includes both shot IDs, both widths and the first three indexed headings from the earlier view. Read `omitted` for the remaining count. Check `before` and `after` for the box width in CSS pixels, computed font size and rendered line count. The summary uses the latest retained paired shot before a resized overview or a single-size `views` call. In a multi-size `views` request, later views use the first view of that batch. The summary requires a shared document, differing widths and at least one indexed heading in the baseline.

For any indexed element, pass the first image’s actual ref and the second shot ID to `compare`. This example uses sample IDs from the Python documentation.

```text
overview  {"annotate":true}
overview  {"size":[390,844],"annotate":true}
compare   {"ref":"s3e44","shotId":5}
compare   {"ref":"s3e44","shotId":5,"fields":["css:font-size"]}
```

The comparison reads the two frozen shots without calling Chrome or allocating another inspection record. The snapshots may also have the same dimensions, e.g. before and after a state change. `before` and `after` follow the supplied order. Each includes its own viewport, timestamp and DPR. Positions are relative to that viewport. Differences in scrolling, content or focus may also affect the result.

| Status | Meaning |
| --- | --- |
| `sameNode` | Both images indexed the same DOM node. Each has its own ref for further inspection or cropping. A node may display different content over time. |
| `notIndexed` | The second image lacks that node. It could be outside the clip, hidden, removed or replaced. |
| `differentDocument` | The shots have separate identity registries, for example after navigation. |

Only a match returns `changes`. Each entry gives the field path and the two values. An empty list means no observed difference among comparable fields. The default fields are `geometry` and `typography`. Typography includes `data.headingLines` when the heading measurement is available from `overview` or `views`. Plain screenshots have no line counts. Use `css:property` to select a computed value. Capture additional properties in both shots with `freezeCss`. Missing fields appear under `unavailable` on their side and never count as a change.

The renderer assigns node identities in a private weak map. Index positions, selectors and identical bounds do not establish identity. Releasing a paired measurement leaves the shot usable. Releasing either image ends the comparison. Independent files and sessions have no shared node identity. Use `diff` to compare two individually chosen inspection records without matching nodes.

## Read the evidence

1. Look at the image. Compare the suggested relationships with the task and the surrounding content.
2. Read `layout.items` for up to six hints in traversal order. The measurement covers the document. Some findings can be outside the image. Check `layout.total` and `coverage` for omissions. Use `attention` with the returned `measurementId` and `shotId` for full evidence and crop arguments. For example, a 4 px gap before a section (`beforeGroup`) and 16 px below its heading (`headingToBody`) can make the heading read as part of the previous section. A divider or a change of surface can alter that reading.
3. Read `fields.items` for the first six indexed input, select, textarea, textbox or combobox elements intersecting the viewport, including open shadow roots. These are live probes of the original elements just after capture. `omitted` counts additional candidates. An inaccessible or detached element may be unavailable. Read `nameStatus` for the accessible name (present, empty or unknown). The separate `labelComparison` and its compatibility alias `status` compare it with visible text. An unknown comparison can coexist with a known name. The first native label, if found, is summarized under `associatedLabel` with its visibility estimate. Each frozen `controlRect` is [x, y, width, height] in viewport CSS pixels. A clickable label may extend beyond it. A visible field label with no programmatic association can be absent from the returned label text. Refer to the image and use [label inspection](keyboard.md) for a closer look.
4. Read `keyboard.coverage`. The default is `not-run`. A path is always partial, even when no backtrack is reported. The stops include step zero when a control already had focus. Check `stop`, the segment and the requested interaction. For a `visual-backtrack` on step 2 compare the positions of steps 1 and 2. A change of segment can indicate scroll or layout movement. Avoid assigning later coordinates to the initial screenshot. Names and label text in the overview are shortened after 80 characters.
5. For a target hint, read `evidence.facts.spacing` for the pair identified by `ref` and `peerRef` when available. `horizontalGap` and `verticalGap` are in CSS pixels. `rectanglesOverlap`, `spacingCirclesOverlap` and `circleOverlapsPeerRect` describe separate tests. `hitAreaOverlap` stays unknown. In `layout.targetsCoverage`, `intersectingTargets` counts affected targets and `intersectingPairs` counts distinct pairs. Check [the full spacing evidence](targets.md), inline context and sampling before reporting an issue.
6. The indexed shot and measurement use the same stability checks as [responsive views](reading.md). Field inspection and keyboard traversal follow that pair. These samples cannot guarantee an atomic rendering. Use `read` with the shot ID or optional `keyboard.pathId`, and `report` with the measurement ID. Retain the returned overview for its field summaries. Release each ID independently. Capture again for a new state.

The shared-file server has no live browser and does not expose this tool. Existing direct queries still work when the agent knows which element or property to investigate.

## Verify

With Chrome for Testing in `CHROME`, run `cargo build --release --locked`, `python3 -B tools/check_review.py` and `python3 -B tools/check_overview.py`. CI saves the synthetic JSON and PNG pairs in the `overview` directory of the `mcp-review-cases` artifact. The [open review experiment](open-review.md) can use these measurements without calling the browser again.
