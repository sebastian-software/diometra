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

## Check an absolute requirement

A diff can show that 20 links improved while a 21st link still has the same low contrast. To find it, select a field when comparing two recordings. Then read just the entries you need. Both operations work after the browser has closed when you have the exported files.

```sh
diometra contract-diff base.json head.json contrast.ratio
diometra contract-read head.json '{"target":"list-0","keys":["38057"],"fields":["contrast.ratio","contrast.status"]}'
```

The same operations in a running MCP session use the stored IDs.

```json
{"before":1,"after":2,"fields":["contrast.ratio"]}
```

Pass that object to `contract_diff`. Pass the next one to `contract_read`.

```json
{"id":2,"target":"list-0","keys":["38057"],"fields":["contrast.ratio","contrast.status"]}
```

- With 1–16 distinct fields, `changes` covers only those fields. Added and removed keys, context, coverage, duplicate names and hit gaps remain visible. Omit fields on the diff for the original complete comparison.
- Each entry of `summaries` covers a target and field. Each side includes every row, including unchanged entries. Add `measured`, `null`, `missing` and `skipped` to reconcile with coverage. Measured values include zero and false. Missing means the recording has no such field. Null means the recording contains an explicit null. Skipped includes incomplete hit grids. Inspect `visibility.skipped` and `visibility.truncated` for context.
- Numeric min and max use unrounded measurements. Up to six distinct measured values get exact counts. Above six, only numeric extrema get buckets and `completeHistogram` is false. Buckets of up to ten rows list every key. Larger buckets show three examples. Compare the length of examples with count before relying on them. Use a filtered read to retrieve every matching key. A singleton has an empty example key. Select it by target.
- `contract_read` requires fields. Each item includes its target, key (null for a singleton) and values in field order. An unavailable value is marked with `{"unavailable":"missing"}` or `{"unavailable":"skipped"}`. Omit keys or supply an empty array for all rows. Otherwise supply up to 128 distinct keys. Without a target the same key can return several items across groups. Only keys absent from the entire selection appear in `missingKeys`. Unknown targets and ambiguous identities fail. Follow pagination for both tools.
- Supported fields include `tag`, `fontSize`, `geometry` and its x, y, width and height, `attributes.<name>` for supported hooks, `accessibility.{name,role,domRole,ignored}`, `control.{focused,labels,disabled,tabIndex,pressed,expanded}`, `contrast.{ratio,status,foreground,background}` and `visibility.{self,outside,solid,other,unknown,skipped,basis,truncated,fragments}`. Use one path per field, such as `control.disabled`.

## Find rows that meet several conditions

Two lists can each have 80 enabled buttons and 80 buttons with a zero tab index. The entries in those sets can differ. Use `where` with `contract_read` to test the relationship on each element of a stored recording.

```json
{
  "id": 2,
  "fields": ["control.disabled", "control.tabIndex"],
  "where": [
    {"field":"control.disabled","op":"eq","value":false},
    {"field":"control.tabIndex","op":"ne","value":0}
  ]
}
```

The same query runs offline. Omit the MCP ID and use the file as the first argument.

```sh
diometra contract-read head.json '{"fields":["accessibility.name"],"where":[{"field":"contrast.ratio","op":"lt","value":4.5}]}'
```

- Select up to eight conditions. They all apply to the same row. The field used for filtering can differ from the columns returned. Omit `where` or pass an empty list to keep every candidate.
- `eq` and `ne` compare numbers, booleans and exact strings. Ordered comparisons (`lt`, `lte`, `gt`, `gte`) require numbers. Use a typed JSON value. For example, `control.disabled` is boolean and `control.expanded` is an attribute string. Numeric strings are never converted. Use scalar components such as `geometry.width` for comparisons.
- Use `isNull`, `isMissing` or `isSkipped` without a value to locate unavailable measurements. For ordinary comparisons these states are unknown, even with `ne`. A definite false condition excludes the row. Otherwise any unknown condition leaves the result unknown. Only definite matches populate `items`.
- Key and target selection happen first. A key that exists but fails a predicate stays out of `missingKeys`. Check `selection` for the candidate, matched, excluded and unknown counts. The counts apply to the entire selection across pages. Concatenate `fieldCoverage` entries across pages. Each field counts the measured, null, missing and skipped cells before filtering, including fields used only in conditions.
- In `contract_diff`, each comparable target in `coverage` now lists `capturedFields` that have a measured value on every row on both sides. For all other requested fields, `fieldGaps` lists separate counts per build. A target with one empty side has no fully observed fields. With an unscoped diff, the list covers the supported standard fields and the attributes in that target's plan. With a projection it covers the selected fields only. Check issues and counts first. An empty set of matches with unknowns cannot prove compliance.

