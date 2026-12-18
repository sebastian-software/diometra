# Four UI reviews in Chrome

Open any of the four HTML files locally. Append `?fixed` to its URL and reload to see the revision. The museum and its booking pages are fictional. All assets are local.

| Page | What to check | Original → revised |
| --- | --- | --- |
| [Visiting information](spacing.html) | Compare the gap before Getting here with the gap below it. | 4 → 40 CSS px between sections. The inner gap stays at 16 px. |
| [Tickets](heading.html) | Compare the same title at 390 and 960 CSS px. | Four → two lines at 390 px. The desktop image stays identical. |
| [Your visit](tabs.html) | Press Tab three times, starting from a fresh page. | Edit tickets → Edit date → Continue becomes Edit date → Edit tickets → Continue. |
| [Ticket delivery](label.html) | Inspect the text field in the open shadow root. | Chrome exposes an empty name → Email after the label gets a matching `for`. |

## Reproduce the report

Run from the repository root with stable Rust, Python 3.9+ and Chrome for Testing. CI uses macOS with Arial. Font substitution on another OS can affect line counts.

```sh
cargo build --release --locked
CHROME=/path/to/chrome python3 -B tools/check_review.py
```

Open `target/review-cases/index.html`. The Inspector workflow runs the same check on pull requests and pushes to main. Download and extract `mcp-review-cases` within seven days. The artifact includes the report, screenshots, context crops, paths and measurement JSON. On failure it contains whatever the test saved before the failed assertion.

Each variant starts with an isolated Chrome profile and a fresh stdio MCP session. The test drives Diometra directly. It needs no agent-browser installation, model or external website.

- **Spacing and wrapping.** Use `views` to capture both widths. Query `report` for facts and `attention` for a possible review location. Check the crop against the reported subject. Pass a point inside the subject to `locate` and compare the stored `inspect` geometry with the report. The optional hint must disappear after the revision.
- **Tab order.** Take a plain screenshot before pressing any keys. Then call `tab_order` with three steps, annotations and attention enabled. The numbered images show the actual path. The original has a visual backtrack on step two. Both paths cover only three stops.
- **Labels.** Start with a screenshot and locate the input. Request `labels:attention` and `accessibility` with `source: "live"` on the same viewport. A label next to a field can look correct while the field has no accessible name.

For a separate [local vision model comparison](../../docs/review-evaluation.md), use the same captures with and without the MCP measurements.

The test compares plain PNGs within the same run for the two keyboard cases and the desktop title. The expected gaps, type sizes and paths describe these fixtures only. The suite checks which evidence reaches an agent. It does not evaluate the agent’s recommendations or certify accessibility.
