# Eupal architecture and extraction plan

## Boundaries

| Component | Owns | Excludes |
| --- | --- | --- |
| core/src/lib.rs | Pure geometry, subpixel coordinates, finite inputs | Browser I/O, config, judgments |
| cli/src/probe.js | Batched DOM geometry and selected resolved styles | Browser startup, screenshots, interactions |
| cli/src/browser.rs | One attached tab, CDP requests, CSS metadata | General automation, page navigation |
| cli/src/css.rs | CSS tokens, reference graph, returned source evidence | Cascade arbitration, guessing variable provenance from equal pixel values |
| cli/src/snapshot.rs | Versioned file types, validation and queries | Live browser access during replay |
| cli/src/mcp.rs | One cached revision, tool routing, stdin/stdout | Shared global browser state |
| cli/src/review.js | Explicit, temporary human feedback | Measurement policy, edits, autonomous actions |

Keep these modules together until another consumer needs a separate crate. Skills own design expectations. Auditable policies such as project token conformance can consume the same data in a separate deterministic checker.

## What a trace means

Capture reads client rectangles and resolved styles in one synchronous JS pass. Chromium’s [CSS domain](https://chromedevtools.github.io/devtools-protocol/tot/CSS/) then supplies getMatchedStylesForNode for each unique target. Eupal keeps explicit, enabled, parsed regular author and inline candidates with text or source ranges. A second style read obtains getPropertyValue for the captured names on the target. [Resolved values](https://developer.mozilla.org/en-US/docs/Web/API/Window/getComputedStyle) may be pixels, keywords, serialized colors or other tokens. Custom properties may retain units.

- text is the browser-supplied declaration when available, including original punctuation. value is the reported property value. range is a zero-based stylesheet range. stylesheetPath is best effort for HTTP(S) sources and omits the host, query and fragment. Sheet IDs are session-local. A range is not necessarily a position in an original Sass or TypeScript file.
- ancestor is 0 for the element, 1 for its parent and so on. The graph follows custom-property names across all captured candidates. It parses nested CSS functions with cssparser and keeps fallback references. It ignores strings and comments, bounds traversal depth and visits cyclic names once. reverse walks the consumers within this evidence set only.
- resolvedOnTarget reports target values, even when the candidate came from an ancestor. Missing capture evidence yields unavailable. A missing entry cannot prove a declaration does not exist. See the [recorded example](../examples/styles.json).
- An element can change between protocol calls. The adapter checks the queried node ID again, but applying new CSS to the same node is not an atomic operation. Keep the page stable. A future adapter should associate evidence with a document generation and detect invalidation.
- To prove the effective chain, preserve cascade layers, source order, specificity, inline and important precedence, conditions, logical mappings and shorthand effects. Resolve inherited variable substitutions at their defining element. Account for @property, cycles, CSS-wide keywords, animation and fallback selection. Return ambiguous when evidence is insufficient. Verify against Chrome DevTools with controlled fixtures before labeling any declaration as the winner.

## Transport

MCP stdio keeps a process alive per agent. A persistent CDP WebSocket handles the attached browser. Only session discovery calls agent-browser, twice at first use. A live capture scales with the number of requested nodes and matching declarations. Reading a revision never runs another CLI or browser operation. Start with one owner. A Unix socket broker only becomes useful for multiple independent clients sharing one browser and capture cache. It would require explicit session ownership, private socket permissions, a revision namespace and cleanup. Avoid adding another process until that use case is measured.

Browser support is capability-based in the proposed design. The implemented live backend requires Chromium CDP. For [Ladybird](https://ladybird.org/newsletter/2026-10-31/), first verify WebDriver BiDi script execution and run the same DOM probe over identical fixtures. Keep CSS source evidence optional until a corresponding API is proven. [Lightpanda](https://lightpanda.io/blog/posts/lightpanda-1-0) is a candidate for DOM and content extraction only. Never substitute a different engine’s geometry for the user's target. Neither alternative has been run here.

## What to extract from Impeccable

This tree contains newly written code based on the earlier local prototype. No Impeccable sources or history have been imported. Use [engine-v0.1.54](https://github.com/pbakaus/impeccable/tree/engine-v0.1.54) as the comparison baseline. For each future port, record the upstream commit, path, changes and license notices, add a reference fixture, compare numeric output, then integrate the smallest independently testable function. Keep the original CLI out of the runtime dependency tree.

| Upstream | Candidate | Test before integrating | Leave behind |
| --- | --- | --- | --- |
| [15-snapshot.js](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/browser-bundle/15-snapshot.js) | Range fragments, pseudo styles, open shadow roots | Multi-line, transformed and scrolled text | Detector-specific field lists and full HTML capture |
| [16-instrument-facts.js](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/browser-bundle/16-instrument-facts.js) | Glyph estimates, drawn image bounds | Ligatures, RTL, font fallback, object-fit crops | Assumptions about which edges should align |
| [SnapshotDom](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/foundation/src/browser/snapshot.rs) | Batched hit-test requests and recorded answers | Replay must distinguish unobserved points from empty stacks | Browser callbacks from pure measurements |
| [color.rs](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/foundation/src/color.rs) | Alpha composition, luminance and numeric contrast | Transparent backgrounds and reference color pairs | Palette labels, minimum scores |
| [align.rs](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/core/src/instrument/align.rs) | Baseline and ink geometry | Return 0, 0.25 and 30 px equally | Thresholds, fixes, inferred intent |
| [Live workflow](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/skill/reference/live.md) | Explicit selection and user feedback | Start, select, save, list, stop and verify removal | Variant generation, HMR rewriting and automatic acceptance |

## Verification

Run cargo test --workspace --locked, cargo fmt --all -- --check and cargo clippy --workspace --all-targets --locked -- -D warnings. The offline tests include actual recorded snapshots, CSS fallback and cycle parsing, error states and MCP framing. For the live check, run the style fixture from the README in a dedicated tab, keep its session open and launch eupal mcp with the same session. Capture title=h1 and sub=p, check 24px for font-size and padding-left, check the reverse path from --step, reject a stale revision, then add a note to #total and remove the overlay.

The local smoke measurement used agent-browser 0.43.0, Chrome 151.0.7922.71, two nodes, a debug binary and a Python stdio client. The first call including discovery took about 24 ms with the browser already open. Ten subsequent captures had a median near 7.9 ms. The median of 100 additional cached relate calls was 0.079 ms. This is a tiny local fixture, not a production latency claim.