## Read large lists with a bounded context

Start with a frozen contract ID or file. For an absolute requirement on one build, use a summary of the relevant fields. A diff may include thousands of changes or offscreen samples that are unrelated to the question.

```sh
diometra contract-read head.json '{"mode":"summary","fields":["control.disabled","control.tabIndex","attributes.data-event"]}'
```

The same query through MCP adds `"id":2` to the object. Replace the ID with the one returned by `contract`. In summary mode there are no individual items. The distributions in `summaries` cover only matched rows, per target. The `fieldCoverage` counts still cover all candidates before filtering.

A follow-up can select enabled buttons with either a positive tab index or a legacy event hook.

```json
{
  "id": 2,
  "mode": "brief",
  "fields": ["control.disabled", "control.tabIndex", "attributes.data-event"],
  "where": [{"field":"control.disabled","op":"eq","value":false}],
  "anyOf": [
    {"field":"control.tabIndex","op":"gt","value":0},
    {"field":"attributes.data-event","op":"eq","value":"legacy"}
  ]
}
```

All conditions in `where` must hold, plus at least one in a nonempty `anyOf`. Each list accepts up to eight conditions. A row matching multiple alternatives appears once. A definite match settles the OR group. If none match and any alternative is unknown, the group is unknown. A false required condition excludes the row independently of the group.

Set `maxMatches` between 1 and 2,000 in rows or brief mode to limit the number of records sent to the caller. When the result exceeds that number, `overLimit` is true and `items` is empty. The full counts remain available. Refine the query or raise the limit. No partial prefix is returned. A limit controls row count, not the byte size of individual values. It is independent of MCP pagination.

The default mode is `rows`. Modes `summary` and `brief` echo the fixture, state, build, targets, requested keys and conditions. Brief mode includes a scope per target with selector, key attribute and the number of candidates before predicates. A common tag or accessibility role is present only if all candidates agree. Numeric ranges cover the measured candidates for each requested field. Consult field coverage for missing values. Brief items are tuples in the order `[target, key, values]`. Use `fields` to interpret values. Assemble every page using the original arguments plus offset. Pass the requirement and the complete brief result to a fresh continuation only when they suffice. Retain any relevant prior evidence, including previous build data for preservation checks. The host decides what to send to its model. Diometra cannot remove history already held by an MCP client.

### Check co-occurrence without sending the ID list

For one to three fields, use a joint frequency table. For example, count how many active controls have a negative tab index. Two separate histograms cannot generally establish which rows satisfy both conditions.

```sh
diometra contract-read head.json '{"mode":"joint","fields":["control.disabled","control.tabIndex"]}'
```

Each entry in `summaries` describes one target after the predicates. Each bucket reports the tuple in field order and the number of occurrences. A bucket with `values:[false,-1]` counts the enabled controls with tab index −1. Null, missing and skipped cells remain distinct. The mode accepts the same filters as `summary` and omits individual keys.

When a target has more than 16 distinct tuples, `complete` is false and its buckets are empty. Counts and field coverage still cover the whole query. In that case filter the selection directly. For example, use `isNull` on an attribute with many unique values. If `tag` is requested and the matches contain two to six distinct fully recorded tags, the incomplete table also reports `coverageByTag`. These counts cover matched rows in that target. They tell you how many values were present, null, missing or skipped per tag, without exposing high-cardinality values. They cannot establish equality of measured values. A complete empty table has `complete:true` and zero matches.

### Check a known condition and export all matches

Use `diometra skill contract` for the short guide. If you already know which rows matter, `selection` can skip the initial distribution. For example, count links with a nonzero tab index, then save their identifiers to a file outside the model conversation.

