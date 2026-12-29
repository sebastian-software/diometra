# Reference reviews with Gemini 4 Neon

Gemini 4 Neon is the reference for agent-facing changes. Evaluate additional models only after they demonstrate at least comparable visual reasoning, tool selection and grounding on the same tasks. Keep cheaper model pilots as historical context. Diometra itself runs without a model.

## Reproduce the live review

The runner uses fresh Chrome profiles and a separate stdio MCP process for each trial. It sends the skill, tool descriptions, rendered public content, images and measurements to Google. This can incur API charges. Use an environment variable or a file outside the repository containing a line of the form `GEMINI_API_KEY=...`. Keep output under `target/`. CI runs the synthetic Chrome cases without a model or API credentials.

```sh
export CHROME=/path/to/chrome
export GEMINI_ENV_FILE=/path/to/local.env
cargo build --release --locked
python3 -B tools/neon_review.py --output target/neon-20
```

By default this runs both catalogs on Hacker News, the GOV.UK passport search, Wikipedia’s Web accessibility article and Python’s argparse reference. For one trial use `wiki-review` or `wiki-full` as a positional argument. The other site names are `news`, `gov` and `docs`. Use a fresh output directory for comparisons. To isolate the budget on the same build and skill, repeat with `--calls 10 --rounds 8 --output target/neon-10`.

The model receives “Review this page.” with a fixed session policy and the repository skill. The full catalog excludes the local comment channel. The twelve-tool profile enables responsive and keyboard checks. Both allow viewport changes and keyboard focus traversal in a disposable tab. The default budget allows 20 tool calls over 12 tool rounds, followed by a final answer. Each response can deliver 6,800 characters of text and eight megapixels per PNG. The runner requests temperature zero and seed 42. A mismatched provider model version stops the trial.

The runner provisions a second Chrome profile for keyboard traversal in both catalogs. Compare `isolatedPaths` and `changedSamples` with the review's restoration evidence. The offline summary counts fully delivered grouped reports, multi-point queries, indexed boundary pairs and unindexed full-page images. A cut-off reply contributes to truncation counts only.

For a separate local trial run `python3 -B tools/neon_review.py --components --output target/components`. This authorizes Neon to exercise four known controls in [the fixture](../examples/components.html), including up to three Tab steps in the dialog. Only the interactive catalog is available. The fixture trial has its own prompt and is excluded from paired public-page metrics and interviews. CI uses `tools/check_isolation.py` without model access.

## Ask Neon about the workflow

Each completed pair triggers one separate, tool-free interview. This adds four Google requests to a full run. Each interview replays both catalogs and their visible tool outputs, PNGs, skill, policy and final answers. The order alternates by site. The replay checks model versions, skill and image hashes and matching trial settings. It never requests more browser actions. Check `feedback/<site>.json` for the prompt, version, order, usage and answer. Treat suggestions as hypotheses and verify cited call numbers. Exclude the interview from tool and timing comparisons.

A single trial waits for its counterpart. To retry an incomplete interview from a trusted local run without reopening the browser, use `python3 -B tools/neon_review.py --feedback-only --output target/neon-20 wiki-review`. Existing completed interviews are skipped. The offline protocol tests use `python3 -B tools/test_neon_feedback.py` with synthetic logs and a simulated response.

## Read the evidence

Each trial saves `run.json`, the catalog, raw tool responses and PNGs. Check the returned version on every turn, image hashes, omitted images, truncated responses and errors. Check whether both widths and real keyboard steps reached the agent. Count successful `sameNode` comparisons separately from attempts. Verify each claim against the images and actual tool arguments. In particular, check nested title sizes, overlay evidence and whether the agent distinguishes an offscreen measurement from a visual observation.

To compare completed directories offline, run `python3 -B tools/neon_summary.py target/baseline target/round1 target/round2`. Each directory needs both catalogs and interviews for the same sites. The script checks model, skill and image hashes, task, policy, seed and tool budget. It counts distinct confirmed ref pairs per trial, including paged batch replies. Missing or truncated tool responses earn no JSON evidence. `atLimit` counts trials that reached the call limit. A release call is counted separately from the records it freed. No new browser sessions or API calls are needed.

A live trial is a smoke test. Content, timings and model responses vary. Reviewing four pages once cannot establish a model ranking or isolate the impact of simultaneous changes to the skill, server and budget.

## First field comparison

Each column covers the same four URLs. The earlier run used the previous server and skill with 10 calls and 8 rounds. The next run used the new probes, automatic paging and 20 calls in 12 rounds. The live pages could also change. This comparison cannot attribute gains to the budget alone.

| Observation | Full 10 | Profile 10 | Full 20 | Profile 20 |
| --- | ---: | ---: | ---: | ---: |
| Both viewport images plus Tab steps | 4 | 3 | 4 | 4 |
| At least one successful same-node comparison | 2 | 2 | 4 | 4 |
| Tool calls | 40 | 40 | 80 | 78 |
| Tool errors | 1 | 2 | 0 | 2 |
| Text responses cut by the client | 2 | 9 | 0 | 2 |

