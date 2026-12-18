# ADR-0005 · Make attention an optional, versioned interpretation

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A heading can sit nearer the previous section than its own paragraph. That is worth inspecting, especially if HTML identifies the heading as the next section's label. A border, fill change or deliberate composition can still make the grouping clear.

## Decision

Keep measurements available independently. Derive observations from comparable evidence, such as signed inner and outer gaps. Apply [versioned attention rules](../../core/src/attention.rs) only on request. Return the reason, supporting measurements and a route back to the affected element or paired crop. A missing measurement cannot justify an all-clear.

Use distinct grounds for future hints. A standard needs its criterion, scope and exceptions. Platform guidance needs its platform and units. A perception principle needs an observable comparison. A heuristic needs its assumptions. An outlier needs its peer group and sample size. Keep project preferences in the caller's skill.

For instance, evaluate [WCAG target spacing](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html) separately from [Apple control sizes](https://developer.apple.com/design/human-interface-guidelines/accessibility). CSS pixels and platform points have different contexts. Refactoring UI and Effective Web can suggest questions about grouping without imposing a universal minimum gap.

## Consequences

The [reading profile](../reading.md) has provisional thresholds. Version changes in meaning so the same frozen inputs can be interpreted consistently. A general rule language or configurable file format can wait until multiple profiles demonstrate a need. Reviewers retain the final judgment.

## Target spacing

The [target spacing profile](../targets.md) keeps sampled hits separate from bounding-box comparisons. It highlights intersections for non-inline candidates. The [live fixture](../../tools/check_targets.py) changes spacing without changing size and keeps inline, excluded, occluded and offscreen cases visible in the report. The [interactive page](../../site/README.md) uses the same Rust geometry to explain the threshold.

## Review

For each hint keep a triggering fixture, a visually similar counterexample and an unavailable case. Check that plain reports remain unchanged when hints run. Revisit rules that routinely direct reviewers to benign cases.
