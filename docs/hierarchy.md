# Compare the headings people see with the roles Chrome exposes

Open [the settings example](../examples/hierarchy.html) locally and switch between Original HTML and Revised HTML. The example changes real tags and shows them underneath the cards. It runs without a browser extension, a network connection or Diometra. The measurements below come from a separate run against Chrome.

![Profile, Billing and Security are styled alike in three settings cards.](hierarchy.png)

## Replay the example

From a checkout with stable Rust, run the following. After the build, replay needs no browser.

```sh
cargo build --release --locked
target/release/diometra report examples/hierarchy.json hierarchy outline
target/release/diometra report examples/hierarchy.json hierarchy pairs
target/release/diometra attention examples/hierarchy.json hierarchy
```

| Selector | Browser role | Level | What the reviewer learns |
| --- | --- | --- | --- |
| `#profile` | heading | 2 | First title in a group of similar cards |
| `#billing` | heading | 3 | Heading navigation places this title a level deeper |
| `#security` | paragraph | — | Heading navigation omits this title |

In this example the three settings have equal standing. When the test changes the last two elements to `h2`, the two differences disappear. The desktop image of the cards stays byte-for-byte identical. The [test](../tools/check_hierarchy.py) also checks the original at a narrow width, the paired crops and replay after mutation.

## Capture another group

Use a dedicated agent-browser session named demo. Choose a single common container that includes the sibling articles. A scope containing just one article cannot show the pair.

```sh
diometra measure demo '#settings' --hierarchy > settings.json
diometra report settings.json hierarchy outline 0 25
diometra views demo 1024x920 390x844 --full-page --scope=#settings --hierarchy > widths.json
diometra attention widths.json hierarchy
```

With MCP, request `measure {"scope":"#settings","hierarchy":true}` or use the following sequence for images. Substitute the IDs returned for the same view.

```text
views     {"sizes":[[1024,920],[390,844]],"scope":"#settings","hierarchy":true,"fullPage":true}
report    {"measurementId":1,"instrument":"hierarchy","group":"outline","limit":25}
attention {"measurementId":1,"shotId":2,"topics":["hierarchy"]}
```

Pass each non-null crop argument to `crop`. The crop includes both titles when their bounds fit the recorded image. A fresh `inspect` can check one role and level in the live page. Check that the viewport and content still match first.

## Read the evidence

- `outline` is a compact list of candidate titles, including non-headings used in comparisons. `all` adds full evidence. `pairs` lists comparisons with a peer. Page through the results if `total` exceeds the returned item count.
- `sameLevel`, `levelDifference` and `roleDifference` describe the captured accessibility nodes. `reference` identifies an anchor, `unpaired` lacks a comparable local peer and `unknown` lacks sufficient browser semantics. A missing capture is a separate error.
- `owner` identifies the enclosing group. `title.labels` lists ancestor elements explicitly referencing the title by `aria-labelledby`. If a level 2 heading names a whole section while a level 3 heading names only its article, that can explain the difference. Keep the final decision with the reviewer.
- `title.type` records computed font family, size, weight, style and line height. `sizeRatio` compares font size to the measured parent. Letter spacing is reported separately. Insets are left and top offsets from the group in CSS pixels. A shared font stack cannot establish identical rendered glyphs.

## Method and limits

The [probe](../cli/src/browser/hierarchy.js) considers in-flow native and explicit ARIA headings and selected `p`, `div` and `span` elements with direct letter text and a matching heading style. It follows the existing composed traversal through open roots and slots. It exports no heading strings or accessible names. Selectors can still contain private identifiers.

The [Rust comparison](../core/src/hierarchy.rs) prefers a heading explicitly naming its group, otherwise the first authored heading. It compares groups of the same kind under one measured parent using equal typography and a provisional two CSS pixel tolerance on each inset. Headings compare to the preceding matching anchor. A plain title needs a matching sibling heading and no authored heading in its own group. These rules can miss headings with different typography, complex inline content or extra wrappers. Repeated positions alone cannot establish equal importance.

Capture is opt-in. A nonempty batch with N candidates issues N partial AX requests through the same CDP connection, plus five calls for acquisition, data, handles, verification and release. A plain measurement uses one evaluation. Limit the scope to at most 128 candidates. The adapter rechecks identity and layout after reading roles. This check cannot guarantee an atomic snapshot. Reacquire on changes. Existing measurements keep their original capabilities. Records with `hierarchyVersion:1` use `reading/2` for optional hints.

To verify locally, run `python3 -B tools/check_hierarchy.py` after a release build with agent-browser and Chrome installed. Pass `--record` only to refresh the checked-in JSON and card PNG together.
