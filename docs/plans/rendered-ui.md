# From a screenshot to an accessibility finding

**First outcome.** A reviewer selects a field in a screenshot and learns which visible label belongs to it, what Chrome calls it, where Tab lands and which parts of the answer are uncertain. They can inspect the evidence again after the page changes.

The [decisions](../adr/README.md) own the rationale. This is the delivery order, starting from commit `42cfa0e`. Only the baseline below is executable today. Package names describe work and do not reserve CLI commands or schemas.

## Run the baseline

Use stable Rust from the repository root. The first three commands after the build read committed files offline.

```sh
cargo build --release --locked
target/release/eupal report examples/reading.json rhythm sectionPair
target/release/eupal attention examples/reading.json rhythm wrapping
target/release/eupal impact examples/tokens.json --space 0
```

Expect section relationships, optional reading hints and the consumers of one token definition. For live checks use Python 3, agent-browser and Chrome. The example creates and closes its own blank test session.

```sh
python3 -B tools/check_labels.py
```

The [fixture](../../examples/labels.js) has a visible Email label and a conflicting Phone name in an open shadow root. The [check](../../tools/check_labels.py) removes the override, verifies that the name changes while geometry stays fixed, replays the old inspection and follows Tab to Email, Tab to Continue, Shift+Tab back to Email. PNG byte equality is diagnostic. The example knows the visible label in advance. Eupal still needs to discover that relationship on an unfamiliar page.

Current capabilities include [visual inspection and pins](../inspection.md), [four surface and stacking instruments](../instruments.md), [rhythm, wrapping, focus and responsive captures](../reading.md) and [CSS provenance](../cascade.md). Single-target AX inspection and individual key steps are available. Page-wide AX association, keyboard path analysis and external audit integration remain proposals.

## Next change · explain one label

Start here. No new dependency, whole-page scan or rule engine is required. Implement the smallest test of [ADR-0006](../adr/0006-semantics.md).

1. Extend the fixture with a matching label, an accessible name with extra context, an icon-only button, a slotted control, a hidden label and a replacement at the same selector. Give each case an expected association and an explicit uncertainty case.
2. Follow `Browser::inspect` in [visual.rs](../../cli/src/browser/visual.rs) and the [inspection probe](../../cli/src/browser/inspect.js). Add an opt-in single-target field for label evidence. Capture native label relationships and explicit naming references, relevant text fragments, role, name and available sources. Keep host and internal target distinct. Verify identity before joining reads. Return unknown when association or visibility cannot be established.
3. Save the evidence in the existing inspection record. Compare the supported text cases in Rust with a documented normalization method. Preserve inputs and distinguish absent, unresolved, matching and conflicting cases. A longer name containing the visible label can match. An icon-only button has a different question about naming.
4. Expose the result through CLI and MCP using the same implementation. Start from selector and from `shotId` plus element. Preserve `read` and `diff` on stored inspections. Make a separate hint opt-in only after the comparison is tested. Update the [skill](../../skills/eupal/SKILL.md) with one selective query.

**Done when** the live check can discover the mismatch without a hard-coded label in the implementation, locate it from a screenshot and replay the old result after repair. A detached target fails explicitly. Existing inspection payloads and cost stay unchanged when the field is omitted. If proof requires collecting unrelated page text, return uncertainty and revisit the scope.

## Delivery sequence

Numbers give a suggested order. The prerequisite column identifies actual dependencies. Each package should yield one usable question with a positive case, a counterexample and an unknown case.

| Package | Prerequisite | Delivery and acceptance evidence |
| --- | --- | --- |
| 1 · Field labels | Current inspection | Deliver the single-field workflow above. Use a real HTML Plus field as a follow-up when a local fixture is available. |
| 2 · Tab order | Existing `focus_step` | Use [interaction.rs](../../cli/src/browser/interaction.rs) and [store limits](../../cli/src/mcp/store.rs) to record bounded forward and reverse paths. Return stop reason and partial coverage. Prove a reordered form, a shadow control, a valid tablist and a modal cycle. Show a numbered crop for one stable viewport. Split the view on scroll or layout change. |
| 3 · Scoped semantics | 1 for association semantics | Batch a selected group. Compare adjacent article titles using role, level, relative type, geometry and containment. Flag a styled paragraph among peer headings for review. Keep a large price and an intentional subtitle as controls. Extend to fieldsets and landmarks after these cases work. |
| 4 · Target spacing | Existing measurement rows | Compare candidate hit areas and nearby targets, with evidence for inline links, overlapping controls and exceptions. Show a small isolated control beside a crowded example. Distinguish bounding rectangles from verified hit areas. |
| 5 · State consistency | 2 for paths, 1 for naming comparisons | In a resettable fixture compare the effect of click and role-appropriate keys. Check panel visibility against expanded state, error association and focus return. Detect a no-op key handler. Never activate arbitrary page controls. |
| 6 · Existing audit results | 3 for verified group attribution | Try a local axe result against the [rule map](rules.md). Preserve incomplete and unmatched entries, detect stale identity, and show one merged finding with original sources. Use [ADR-0008](../adr/0008-reuse.md) to decide whether to embed anything. |
| 7 · Text resilience and reflow | Existing views and wrap trial | Compare normal and [increased text spacing](https://www.w3.org/WAI/WCAG22/Understanding/text-spacing.html) in a test tab. Show new clipping or overlap, verify restoration after failure, then examine [narrow reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html) with a legitimate scrollable table as a control. |

## Other questions worth preserving

- **Alignment and consistency.** Compare repeated cards within the same group. Show baseline and edge offsets, subpixel differences, peer count and exceptional instances. Separate intentional variants before suggesting an outlier.
- **Reading and hierarchy.** Extend heading fragments to body line lengths, actual fallback faces, truncation and local type scales. Compare density, whitespace, separators and competing emphasis within a section. Keep reasons separate from any weighting.
- **Color and motion.** Begin with solid backgrounds and alpha composition. Mark gradients, imagery and occlusion uncertain until supported. Compare state cues beyond color. Test reduced motion, forced colors and theme changes independently.
- **Additional trials.** Test zoom, longer translations, RTL and different writing modes one at a time. Record applied conditions. A viewport resize alone does not demonstrate zoom or device behavior.

## Check each delivery

Recheck [module ownership](../architecture.md), CLI help and MCP tool definitions against the baseline before implementing. Keep new capture opt-in. If the evidence format changes, replay previous fixtures and distinguish unavailable data from an empty result. Never recapture during replay. Keep the older path usable until callers have migrated.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 -B tools/check_labels.py
python3 -B tools/check_reading.py
```

Expect clean Rust checks and passing Chrome fixtures including restoration, focus and frozen evidence. Extend the relevant checks for each new behavior. Compare a narrow query, a scoped batch and offline replay on the same recorded inputs where possible. Measure browser calls, response bytes, retained images and elapsed time separately. Record browser, build, viewport, sample count and page size. Use the existing [benchmark](../../tools/bench_header.py) as a baseline for selective reads. Do not extrapolate a fixture result to arbitrary sites.

When a package lands, move supported behavior into the relevant guide, link the test here, update the next change and revisit its proposed ADR. Leave open questions visible when the evidence falls short.
