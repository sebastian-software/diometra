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

The model receives “Review this page.” with a fixed session policy and the repository skill. The full catalog excludes the local comment channel. The nine-tool profile enables responsive and keyboard checks. Both allow viewport changes and keyboard focus traversal in a disposable tab. The default budget allows 20 tool calls over 12 tool rounds, followed by a final answer. Each response can deliver 6,800 characters of text and eight megapixels per PNG. The runner requests temperature zero and seed 42. A mismatched provider model version stops the trial.

## Read the evidence

Each trial saves `run.json`, the catalog, raw tool responses and PNGs. Check the returned version on every turn, image hashes, omitted images, truncated responses and errors. Check whether both widths and real keyboard steps reached the agent. Count successful `sameNode` comparisons separately from attempts. Verify each claim against the images and actual tool arguments. In particular, check nested title sizes, overlay evidence and whether the agent distinguishes an offscreen measurement from a visual observation.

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