```sh
query='{"fields":["tag","control.tabIndex"],"where":[{"field":"tag","op":"eq","value":"a"},{"field":"control.tabIndex","op":"ne","value":0}]}'
diometra contract-read head.json "$(printf '%s' "$query" | jq -c '.mode="selection"')"
diometra contract-read head.json "$(printf '%s' "$query" | jq -c '.mode="keys"')" > matches.json
```

With MCP, pass the same contract ID and change only `mode`. Follow every `page.nextOffset` as `offset` on the same query. Append each paged array separately. Page totals include metadata entries. Use `selection.matched` to check the number of exported pairs.

- `selection` returns no rows. Each scope includes matched, excluded and unknown counts and up to three deterministic examples each for matches and unknowns. Counts and numeric ranges for the candidate population precede predicate evaluation. Mixed tag or accessibility role counts appear only for two to six distinct, fully observed strings. Missing counts cannot prove uniformity.
- `keys` returns every definite match as `[target,key]` in `items`. A singleton without a key attribute uses null. The same key may belong to different targets. Keep the pair together and retain the original frozen contract for follow-ups. Unknowns stay separate from matches. Both modes reject `maxMatches`.
- A caller can retain a selection by storing the frozen file or session ID and the original query. The server creates no mutable result handles. For a genuinely large result, let the host stream the key pages to a file or another tool. A model need not copy IDs into an answer.

## Interpret the results

- Check `comparable`, `issues` and `coverage` first. The fixture and state labels are supplied by the caller. The browser reports viewport, scroll position, DPR, browser identity, language and media preferences. A context mismatch suppresses the element comparison. Equal labels cannot prove equal data, fonts or timing. Measurements span multiple browser calls. The capture checks context and overflow before and after, without freezing app updates.
- A single target needs one match. A repeated target needs a unique nonempty `by` value on each match. Missing keys, ambiguous matches, empty groups on both sides or different measurement plans make the result incomplete. Other comparable groups can still return evidence. A one-sided match is reported as added or removed from the selection. Check for selector drift before calling it a product regression.
- `changes` lists measured fields by JSON Pointer. `duplicateNames` groups repeated nonempty accessible names within one target. `hitGaps` retains matched controls with zero direct hit samples or any outside samples on either side, even if the field values stayed constant. Match counts and zero overflow alone cannot establish task success. A hit does not demonstrate a working action. A CSS contrast estimate does not describe complex paint. Check unknowns, focus paths and the actual rendered state separately.
- A successful command means that the report was produced. Apply project expectations to its evidence. For example, verify that the login control fits and receives hits at the affected width. Verify that every vote names the right story. The comparison never decides whether a change was intentional.

Plans support 1–32 targets and up to 2,000 matches total, including a single list of 2,000. The separate live inspect tool still caps a batch at 50. Only mounted DOM nodes can be matched. Virtualized rows outside the DOM require separate captures. Selectors can cross open shadow roots with ` >>> `. Request up to 12 explicit attributes per target from `id`, `name`, `type`, `role`, `for`, `form`, `method`, `target`, `required`, `autocomplete`, `aria-controls`, `aria-labelledby`, `aria-describedby` and simple lowercase `data-*` names. Attribute values are taken from the matched element. A null value means the attribute was absent. The native label count does not establish label visibility.

## Reproduce the paired evaluation

With a release build in `target/release` and `CHROME` pointing to Chrome for Testing, run the local checks. The CI job uses no API key.

```sh
python3 -B tools/check_contracts.py
python3 -B tools/contract_cases.py
python3 -B tools/neon_contracts.py --effective-web /path/to/effective-web
```

Adding `--run` to the last command sends the synthetic screenshots, measurements, current Diometra skill and selected Effective Web documents to Gemini. It makes 24 independent evaluations and one follow-up interview, which can incur charges. Use the credentials described in [Neon reviews](neon.md). Save the cases and evaluation directory together. Use a fresh output directory for changed inputs.

The twelve local reductions cover six intended fixes and six misleading changes from four site contexts. Each arm gets identical screenshots and raw contract measurements including keys, attributes, focus and native label counts. The second arm also gets the computed diff. The answer key stays out of all grading requests. Alternate which arm goes first and lock all decisions before the separate interview. Score uncertain responses separately. This isolates the incremental value of the diff given targeted measurements. It does not evaluate autonomous target discovery, production websites or actual edits to upstream code.

