# Compare two builds

Use a contract when a reload, component replacement or new build invalidates node identities. Pick a stable logical key for each element that matters to the task. For repeated elements add a stable attribute such as a public story ID. Sorting, visual similarity, CSS position and accessible names are unreliable identities.

## Capture each version

Load each build in a controlled browser. Match the route, fixture data, UI state, fonts, theme and viewport. Drive any required actions in the project's test harness and wait for the UI to settle. Diometra observes the current document without navigating, clicking, changing styles or replaying input.

For example, save this as `base-plan.json` and create a second plan named `head-plan.json` with the new build identifier. Update selectors if markup changed, keeping each logical key tied to the same intended control.

```json
{
  "fixture": "news-seed-14",
  "state": "signed-out",
  "build": "base",
  "targets": [
    {"key": "login", "selector": "header a.login"},
    {"key": "vote", "selector": "a.vote", "by": "data-story-id"},
    {"key": "query", "selector": "form input[type=search]", "attributes": ["name", "type"]}
  ]
}
```

With two existing agent-browser sessions, capture and compare using the CLI.

```sh
diometra contract base base-plan.json > base.json
diometra contract head head-plan.json > head.json
diometra contract-diff base.json head.json
```

Use `-` as the session for a test browser supplied via `DIOMETRA_CDP` and optional `DIOMETRA_TARGET`. The diff runs offline. Repeat one pair for each meaningful viewport or interaction state. The exported `diometra.contract/1` has the plan, environment, document overflow and a list of groups in plan order. Each group contains its measured matches. Keep the raw exports for later checks. HTML, scripts, screenshots and user-entered field values are not copied as part of the probe. Accessible names and requested attributes can contain sensitive text. Use synthetic data and only public hooks.

In the full MCP catalog, call `contract` with the same plan object. Keep the returned `contractId`. After the harness loads the next build in that same attached tab, capture again. Call `contract_diff {"before":1,"after":2}` with the actual IDs. Use `read` with the contract ID for measurements, and `release` when done. Both reads and comparisons page large results. Repeat with the same arguments plus `offset` from `page.nextOffset`, concatenating each array independently. A large individual row can set `page.oversize`. Use `read {"id":1,"full":true}` for a complete offline export. A partial page cannot be used as a CLI snapshot. Use the CLI for separate processes.

## Interpret the results

- Check `comparable`, `issues` and `coverage` first. The fixture and state labels are supplied by the caller. The browser reports viewport, scroll position, DPR, browser identity, language and media preferences. A context mismatch suppresses the element comparison. Equal labels cannot prove equal data, fonts or timing. Measurements span multiple browser calls. The capture checks context and overflow before and after, without freezing app updates.
- A single target needs one match. A repeated target needs a unique nonempty `by` value on each match. Missing keys, ambiguous matches, empty groups on both sides or different measurement plans make the result incomplete. Other comparable groups can still return evidence. A one-sided match is reported as added or removed from the selection. Check for selector drift before calling it a product regression.
- `changes` lists measured fields by JSON Pointer. `duplicateNames` groups repeated nonempty accessible names within one target. `hitGaps` retains matched controls with zero direct hit samples or any outside samples on either side, even if the field values stayed constant. Match counts and zero overflow alone cannot establish task success. A hit does not demonstrate a working action. A CSS contrast estimate does not describe complex paint. Check unknowns, focus paths and the actual rendered state separately.
- A successful command means that the report was produced. Apply project expectations to its evidence. For example, verify that the login control fits and receives hits at the affected width. Verify that every vote names the right story. The comparison never decides whether a change was intentional.

Plans support 1–32 targets, up to 50 matches per target and 128 total. Selectors can cross open shadow roots with ` >>> `. Request up to 12 explicit attributes per target from `id`, `name`, `type`, `role`, `for`, `form`, `method`, `target`, `required`, `autocomplete`, `aria-controls`, `aria-labelledby`, `aria-describedby` and simple lowercase `data-*` names. Attribute values are taken from the matched element. A null value means the attribute was absent. The native label count does not establish label visibility.

## Reproduce the paired evaluation

With a release build in `target/release` and `CHROME` pointing to Chrome for Testing, run the local checks. The CI job uses no API key.

```sh
python3 -B tools/check_contracts.py
python3 -B tools/contract_cases.py
python3 -B tools/neon_contracts.py --effective-web /path/to/effective-web
```

Adding `--run` to the last command sends the synthetic screenshots, measurements, current Diometra skill and selected Effective Web documents to Gemini. It makes 24 independent evaluations and one follow-up interview, which can incur charges. Use the credentials described in [Neon reviews](neon.md). Save the cases and evaluation directory together. Use a fresh output directory for changed inputs.

The twelve local reductions cover six intended fixes and six misleading changes from four site contexts. Each arm gets identical screenshots and raw contract measurements including keys, attributes, focus and native label counts. The second arm also gets the computed diff. The answer key stays out of all grading requests. Alternate which arm goes first and lock all decisions before the separate interview. Score uncertain responses separately. This isolates the incremental value of the diff given targeted measurements. It does not evaluate autonomous target discovery, production websites or actual edits to upstream code.
