# Diometra architecture and extraction plan

Use the [living ADRs](adr/README.md) for scope, rationale and open decisions. The [delivery plan](plans/rendered-ui.md) connects those decisions to fixtures and acceptance checks. This page maps current modules and extraction candidates.

## Boundaries

| Component | Owns | Excludes |
| --- | --- | --- |
| core/src/lib.rs | Pure geometry, subpixel coordinates, finite inputs | Browser I/O, config, judgments |
| core/src/hierarchy.rs and cli/src/browser/hierarchy.rs | [Scoped title peers and browser roles](hierarchy.md) | Inferring the intended document outline |
| core/src/targets.rs and measurement/src/targets.rs | [Directed spacing and sampled hit evidence](targets.md) | Conformance verdicts and arbitrary event handlers |
| inspector/ | [Shared Web Component and Vite plugin](inspector.md), drawing and scoped capture | Remote code loading and browser session management |
| wasm/ and extension/ | [Chrome side panel](../extension/README.md), scoped capture, overlay drawing and export | Persistent site access and CDP |
| tools/playground.rs and site/ | [WebAssembly examples](../site/README.md) using the Rust core on a local DOM | Remote inspection and browser automation |
| core/src/reading.rs | Semantic groups, signed gaps and line widths | Browser access and stylistic decisions |
| core/src/labels.rs and cli/src/browser/labels.rs | [Single-control label evidence](keyboard.md), normalized comparison and optional hints | Inferring intent from proximity |
| cli/src/browser/tab_order.rs | Bounded keyboard paths, segment images and replay records | Activating controls and resolving focus traps |
| core/src/attention.rs | Optional, versioned prompts for review | User intent and conformance verdicts |
| cli/src/browser/views.rs and interaction.rs | [Viewport changes, keyboard steps and explicit wrap trials](reading.md) | Autonomous navigation |
| core/src/instruments.rs and shadow.rs | [Four measurement indexes](instruments.md), containment, shadow parsing and peer overlap | DOM, I/O, design policy |
| probes/measure.js and measurement/src/lib.rs | Composed traversal, versioned rows and paged evidence | Source resolution or browser access during replay |
| cli/src/probe.js | Batched DOM geometry and selected resolved styles | Browser startup, screenshots, interactions |
| cli/src/browser.rs | One attached tab, CDP requests, CSS metadata | General automation, page navigation |
| cli/src/css.rs | CSS evidence and offline cascade modules | Inferring provenance from equal pixel values |
| cli/src/snapshot.rs | Versioned file types, validation and queries | Live browser access during replay |
| cli/src/maps.rs | Map decoding and lookup of generated positions | Reading project files |
| cli/src/css/graph.rs | [Token graph](tokens.md), ownership and lookup | Simulating edits |
| cli/src/mcp.rs | Immutable records for captures, scans, screenshots, measurements and inspections, tool routing, stdin/stdout | Shared global browser state |
| cli/src/review.js | Explicit, temporary human feedback | Measurement policy, edits, autonomous actions |

The CLI and Wasm extension share the measurement reader, indexes and snapshot format. The dependency-free core owns geometry. Chrome acquisition and export stay with the host. The extension replaces the entire live observation after invalidation and ignores drawing commands for older revisions. The [attention profile](adr/0005-attention.md) can surface evidence for review. The caller owns design expectations. Auditable policies such as project token conformance can consume the same data in a separate deterministic checker.

## What a trace means

The [cascade contract](cascade.md) describes the captured facts, selection order, variable graph, status values, and cases where Diometra cannot establish provenance. See the [third-party notices](../THIRD_PARTY_NOTICES.md) for inherited-property metadata.

## Visual inspection

The [inspection guide](inspection.md) describes the screenshot lifecycle, field selection and benchmarks. The persistent browser connection owns weak element references. Indexed screenshots keep bounds and an interned table of computed styles in Rust. Locate and shot-based inspect read this evidence without Chrome. Selector and note queries and explicit live inspections acquire new measurements. Each inspection writes its own record. Skills guide the choice of evidence.

