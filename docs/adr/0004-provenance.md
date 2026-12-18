# ADR-0004 · Preserve authored CSS beside rendered values

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A rendered 24 px may originate in a literal, a relative unit, an inherited variable or a fallback. Searching for matching numbers cannot identify what to change.

## Decision

Keep authored text and computed values separate. Record competing declarations, the selected declaration and its supplying source where available. Follow custom properties at their definition scope. Distinguish active dependencies, unused fallbacks and unresolved branches. Preserve generated positions alongside mapped locations. Show uncertainty when source text or cascade evidence is incomplete.

Use a targeted [trace](../cascade.md) for a property and a scoped [token graph](../tokens.md) for reverse queries. Distinguish owners of identically named variables, including open shadow roots and slotted content. Impact describes observed consumers in this capture. An edit may change the cascade or activate other branches.

## Consequences

Tracing costs more than reading computed CSS, so the caller opts in. Keep external source-map access under explicit caller control. Never infer units or a winning rule from equal values. A complete replacement for the browser's style engine is outside scope.

## Review

Use the [cascade](../../cli/tests/cascade.rs) and [token](../../cli/tests/tokens.rs) fixtures, including inherited aliases, layers, fallback and repeated names. When Chrome and replay disagree, preserve the discrepancy and add a reduced case before extending resolution.
