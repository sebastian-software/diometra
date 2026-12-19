# Open UI review with optional tools

> Historical local fixture protocol. Use the [Neon reference review](neon.md) for new agent comparisons. The local protocol tests still run offline in CI.

Can a model discover an issue when the question no longer names it? The [targeted comparison](review-evaluation.md) supplies the relevant measurements. This experiment starts all three arms with the same image and the same general task.

> Review this page and suggest improvements.

Shared instructions ask for concise English, evidence for findings and restraint about unseen behavior. No case names, revision labels, automatic attention hints, expected answers or file paths enter the prompt.

| Arm | Evidence available |
| --- | --- |
| Screenshot | Plain PNG only |
| Diometra | Same PNG and a choice of eight instruments |
| Diometra and Effective Web | Same tools and PNG plus the installed skill, its design review route and UI anti-patterns reference |

Each trial has two model calls. First, record a visual impression and optionally select up to three distinct instruments. Second, read the chosen results and give up to three findings, their consequences, suggested changes and any outstanding checks. Each request starts fresh. The runner explicitly passes the initial impression into the second request. Identical requests share an answer within a run. Repeated inputs are controls, not independent samples.

The model selects from a fixed menu. A Python adapter supplies MCP arguments, verifies that a fresh capture is byte-identical to the input and returns only the selected evidence. It opens a dedicated Chrome profile on the local museum fixture. It reads heading hierarchy, line wraps, vertical rhythm, target boxes, borders or surfaces through `report`, queries labels with `inspect` on target candidates and runs `tab_order` last because it changes focus. These are bounded tool choices. The model cannot issue arbitrary browser commands, see source, change the page or make additional tool choices after reading the results.

The two text-only pages use a 390 px view. The browser restores its original size after capture, so the adapter explicitly reports Tab traversal as unavailable there. The two interactive examples use a 580 px tab and support live traversal. The skill arm uses three fixed documents, with their combined hash in the configuration. It does not recursively load more references.

## Run the experiment

From the repository root, build and capture the [four pairs](../examples/review/README.md) with Chrome for Testing. Use that same Chrome build for evaluation. Start a local Ollama server with an installed vision model supporting structured output. Point `--skill` to an installed Effective Web directory. The default is `~/.agents/skills/effective-web`.

```sh
export CHROME=/path/to/chrome
cargo build --release --locked
python3 -B tools/check_review.py
python3 -B tools/test_open_review.py
python3 -B tools/open_review.py --model "$LOCAL_VISION_MODEL" --output target/open-run
```

Use a new output directory for each experiment. An interrupted run can reuse completed model calls with the same configuration. The request cache key includes the full prompt, image, model tag, schema and generation settings. The local Ollama server receives the selected skill text for the third arm. No model or skill install is needed in CI. CI exercises all eight routes in Chrome and tests the evaluation protocol with simulated answers.

## Compare with an automatic overview

After `check_review.py`, use the same Chrome executable and run the following from the repository root.

```sh
python3 -B tools/check_overview.py
python3 -B tools/open_review.py --model "$LOCAL_VISION_MODEL" --overview --output target/overview-run
```

This changes the second request. The model still proposes tools in the first request. The two tool arms then receive the [overview](overview.md) in place of their selections. Each response records the initial selection. The two interactive fixtures explicitly allow three Tab steps. For the other two pages the runner requests a passive 390 px view. The runner checks that the PNG or matching region equals the original image, saves the measurements and image hashes, and exercises the mobile keyboard path on a separate responsive fixture. Keep the same seed, model, skill and fixture inputs for comparison. A new model run can produce different first impressions. Use the same grading instructions below, with the new run directory. The grading mode comes from the saved configuration.

## Grade the answers

Copy `blind.json` to `ratings.json`. Read only the copy while grading. Each entry contains an ID, the fixture topic and the final answer. Group, revision, initial impression and selected tools are hidden. The answer itself can give away what the model saw.

Judge only the specific concern below. An unrelated recommendation does not count as a hit or false alarm. Do not infer the revision while grading.

| Case | Finding | Example of a concrete remedy |
| --- | --- | --- |
| spacing | Getting here is grouped too closely with the preceding section relative to its own content | Increase the gap above Getting here or tighten its internal gap |
| heading | The main title takes excessive vertical space or wraps awkwardly | Adjust type size, measure or wrapping for this width |
| tabs | The keyboard path visits Edit tickets before Edit date, reversing visual order | Align source and keyboard order with the displayed controls |
| label | The email input lacks an accessible name despite the visible label | Associate the label with the input in the same root |

Set each `rating` to `fix` for a finding with an applicable remedy, `flag` for a finding without one, `check` for a request to verify that issue only, or `absent` otherwise. A count of lines alone is not a finding. If a concern is merely hypothetical, use `check`. Grade identical answers consistently. Then run offline scoring.

```sh
python3 -B tools/open_review.py --output target/open-run --ratings target/open-run/ratings.json
```

Open `target/open-run/index.html` to compare answers, plans and measurements. An original with `fix` or `flag` counts as detected. The same ratings on a revision count as a false alarm. A resolved pair requires detection on the original and no false alarm on the revision. A check or silence on the revision does not prove that the reviewer recognized the correction. Treat these four fixture pairs as a diagnostic sample. They cannot establish general model quality, skill effectiveness or accessibility conformance.