## Transport

MCP stdio keeps a process alive per agent. A persistent CDP WebSocket handles the attached browser. Only session discovery calls agent-browser, twice at first use. A live capture scales with the number of requested nodes and matching declarations. Reading a revision never runs another CLI or browser operation. Start with one owner. A Unix socket broker only becomes useful for multiple independent clients sharing one browser and capture cache. It would require explicit session ownership, private socket permissions, a revision namespace and cleanup. Avoid adding another process until that use case is measured.

Browser support is capability-based in the proposed design. The implemented live backend requires Chromium CDP. For [Ladybird](https://ladybird.org/newsletter/2026-10-31/), first verify WebDriver BiDi script execution and run the same DOM probe over identical fixtures. Keep CSS source evidence optional until a corresponding API is proven. [Lightpanda](https://lightpanda.io/blog/posts/lightpanda-1-0) is a candidate for DOM and content extraction only. Never substitute a different engine’s geometry for the user's target. Neither alternative has been run here.

## What to extract from Impeccable

The first port adapts shadow parsing and candidate checks from [measures.rs](https://github.com/pbakaus/impeccable/blob/08fbb290572705f31dd1f7f78eeeffedc21b619a/crates/foundation/src/css/measures.rs#L724-L905). See the [changes and license](../THIRD_PARTY_NOTICES.md#impeccable). Tests compare 13 upstream examples including negative spreads and transparent layers. Browser rows use computed CSS px. The upstream authored shorthand case without color falls outside this parser. Use [engine-v0.1.54](https://github.com/pbakaus/impeccable/tree/engine-v0.1.54) as the comparison baseline. For each future port, record the upstream commit, path, changes and license notices, add a reference fixture, compare numeric output, then integrate the smallest independently testable function. Keep the original CLI out of the runtime dependency tree.

| Upstream | Candidate | Test before integrating | Leave behind |
| --- | --- | --- | --- |
| [15-snapshot.js](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/browser-bundle/15-snapshot.js) | Range fragments, pseudo styles, open shadow roots | Multi-line, transformed and scrolled text | Detector-specific field lists and full HTML capture |
| [16-instrument-facts.js](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/browser-bundle/16-instrument-facts.js) | Glyph estimates, drawn image bounds | Ligatures, RTL, font fallback, object-fit crops | Assumptions about which edges should align |
| [SnapshotDom](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/foundation/src/browser/snapshot.rs) | Batched hit-test requests and recorded answers | Replay must distinguish unobserved points from empty stacks | Browser callbacks from pure measurements |
| [color.rs](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/foundation/src/color.rs) | Alpha composition, luminance and numeric contrast | Transparent backgrounds and reference color pairs | Palette labels, minimum scores |
| [align.rs](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/crates/core/src/instrument/align.rs) | Baseline and ink geometry | Return 0, 0.25 and 30 px equally | Thresholds, fixes, inferred intent |
| [Live workflow](https://github.com/pbakaus/impeccable/blob/engine-v0.1.54/skill/reference/live.md) | Explicit selection and user feedback | Start, select, save, list, stop and verify removal | Variant generation, HMR rewriting and automatic acceptance |

## Verification

Run cargo test --workspace --locked, cargo fmt --all -- --check and cargo clippy --workspace --all-targets --locked -- -D warnings. The offline tests include actual recorded snapshots, CSS fallback and cycle parsing, error states and MCP framing. For the live check, run the style fixture from the README in a dedicated tab, keep its session open and launch diometra mcp with the same session. Capture title=h1 and sub=p, check 24px for font-size and padding-left, check the reverse path from --step, replay a previous revision, release it and verify rejection, then add a note to #total and remove the overlay.

Before the cascade work, a local smoke measurement used agent-browser 0.43.0, Chrome 151.0.7922.71, two nodes, a debug binary and a Python stdio client. The first call including discovery took about 24 ms with the browser already open. Ten subsequent captures had a median near 7.9 ms. The median of 100 additional cached relate calls was 0.079 ms. This is a tiny local fixture, not a production latency claim.