On GOV.UK a 32 px heading contained a label that changed from 48 to 32 px. On Wikipedia a donation callout received all nine hits over the mobile title. Both Wikipedia captures that needed a second attempt settled. The two remaining truncations followed explicit unpaged requests. Both tool errors involved accessibility in a batch inspection. After clarifying the skill and surfacing foreign hits with uncertain opacity on headings, a separate Wikipedia profile trial completed in 18 calls without either problem. It is excluded from the table.

## Linked evidence and batch inspection

We repeated all eight reviews at the same 20-call budget after adding fragment geometry, direct row lookups, keyboard refs and inspection batches. The same four URLs were opened in fresh profiles. Both the server and skill changed.

| Observation | Previous full | Previous profile | New full | New profile |
| --- | ---: | ---: | ---: | ---: |
| Both viewport images plus Tab steps | 4 | 4 | 4 | 4 |
| Successful explicit same-node comparison | 4 | 4 | 3 | 4 |
| Tool calls | 80 | 78 | 80 | 73 |
| Tool errors | 0 | 2 | 0 | 0 |
| Text responses cut by the client | 0 | 2 | 0 | 0 |
| Runs with a reference batch | 0 | 0 | 3 | 4 |
| Runs with a selector batch including accessibility | 0 | 0 | 2 | 4 |
| Runs with a direct report row | 0 | 0 | 2 | 3 |

In the full Wikipedia run, the responsive heading summary supplied the same-node match without an explicit compare call. In both runs the title had hit samples, but its blocker lacked frozen visibility and text runs. Missing fields are separate from transport failures. Both Hacker News runs returned browser names for all 30 upvote links in one call each. On GOV.UK, the profile retrieved the mobile footer hint's row on call 4, previously call 14. These examples show different evidence coverage. Individual call numbers also depend on the order in which the agent investigates issues.

## Breakpoint and component trial

The four paired reviews used the same 20-call budget. The focused profile requested three boundary pairs (Hacker News at 751, GOV.UK at 641 and Python at 1024). The full catalog requested one (Python at 1024). The eight trials completed 146 calls with no tool errors or client truncations. The summary now checks both image widths and counts component queries separately from successful same-node observations.

On Hacker News, Neon located the table and the login link at 750 px, then compared both refs against the 751 px shot. The table grew from 750 to 796 CSS px and moved 8 px right. The login link disappeared from the viewport. This prompted adding root horizontal overflow to subsequent captures. That field was verified separately. The trials did not authorize opening real controls. A controlled browser fixture exercises the state transition and distinguishes replaced triggers.

## Isolated keyboard and batch trials

The same four URLs ran in both catalogs with 20 calls and 12 tool rounds. The first isolated run exceeded the client text limit on Wikipedia and Python. Neon also requested a batch of label comparisons that the server rejected. A second run used shorter summaries and live label batches.

| Eight reviews per run | Calls | Tool errors | Cut-off replies | Boundary pairs |
| --- | ---: | ---: | ---: | ---: |
| Previous breakpoint run | 146 | 0 | 0 | 4 |
| First isolation run | 141 | 1 | 2 | 5 |
| After compacting results | 132 | 0 | 0 | 7 |

All eight reviews in the last run used the separate keyboard target and both viewports. Neon requested eight multi-group reports and five multi-point lookups. The Wikipedia desktop sample changed after resizing. A subsequent direct Chrome check with the new AX reason field found that the banner controls declared a tab role while Chrome ignored them under an aria-hidden ancestor.

These are observations from individual runs on changing pages. Browser versions, skill text and available tools also changed. The numbers describe tool usage and coverage. They do not measure review quality or isolate the effect of a single change.

## Pattern and boundary trial

We repeated the same four URLs in both catalogs, keeping the 20-call and 12-round budgets. Neon requested the suggested pair in all eight reviews. In the previous run four of seven pairs matched the suggestion. Overall usage rose from 132 calls to 136, with no tool errors or cut-off replies in either run.

| Site | Suggested widths | What the agent checked |
| --- | --- | --- |
| Hacker News | 750 and 751 | Both runs found 53 px of horizontal overflow at 751 px. Both earlier reviews already found this transition independently. |
| GOV.UK passport search | 640 and 641 | Both runs went directly to the new suggestion. Previously both tried 319 and 320 first and only one continued to 641. |
| Python argparse | 1023 and 1024 | Both runs also used live inspection at the recorded viewport. |
| Wikipedia Web accessibility | 1119 and 1120 | Both runs captured the pair. Neither earlier review took a boundary pair. |

Each Hacker News review requested the patterns group once instead of paging the unnamed controls twice. The sample contained 30 links with a vote-arrow child, a logo link and a search field. The latter was last in AX order. The short catalog exposed a changed desktop sample again on Wikipedia. Replaying a viewport cannot reconstruct an earlier DOM.

