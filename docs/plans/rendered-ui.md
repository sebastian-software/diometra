# From a screenshot to an accessibility finding

**First outcome.** A reviewer selects a field in a screenshot and learns which visible label belongs to it, what Chrome calls it, where Tab lands and which parts of the answer are uncertain. They can inspect the evidence again after the page changes.

The [decisions](../adr/README.md) own the rationale. This is the delivery order, starting from commit `42cfa0e`. Packages 1–3 are available in the [keyboard](../keyboard.md) and [hierarchy](../hierarchy.md) guides. The [product brief](../product.md) pairs each upcoming question with a demonstration and a counterexample. Package names describe work and do not reserve CLI commands or schemas.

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

The [fixture](../../examples/labels.js) has a visible Email label and a conflicting Phone name in an open shadow root. The [check](../../tools/check_labels.py) removes the override, verifies that the name changes while geometry stays fixed, replays the old inspection and follows Tab to Email, Tab to Continue, Shift+Tab back to Email. PNG byte equality is diagnostic. The check now verifies the discovered relationship, including inspection from screenshot coordinates. [Tab-order tests](../../tools/check_tab_order.py) cover forward and reverse walks, visual ordering, focus cycles, layout changes and scrolling. [HTML Plus integration](../../tools/check_htmlplus.py) compares host and internal controls on a local checkout.

## Next change · target spacing

Ask which small controls need a closer look. Show the same pair of controls with generous spacing and then crowded together. Start with existing rectangles and control candidates. Compare potential targets under the [WCAG spacing exception](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html), then sample hit regions where layout evidence is ambiguous. Include a text link and a padded icon button as controls. Preserve uncertainty when the effective hit area is unknown. A size threshold alone cannot decide the outcome.

## Delivery sequence

Numbers give a suggested order. The prerequisite column identifies actual dependencies. Each package should yield one usable question with a positive case, a counterexample and an unknown case.

| Package | Prerequisite | Delivery and acceptance evidence |
| --- | --- | --- |
| 1 · Field labels | Delivered | [Single-target comparison and replay](../../tools/check_labels.py) with an optional html+ test. |
| 2 · Tab order | Delivered | [Bounded paths](../../cli/src/browser/tab_order.rs) with reverse traversal, group comparisons, explicit stop reasons and optional annotated viewports. |
| 3 · Scoped semantics | Delivered for title peers | [Interactive example](../../examples/hierarchy.html) and [Chrome check](../../tools/check_hierarchy.py) compare heading levels, role differences and owner labels. General landmark and fieldset inference remains open. |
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
python3 -B tools/check_tab_order.py
python3 -B tools/check_hierarchy.py
python3 -B tools/check_reading.py
```

Expect clean Rust checks and passing Chrome fixtures including restoration, focus and frozen evidence. Extend the relevant checks for each new behavior. Compare a narrow query, a scoped batch and offline replay on the same recorded inputs where possible. Measure browser calls, response bytes, retained images and elapsed time separately. Record browser, build, viewport, sample count and page size. Use the existing [benchmark](../../tools/bench_header.py) as a baseline for selective reads. Do not extrapolate a fixture result to arbitrary sites.

When a package lands, move supported behavior into the relevant guide, link the test here, update the next change and revisit its proposed ADR. Leave open questions visible when the evidence falls short.
