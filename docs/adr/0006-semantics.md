# ADR-0006 · Connect visible content, document structure and browser semantics

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A visible label can be correct while the focused field has the wrong accessible name. Conversely, two article titles can look identical while one introduces a subsection. A global font-size ranking cannot establish meaning.

## Decision

Acquire scoped evidence only on request. For each candidate distinguish DOM ownership, composed placement, observed geometry, explicit HTML relationships and the browser's accessibility (AX) node. Preserve the role, name, ignored state and available name sources. For a scoped hierarchy comparison keep role, level, ignored state and name presence, omitting the name text. Keep the host, slotted label and internal field distinct. A screen reader may present browser evidence differently.

Use a browser node identity within one document and capture, then translate it to local references for replay. Allow missing and ambiguous associations. A CSS selector or matching rectangle alone cannot prove identity. Recheck attachment and state across reads. Flag unsupported roots, frames, clipping, truncated text and unstable results. Keep absent names distinct from unavailable evidence.

Start with visible label text versus the field's accessible name under [Label in Name](https://www.w3.org/WAI/WCAG22/Understanding/label-in-name.html). Compare the relevant visible words with the name, allowing additional context. Record how text was obtained. DOM text alone cannot establish what was painted. Keep text collection scoped and exclude field values.

## Consequences

The same associations can support [semantic hierarchy](https://www.w3.org/WAI/WCAG22/Understanding/info-and-relationships.html), lists, table headers, landmarks, fieldsets and error messages. Infer visual peers locally from repeated structure, edges, spacing and type. Show competing interpretations. Defer a general visual tree until simpler comparisons fail.

## Evidence and review

2026-12-18 · Adopted the single-target association model. The [label test](../../tools/check_labels.py) covers screenshot selection, hidden labels, slots, unresolved references, replay and replacement at the same selector. The [html+ example](../../tools/check_htmlplus.py) also exercises a separate host label and internal editor. The [guide](../keyboard.md) describes the limits of this evidence.

2026-12-18 · Adopted [scoped title comparisons](../hierarchy.md). In the Effective Agent homepage at 3efc2ce7, the two maker titles share size, weight, line height, font stack and inset. Their letter spacing differs. Preserve tracking in the evidence and allow the comparison. The first title names the section, the second names an article. This is a reason to expose both ownership relationships before suggesting a change. The [replay fixture](../../examples/hierarchy.json) covers the contrasting case of genuine peers.

Revisit before grouping multiple editors under one host or inferring unassociated labels from proximity. Page-wide joins and generic visual hierarchy remain open.