The offline summary counts successfully delivered pairs that match a previously offered capture for that measurement, pattern group requests, verified live viewport reads and examples with missed-point relations. These counters describe evidence delivered to the agent. Inspect its final answer separately.

## Recurring components, sibling styles and horizontal overflow

We repeated the four public pages with both catalogs, the same general prompt and the 20-call budget. All eight reviews checked the suggested boundary. They used 139 calls in total, up from 136. One Wikipedia inspection mixed references from two shots and was rejected. Three reviews reached the call limit.

| Page | Families at 1280 / 390 | Unusual CSS values at 1280 / 390 | Evidence requested by Neon |
| --- | --- | --- | --- |
| Hacker News | 7 / 7 | 0 / 0 | Both boundary captures supplied the source of the 796 px minimum width at 751 px. |
| GOV.UK passport search | 14 / 13 | 3 / 3 | Both reviews checked the component inventory and differences. Both distinguished the cookie link from ten search result links. |
| Python argparse | 39 / 38 | 22 / 22 | Both reviews queried component differences. A separate visual check showed a warning with a different background from six other callouts. |
| Wikipedia Web accessibility | 57 / 34 | 7 / 11 | Both reviews requested component and sibling comparisons. The sibling scan returned four desktop and three mobile property differences in the direct checks. |

The table uses separate paired browser checks for the counts. Live content and CSS can change. One property on one element contributes one difference. The GOV.UK cookie link alone accounted for all three differences. Assessing purpose still requires context. The controlled Chrome test in `tools/check_isolation.py` places one exception among 24 cards under two parents and checks the heading, responsive padding, comparison target and offscreen image.

`componentFamilyReports`, `componentOutlierReports` and `styleOutlierReports` count delivered groups. `componentEvidenceFollowUps` counts later inspect, compare or crop calls referencing a previously returned exception or peer. References may also have been available elsewhere. `overflowEdgeMatches` and `overflowWithDeclarations` count delivered views with a matching edge and the subset including CSS source declarations. Delivery alone does not establish that the agent used the evidence in its conclusion.

## Follow-up checks from the paired reviews

The summary counts direct live measurement row inspections (`liveRowReads`), delivered differences with two nonempty names (`namedComponentDifferences`) and reference batches of 2–10 items. `smallInspectionsComplete` counts batches that delivered every ref on the first attempt. `smallInspectionsCompact` is the subset with summarized fields. `smallInspectionsPaged` counts replies requiring another read to reach all refs. Each counter excludes errors and responses cut off by the client.

We replayed the four previously paged inspections whose complete results could be reconstructed from saved tool replies. All four now fit in one response. The five-control Python label inspection retained all fields. The six-element Python inspection summarized line fragments. The two seven-element Wikipedia queries summarized typography, one also summarized text runs. Other paged queries lacked at least one original row and were excluded. These checks test serialization on recorded evidence. They cannot establish how a model would respond to the new format.

In a separate fresh Chrome check, the GOV.UK differences included both “View cookies” and “Renew or replace your adult passport”. On Hacker News the direct live row query and the crop followed by inspection returned identical label evidence for the offscreen search field. The controlled Chrome tests cover replacement of a shadow input, releasing either part of a paired view, and replaying the complete stored inspection.

## Responsive comparisons and focus handoffs, December 28, 2026

We gave Gemini 4 Neon and GPT-6.2 Sol the full catalog, the skill and the task “Review this page.” Each model reviewed Hacker News, the GOV.UK passport search, Wikipedia’s Web accessibility article and Python’s argparse docs in fresh Chrome profiles. The tool budget was 20 calls per review. Each round had eight reviews. Live page content and the models’ choices varied.

| Observation | Previous round | With visual comparisons |
| --- | ---: | ---: |
| Tool calls | 129 | 112 |
| Tool errors | 5 | 0 |
| Boundary calls | 8 | 8 |
| Tab paths at 390 px with confirmed restoration | 2 | 6 |
| Tab paths ending as unstable | 2 | 0 |
| Same-node pairs returned by numeric comparisons | 26 | 0 |

Neither model requested an aligned strip during these eight reviews. The reduction in calls coincided with less direct comparison work. Both models independently suggested the GOV.UK cookie banner in their follow-up interviews. A separate probe of that region measured 389 px height at 640 px width and 444 px height at 641 px width. Both buttons moved onto one line while the text column narrowed. A useful next experiment is to offer a targeted crop alongside the boundary result and check whether it changes the finding.

On Wikipedia, Neon followed a replacement in the search form after step four. At step six, the focus ring was on Donate while suggestions still covered the article title. On Python, Sol’s first mobile path included twelve offscreen targets. Neon resized a previously traversed desktop tab and began its mobile path on a link in the article. Treat step zero as part of the evidence. A narrower viewport alone does not reproduce the entry path.
