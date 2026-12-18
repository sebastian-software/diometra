# ADR-0007 · Record bounded keyboard paths and controlled trials

**Proposed** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A positive tabindex suggests a possible issue. It cannot show where Tab lands after a menu opens. A keyboard handler may have no effect. An ordered record of inputs and observed changes can answer both questions.

## Proposal

Build on [single key steps](../../cli/src/browser/interaction.rs). An interaction trace links an initial state to ordered inputs and resulting observations. Keep CSS provenance under the existing `trace` command. Record target identity, focus chain, accessible role and name, active descendant where applicable, scroll, relevant bounds and supporting shot references. Keep partial results and an explicit stop reason on limits, lost focus, unsupported frames, navigation, repetition or capture failure.

Compare forward and reverse traversal with semantic groups and visual positions. Follow writing mode and local group order. [Logical focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html) can have multiple valid paths. Distinguish a modal focus cycle from a trapped user and a [tab widget](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/) from a sequence of independent buttons. A composite can move its active descendant while DOM focus stays on its container.

A trial compares observations under controlled changes. For activation, start each input from an equivalent reset state and compare a declared effect, such as an expanded panel. For layout, vary one factor and report actual applied values. Preserve the baseline and record restoration failures.

## Consequences

Never send input during passive measurement. Require an explicit action and a disposable test context for state-changing experiments. No automatic clicking of arbitrary controls. Bound steps and image storage, reserve capacity before input and retain usable metadata when images are omitted. Reusing the single-step API is simpler until repeated requests or missing path evidence justify batching.

## Decision gate

Demonstrate forward and reverse paths, a legitimate modal cycle, an unintended loop and a focus change in an open root. Prove a bounded partial run cannot be mistaken for full coverage. Measure call count and retained bytes against repeated `focus` calls before choosing a public format.