## Test dense lists with selective reads

The second experiment scales to 30–100 controls across four local site contexts. Selectors match at most 50 elements each. Stable IDs identify individual entries within each group. Sorting stays within groups. These pages isolate individual behaviors from public reviews. They do not model production routing, search services or authentication.

```sh
python3 -B tools/check_dense.py
python3 -B tools/dense_cases.py
python3 -B tools/neon_dense.py --effective-web /path/to/effective-web
```

The first command exercises Chrome, the independent checks and simulated provider replies in a temporary directory. The second saves the captures in `target/dense-cases`. The third checks the supplied recordings offline. Run the third command with `--run` and the credentials from [Neon reviews](neon.md) for a paid evaluation. Use only locally generated test data. The runner sends the selected skill guides and synthetic measurements to Google. Screenshots are saved locally for inspection and excluded from both model inputs.

The runner sends one requirement per independent conversation. The 20 original pairs cover ten valid and ten defective changes. In cases 21–25 other entries improve while one defective row stays identical as a JSON value across builds. The checks verify that this row is absent from the change list. These cases cover partial hits, missing labels, disabled controls, contrast and Tab eligibility.

Cases 26–30 retain six to ten unchanged errors each in one group. Their keys now fit into a single bucket. Cases 31–35 check two fields together. The paired controls (31/32 and 33/34) have identical individual value distributions but opposite outcomes. The offline checks verify these distributions, unchanged rows, and exact matching IDs against independent checks over the full recordings.

The default experiment compares two presentations of the same input. Both start with summaries for the task fields, except for event, panel and tab preservation tasks where both get the full diff. The `summary` arm omits the explicit coverage metadata and allows reads by field and ID. The `filtered` arm adds coverage and lets the model choose up to three typed comparisons per read. Both arms can make up to two reads of one to three fields. The adapter passes the model's conditions to the Rust CLI and repacks the results by globally unique fixture ID. It uses up to ten IDs per read and per answer. The model receives selection totals for filtered reads. Answer keys and fixture classifications stay out of grading requests.

This measures the joint effect of filter access, field coverage and the associated instructions. It does not test autonomous field selection or MCP pagination. Add `--raw` for complete recordings or `--delta` for full comparisons on every task. Regenerate comparisons when changing CLI versions.

Use `target/dense-filtered/results.json` for decisions, exact ID checks and costs. `feedback.json` records the separate self-interview after scoring. Repeating a completed request reuses a saved answer only when the model and request digest match. Supply a new `--out` directory for a fresh run. The default maximum is 210 grading calls plus one interview before retries. Each optional arm adds up to 105 calls.

- Count a rejected defective case as detected. Report whether all affected IDs matched exactly as a separate outcome. A moved focus or replaced ID has two affected keys. Uncertain decisions are distinct from rejections.
- Sum provider prompt tokens for every turn, including resubmitted context. Report the first request separately. Compare the median of summed API times per case. The API requests run concurrently, so this is not a controlled latency benchmark.
- One pair per task measures this suite. It cannot establish repeated-run consistency, autonomous discovery of targets or performance on an unfiltered site.

## Reproduce the scale experiment

```sh
python3 -B tools/check_scale.py
python3 -B tools/scale_cases.py
python3 -B tools/neon_scale.py --effective-web /path/to/effective-web
```

The first command checks Chrome, CLI and MCP parity and simulated replies in a temporary directory. The second saves captures of 500, 1,000 and 2,000 mounted buttons in `target/scale-cases`. Each size is a single selector on one local synthetic page. Recorded capture times exclude browser startup and exporting the stored record. The last command validates the input offline. Supply `--dense target/dense-cases` to include five earlier head recordings after generating them with `tools/dense_cases.py`.

Adding `--run` sends synthetic evidence and skill text to Gemini and incurs charges. There are 21 tasks. Three tasks also run with examples clipped to three. Each optional dense task runs with both example limits. The maximum is 72 grading calls (102 with dense recordings) plus an interview before retries. Use a new `--out` for fresh responses. The default is `target/scale-neon`.

