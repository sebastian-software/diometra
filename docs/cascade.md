# How Diometra traces a CSS value

A developer needs three answers. Which declaration won? Where did its value come from? What did the browser actually resolve? These answers can be different. The fixture's height wins with `revert-layer`, takes its value from a rule in the theme layer, and becomes 96px.

## What Chrome does

[Chrome DevTools CSSMatchedStyles](https://github.com/ChromeDevTools/devtools-frontend/blob/main/front_end/core/sdk/CSSMatchedStyles.ts) builds per-node cascades over matches from Blink. NodeCascade uses the ordering of those matches and accounts for importance, layers, scope and inline styles. DOMInheritanceCascade walks ancestors, considers registrations and follows variables. Chrome uses cycle detection in its frontend. The [CSS protocol](https://chromedevtools.github.io/devtools-protocol/tot/CSS/) exposes matching rules, computed styles and other primitives. It does not expose a complete winning source chain. CSS.resolveValues can evaluate expressions, but its result alone cannot distinguish two declarations that produce the same number.

Diometra independently implements a subset in Rust. It asks the live browser to supply facts that would otherwise require a second CSS engine. The [inherited property names](../cli/src/css/inherited.txt) derive from Chromium, with attribution in [the notices](../THIRD_PARTY_NOTICES.md). There is no dependency on the DevTools TypeScript frontend.

## Capture

1. Capture the selected elements including [open shadow roots](tokens.md) in the current document. For each single match, request CSS.getMatchedStylesForNode. Keep matching selectors, specificity if supplied, layer identity, condition labels, origin, importance, rule order and the declarations returned for each ancestor. Rule IDs are local to an ancestor. Declaration IDs are local to a captured target.
2. Keep the text, value, range and stylesheet ID that Chrome exposes. Ranges are zero-based, relative to the delivered stylesheet. HTTP(S) paths omit hosts, fragments and queries. CSSOM changes can eliminate original source text. When Chrome supplies a usable source map, original records its path, position and mapping precision.
3. Read resolved properties on the target. At each ancestor read the custom properties needed by its declarations. Use Typed OM presence to distinguish a valid empty value from an unavailable variable. Infer a missing shorthand expansion with the browser's parser on a detached style object. Capture direction, writing mode and affected animation properties.
4. For declarations with var() calls that can be substituted, ask CSS.supports in a batch whether the substituted tokens parse for the target property. This catches, for example, a color token supplied to width. This is a syntax check, not a way to force an invalid declaration to work. All DOM reads run on the live page. No stylesheet is rewritten.
5. Check the node ID again. An in-place style update can still race a multi-call capture. Keep the page stable and recapture after edits. Replay and MCP queries read saved facts only.

## Read the result

The CLI commands trace and uses share their implementation with the MCP trace tool. On MCP, set reverse to true for uses. The [fixture](../examples/cascade.js) and its [snapshot](../examples/cascade.json) require no network resources.

| Field | Meaning |
| --- | --- |
| declarations | Candidate evidence, including overrides and references in unused fallbacks. |
| resolvedOnTarget | Values at the selected element. These may differ from what a variable saw at its definition. |
| resolution.winner | First winning declaration, including a CSS-wide keyword if one won. |
| resolution.source | Declaration reached after following inheritance or rollback. Check status and defaulting before using it. |
| resolution.path, overridden | Declaration IDs followed and skipped during selection. |
| resolution.computed | Browser result from getComputedStyle on the target. A resolved CSS value is not necessarily a painted pixel measurement. |
| resolution.variables | Each visited var() use, branch, use-site depth, value at that depth, declaration, registration and cycle evidence. |
| resolution.longhands | Independent declaration IDs and values for a shorthand. |
| resolution.activeConsumers | Reverse query results for the variable name within this captured target. Name matching may include definitions on different ancestors. This is not a global index of a stylesheet. |

Only compare declaration positions within the same snapshot. For the card, --base is 5rem locally, 4rem on main and 1.5rem on :root. The font declaration refers to --alias, whose definition on :root sees 1.5rem. In the trace, inspect atAncestor and computedAtUse. A reverse lookup for --cold on edge retains two mentions but no active consumer.

## Interpretation and limits

- **declared** identifies a source in the represented cascade. **initial** and **registeredInitial** cover defaulting. **shorthand** directs callers to the individual longhands. A broad shorthand alone cannot describe later overrides.
- **invalidAtComputedValue** retains the failed declaration. It does not revive an earlier declaration on the same element. For an ordinary property, defaulting gives the initial or inherited behavior and the immediate parent-cascade candidate if available. A variable unavailable at its use site selects a fallback when present. Cycles are reported from same-element dependency paths combined with observed absence.
- **partial**, **ambiguous**, **animated** and **shadowScope** signal limits. Diometra does not arbitrate animated values, injected origins, all shadow encapsulation conflicts, arbitrary CSS functions or all typed registration validity cases. It supports common logical box mappings. It does not emulate all vendor aliases, nested anonymous layers, pseudo-elements, the full shorthand grammar, cross-frame inheritance or the rendering engine. CSS.supports does not prove validity in every computed-value context. Branch expansion is bounded to 64 levels and 1024 steps.
- **notCaptured** means there is no recorded declaration or target value for that query. **unavailable** with missingCascadeContext protects older recordings. A trace with no candidates does not prove absence in the source tree.

Reference specifications cover [the cascade](https://www.w3.org/TR/css-cascade-5/) and [custom properties](https://www.w3.org/TR/css-variables-1/). The tests compare Diometra's sources with authored fixtures and Chrome's measured values. They do not compare every result to the visual DevTools panel.

## Reproduce the browser checks

Run from the root with agent-browser installed and a local Chrome engine. The snapshot file path must be absolute because Cargo runs tests from the CLI crate.

```sh
set -eu
cargo build --locked
session="diometra-cascade-$$"
agent-browser --session "$session" --engine chrome open about:blank
trap 'agent-browser --session "$session" close' EXIT
agent-browser --session "$session" eval --stdin < examples/cascade.js
target/debug/diometra capture "$session" card=#example edge=#edge > target/cascade.json
DIOMETRA_TEST_SNAPSHOT="$PWD/target/cascade.json" cargo test --locked --test cascade
```
