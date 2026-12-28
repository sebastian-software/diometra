# How close are the controls?

Two 16 × 16 CSS pixel buttons sit 4 px apart. Their centers are 20 px apart. A 24 px circle around each center overlaps the other by 4 px along the line between them. Increase the gap to 8 px and the circles just touch. The controls remain the same size.

Try the [interactive page](../site/README.md) or replay the [Chrome fixture](../examples/targets.json) locally.

```sh
cargo run --locked -p diometra -- report examples/targets.json targets intersection
cargo run --locked -p diometra -- attention examples/targets.json targets
```

The fixture has seven candidates, six small boxes, two intersecting targets in one pair, one covered button and one offscreen candidate. The padded button counts at its outer size. The [live test](../tools/check_targets.py) changes the gap and reads the old capture again.

## Capture the neighborhood

Use a dedicated agent-browser session. Choose a scope large enough to include neighboring controls. A target outside that scope can intercept a sampled point but will be missing from the spacing comparisons.

```sh
diometra measure demo --targets > page.json
diometra report page.json targets
diometra report page.json targets intersection 0 5
diometra report page.json targets hitMismatch
diometra attention page.json targets
diometra views demo 1440x900 390x844 --targets --full-page > views.json
diometra report views.json targets small
```

For MCP, call `measure` with `{"targets":true}` or `views` with `{"sizes":[[390,844]],"targets":true}`. Use the resulting IDs in these example calls.

```text
report     {"measurementId":1,"instrument":"targets","group":"intersection","limit":3}
attention  {"measurementId":1,"shotId":2,"topics":["targets"]}
```

In overview measurements, target groups put viewport candidates first before applying the offset. Within each set they preserve the original order. Compact lists link the target and first peer by shot-local `ref` and `peerRef` when indexed, with a sampled accessible name if available. An offscreen row can offer `recapture` with resize permission.

MCP target group lists and target hints with `compactTargets: true` return counts of sampled points and inside hits, the total intersections and at most one peer. Pass an item's `report` arguments to `report` for the original row, including fragment boxes, individual samples and all recorded peers. Use `full: true` to export full rows up to the query limit. CLI reports are unchanged.

For a paired view pass each available `crop` to the crop tool. It includes the first intersecting peer. The crop is null if the pair extends outside the image. When available, [recapture](overview.md#document-coverage-and-follow-up-images) requests a new image of the target. It may omit the peer. Existing captures without `targetsVersion: 1` remain readable for other instruments. A targets query on those captures returns unavailable.

## Read the evidence

The [geometry](../core/src/targets.rs) models the spacing exception in [WCAG 2.2, criterion 2.5.8](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html) for axis-aligned rectangles in CSS pixels. It reports each direction independently.

| Group or field | Meaning |
| --- | --- |
| `all`, `small` | Eligible candidates, then the subset with width or height below 24 px. |
| `intersection` | A small target’s circle overlaps another candidate’s rectangle or another small target’s circle. Each row has a count and up to five examples. |
| `intersectingTargets` | Number of small targets whose circle intersects a peer rectangle or circle. |
| `intersectingPairs` | Number of distinct pairs with at least one such intersection. A pair counts once even when both directions intersect. |
| `spacing.horizontalGap`, `spacing.verticalGap` | Nonnegative edge distances along the two axes. A zero gap means the projections touch or overlap on that axis. |
| `spacing.rectanglesOverlap` | At least one pair of recorded rectangles shares positive area. Touching edges return false. |
| `spacing.spacingCirclesOverlap` | The two 24 px test circles overlap. Null when the peer has no test circle. |
| `spacing.circleOverlapsPeerRect` | This target’s test circle overlaps the peer rectangle. Reversing the pair can change this result. |
| `spacing.hitAreaOverlap` | Always `"unknown"` for this geometry test. The browser samples a few points and does not map the clickable regions. |
| `circleClearance` | Center distance minus 24 px for two small boxes. Null for a peer that needs no circle. |
| `targetClearance` | Distance from this center to the nearest point in the peer box minus 12 px. Also checked for long, narrow peers. |
| `inline` | Computed display is inline. Inspect surrounding text and the number of fragments. |
| `hitMismatch` | At least one sampled point hit something outside the candidate and its composed descendants. Inspect `samples[].hit`. |
| `unsampled` | No sampled point was available. Check `sampling` for offscreen boxes or the budget limit. |
| `excluded` | Native disabled, inert ancestry or pointer-events set to none. Check descendant overrides and modal context separately. |

For wrapped targets Chrome records up to 32 nonempty CSS client rectangles. A target keeps one size and one center based on its bounding box. The circle-to-peer distance uses the nearest peer fragment. Both gap components come from the same closest pair of rectangles. Check `spacingBasis` on each example. Single rectangles, older captures and targets with more than 32 fragments use the bounding box. The fragment count remains available. Fragment boxes cannot establish the exact painted or clickable area.

Each example in `facts.examples` includes the peer and its `spacing` object. In the compact overview, `evidence.facts.spacing` applies only to the first peer, identified by `peerRect` and, when available, `peerRef`. The row’s `intersectionCount` covers all its detected peers. In the seven-candidate fixture the two 16 px buttons have a 4 px horizontal gap. Their circles overlap, their rectangles are separate and each circle just touches the other button.

Negative clearance means overlap of the tested shapes. Zero means tangency. The optional `wcag-2.5.8-geometry/1` profile surfaces `target-spacing-intersection` for each affected non-inline candidate. It leaves inline candidates in the report because sentence context matters. Display alone cannot establish the inline exception.

The probe covers visible native buttons, inputs, selects, textareas, summaries, links and selected ARIA roles, including open shadow roots. It does not discover arbitrary event handlers. A role on a host and an internal button may implement the same action. Check for duplicate or equivalent actions, text context, user-agent sizing and essential presentation. Labels, pseudo-elements, clipping, shape, transforms, overlaps, closed roots and frames can change the effective hit region. Neither a hint nor an empty group establishes conformance.

### Explain missed samples

`facts.hitRelations` counts only missed points. A miss can hit a label associated with the control or its contents (`associated-label`), a composed ancestor (`ancestor`), another branch (`other-branch`) or nothing (`no-hit`). Older captures can report `unknown`. Full rows retain `samples[].relation` and the hit path. `clipped` flags a CSS clip or clip-path on the target itself. It cannot establish how much was hidden. Check the image before diagnosing a blocked control. These observations leave the underlying hit count unchanged.

## Coverage and cost

The browser samples the center and four inset corners that fall inside the viewport for up to 512 viewport candidates. For a multi-line target with several visible boxes it samples the centers of up to five visible boxes instead. It never clicks or scrolls to gather samples. A full-page PNG does not extend the sampling viewport. The Rust sweep checks up to 250,000 vertically plausible pairs. When `coverage.truncated` is true the intersection counts cover only the checked pairs. Read `unsampled` separately to assess hit sampling.

One local Chrome 151 release-build run on the Effective Agent homepage at `3efc2ce7` found 46 candidates, 21 small boxes and zero intersections at each width. Only 12 candidates had viewport samples. Medians of seven warm MCP calls per condition, excluding navigation and screenshots, were as follows.

| Viewport | Rows | Measure | With targets | Frozen report for three small boxes |
| --- | ---: | ---: | ---: | ---: |
| 1440 × 900 | 326 | 14.80 ms | 15.71 ms | 0.11 ms |
| 390 × 900 | 325 | 14.49 ms | 15.82 ms | 0.11 ms |

These numbers describe a single page and machine. Measure again for a dense table or a large component library.