The model receives the requirement and a Rust summary of preselected fields. It may decide immediately or request one read with its own predicates. When it requests a read, both continuations receive the same complete brief response. One retains the skill guides, initial distribution and prior turn. The other receives the requirement, response and short decision instructions. The two paths share their first call. Compare logical path costs including that call in both, but count the shared request once for actual usage. Direct decisions are shared too. The evaluation tests explicit context reduction, not provider caching. Score the verdict and the exact set of affected IDs, including the expected uncertain decisions for missing estimates. The model never receives the expected answers during grading.


To test recovery separately, repeat the same command with `--run --guard 64` and the same output directory. Original requests are replayed by digest. For each oversized scale read, the runner requests a bounded response, sends the task and counts to the model for one refinement, and asks for a decision only if the new query fits. This adds at most two calls per oversized read. Inspect `guard-64.json` separately. The original paired results and interview remain unchanged.

### Follow up with scope and a row budget

The first comparison omits the scope array to reproduce a minimal continuation. To evaluate the current brief reply against those same first turns, use the directory produced above and the same optional dense input.

```sh
python3 -B tools/neon_scale_context.py --out target/scale-neon
```

Add `--run` for the paid trial. A scoped continuation uses the original question, pre-filter range and target context and the response. When the initial query would return more than 64 rows, it receives only counts and scope. The model gets one retry using a flat list of conditions. Each carries an explicit group that maps to `where` or `anyOf`. The adapter does not invent conditions. A second oversized request remains unresolved. The maximum is two calls per original read plus an interview. Direct decisions remain unchanged. This tests the combined context and retry strategy. It cannot attribute a result to the scope data or schema change in isolation.

## Reproduce the large-selection experiment

Use the same release build and Chrome environment as the scale experiment.

```sh
python3 -B tools/check_bulk.py
python3 -B tools/scale_cases.py
python3 -B tools/bulk_cases.py
python3 -B tools/neon_bulk.py short
python3 -B tools/neon_bulk.py direct
python3 -B tools/neon_bulk.py adaptive
python3 -B tools/neon_bulk.py joint
python3 -B tools/neon_bulk.py availability
```

The first command runs locally in a temporary directory, including paged MCP reads, comparison with the CLI and simulated model decisions. The next two capture synthetic pages. The next four validate recordings without network access. The final command requires a completed joint run. Add `--run` to an evaluation command to send requirements, generated evidence and short instructions to Gemini. Each variant allows up to 87 grading calls and one self-interview before retries. Repeating the command reuses saved replies only when the model and request digest agree. Use a fresh `--out` for independent runs.

All variants use the original 21 scale tasks plus eight tasks with 1,000 links and 1,000 buttons in one shuffled selection. The harness supplies the relevant field names. The model chooses predicates, including the required or alternative group of each condition. The adapter maps these groups to `where` and `anyOf`. All continuations use a fresh context. The harness grades the verdict and the exact sorted IDs against an independent check of raw records. Each fixture has a single target with unique keys.

- `short` starts with distributions and a compact instruction. A model can decide immediately or request a brief read capped at 64 matches.
- `direct` starts with the packaged short query guide, field names and task. The first call must formulate a filter. The follow-up receives a selection with exact counts, coverage and examples.
- `adaptive` starts with distributions. It also lets the model directly export a filtered set when the initial evidence establishes a violation. Otherwise it can request a selection before deciding.
- `joint` starts with the observed value combinations and counts instead of separate distributions. It can select, decide or export in the same way. This control omits the fallback coverage by tag.
- `availability` retains the full joint response including coverage by tag. Run it after `joint` in the same output directory. It only requests fresh decisions where the fallback changed the evidence. It verifies all other request digests against the saved joint calls. Score this as a paired refinement, not as an independent repetition.

After a read, each variant lets the model correct the filter once or choose an export of the exact selected set. The host resolves the export with the CLI outside the model context. It uses uncapped brief rows in the first variant and key pairs in the others. No reference answer is used to select or repair predicates. The separate interview receives scores and traces only after grading. The experiment measures query construction and decisions given fields. It does not measure autonomous MCP tool discovery or traversal of individual pages by the model.

To verify recorded exports on the mixed page through a separate live MCP session, regenerate the same fixture and follow every key page with the original predicates.

```sh
python3 -B tools/check_bulk.py --replay target/bulk-neon/short target/bulk-neon/direct target/bulk-neon/adaptive target/bulk-neon/joint target/bulk-neon/availability
```
