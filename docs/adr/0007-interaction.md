# ADR-0007 · Record bounded keyboard paths and controlled trials

**Accepted** · Updated 2026-12-24 · [All decisions](README.md)

## Context

A positive tabindex suggests a possible issue. It cannot show where Tab lands after a menu opens. A keyboard handler may have no effect. An ordered record of inputs and observed changes can answer both questions.

## Decision

Build on [single key steps](../../cli/src/browser/interaction.rs). An interaction trace links an initial state to ordered inputs and resulting observations. Keep CSS provenance under the existing `trace` command. Record target identity, focus chain, accessible role and name, active descendant where applicable, scroll, relevant bounds and supporting shot references. Keep partial results and an explicit stop reason on limits, lost focus, unsupported frames, navigation, repetition or capture failure.

Compare forward and reverse traversal with semantic groups and visual positions. Follow writing mode and local group order. [Logical focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html) can have multiple valid paths. Distinguish a modal focus cycle from a trapped user and a [tab widget](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/) from a sequence of independent buttons. A composite can move its active descendant while DOM focus stays on its container.

A trial compares observations under controlled changes. For activation, start each input from an equivalent reset state and compare a declared effect, such as an expanded panel. For layout, vary one factor and report actual applied values. Preserve the baseline and record restoration failures.

## Consequences

Never send input during passive measurement. Require an explicit action and a disposable test context for state-changing experiments. No automatic clicking of arbitrary controls. Bound steps and image storage, reserve capacity before input and retain usable metadata when images are omitted. Keep single-key focus observations for pixel comparisons. Batch traversal when only the path and optional numbered images matter.

## Evidence and review

2026-12-24 · [A local dismissal trial](../../tools/check_review_details.py) compares search field position, visible result boxes and actual Tab stops before and after a host-selected action. The post-action trace stays in the same disposable document because an isolated browser can retain the original banner. A main-landmark stop keeps a predictable upper bound even when navigation precedes the field.

2026-12-18 · Adopted [bounded Tab paths](../keyboard.md) after testing a modal cycle, an intercepted key, a composite widget, reverse traversal, open shadow roots and segment changes. Every path reports partial coverage.

One local release run of [check_htmlplus.py](../../tools/check_htmlplus.py) on Chrome 151 at 640 × 510 with html+ 387ed96 followed three Tab stops from Email to Continue. One unannotated path call took 75.9 ms, returned 2,649 response bytes and stored no PNGs. Three focus calls took 247.8 ms in total, returned 9,683 response bytes and stored six PNGs totaling 104,959 bytes. The latter also compute pixel differences. The sample excludes setup, reset and image reads. Rerun on representative pages before changing storage or timing assumptions.
