# ADR-0006 · Connect visible content, document structure and browser semantics

**Proposed** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A visible label can be correct while the focused field has the wrong accessible name. Conversely, two article titles can look identical while one introduces a subsection. A global font-size ranking cannot establish meaning.

## Proposal

Acquire scoped evidence only on request. For each candidate distinguish DOM ownership, composed placement, observed geometry, explicit HTML relationships and the browser's accessibility (AX) node. Preserve the role, level, name, ignored state and available name sources. Keep the host, slotted label and internal field distinct. A screen reader may present browser evidence differently.

Use a browser node identity within one document and capture, then translate it to local references for replay. Allow missing and ambiguous associations. A CSS selector or matching rectangle alone cannot prove identity. Recheck attachment and state across reads. Flag unsupported roots, frames, clipping, truncated text and unstable results. Keep absent names distinct from unavailable evidence.

Start with visible label text versus the field's accessible name under [Label in Name](https://www.w3.org/WAI/WCAG22/Understanding/label-in-name.html). Compare the relevant visible words with the name, allowing additional context. Record how text was obtained. DOM text alone cannot establish what was painted. Keep text collection scoped and exclude field values.

## Consequences

The same associations can support [semantic hierarchy](https://www.w3.org/WAI/WCAG22/Understanding/info-and-relationships.html), lists, table headers, landmarks, fieldsets and error messages. Infer visual peers locally from repeated structure, edges, spacing and type. Show competing interpretations. Defer a general visual tree until simpler comparisons fail.

## Decision gate

Today [inspect](../../cli/src/browser/visual.rs) returns name, role and ignored state for one target. Extend the [label example](../../examples/labels.js) to prove correct, conflicting and unresolved associations across open roots and slots. Accept the association model only if replacement never silently binds a new element and offline replay retains uncertainty.
