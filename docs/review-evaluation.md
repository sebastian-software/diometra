# What do browser measurements add to a screenshot?

> Historical local fixture protocol. Use the [Neon reference review](neon.md) for new agent comparisons. The local protocol tests still run offline in CI.

A screenshot can show that “Email” sits above a field. Chrome can tell you whether it exposes “Email” as the field’s accessible name. This experiment asks the same local vision model the same question about each image with two different sets of evidence.

The [open review experiment](open-review.md) removes the targeted questions and lets the model choose which instruments to use. It adds a third arm with Effective Web guidance.

## Run locally

Start with the [four paired example reviews](../examples/review/README.md). Generate the captures or extract the contents of the CI artifact `mcp-review-cases` into `target/review-cases/`. Keep the original PNG and JSON files together.

Run from the repository root with Python 3.9+ and a local Ollama server on 127.0.0.1:11434. Choose an installed vision model with structured output support. The runner sends the synthetic images to that local server only. It rejects cloud tags and remote model entries. It never installs models.

```sh
python3 -B tools/test_eval_review.py
python3 -B tools/eval_review.py --model "$LOCAL_VISION_MODEL" --output target/review-pilot
```

Choose a new output directory for each run. Open `index.html` there to compare the answers side by side. The report embeds the images. `responses.json` records the model digest, Ollama version, seed, schema, prompts, image hashes and raw answers. `scores.json` holds the counts.

Regenerate the report offline from the same captures and responses with the following command.

```sh
python3 -B tools/eval_review.py --replay --output target/review-pilot
```

Use `--cases DIRECTORY` to select an archived capture set. Replay checks input hashes, prompts, schema, answer structure, duplicate inputs and completeness. GitHub Actions exercises the evaluator with simulated responses against fresh Chrome data. Actual model inference is a separate local experiment. Model verdicts never gate releases.

## What the comparison measures

Each of four questions covers one specific review task. Both the original and the revision go through each arm. A fresh single-message request contains a screenshot and the question. The second arm adds measurements from recorded MCP calls.

| Question | Extra evidence |
| --- | --- |
| Which paragraph does the heading belong to visually? | Gap to the preceding section and gap to the following paragraph |
| Is the mobile title easy to scan? | Font size, available width, measured lines, line widths and explicit breaks |
| Does Tab follow visual order? | Names and bounding boxes in the order reached by three Tab presses |
| Does the field have an accessible name matching its label? | Chrome role, ignored state, accessible name, target and associated label texts |

The model receives no revision labels, filenames, attention hints, verdicts or annotated paths. The 16 trials use a seeded shuffle, temperature zero and no conversation history. The plain screenshots for Tab order and field labels are identical across revisions. Identical inputs share a response, leaving 14 model calls. The seed controls order and sampling settings. Model implementations can still vary.

A detection is an `issue` verdict on the original. A false alarm is an `issue` on a revision. A resolved pair requires `issue` on the original and `clear` on the revision. An `unknown` is an abstention and can be the best answer available from pixels. The reference outcomes describe the intent of these fixtures. A four-line title may be appropriate in another design.

Review the free text separately. Does the observation match the evidence? Would the change address the cause and preserve the intended layout? Does an uncertain answer specify what to check? A correct verdict can still come with a weak suggestion.

## First local run

Using the four cases from `a0ec5b7`, inkling-2-mini (digest prefix `4645c417ab0f`), Ollama 0.40.23 and seed 42 gave the following results.

| Evidence | Originals flagged | Revisions cleared | False alarms | Abstentions | Resolved pairs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Screenshot | 0/4 | 2/4 | 0/4 | 4/8 | 0/4 |
| Screenshot and measurements | 3/4 | 4/4 | 0/4 | 0/8 | 3/4 |

With the two gaps available, the model recommended more space above “Getting here”. It proposed associating the label with the input and gave the correct left-to-right Tab sequence. Its keyboard suggestion left the implementation open. In this example, moving the date control first in the DOM preserves the layout. With pixels alone, the model appropriately requested a keyboard check and an accessible name check.

Both arms counted four lines in the original heading and judged it readable. Only the screenshot-only answer floated reducing the size as an optional change. The verdict counts miss that nuance.

This pilot tests one model answering four targeted questions with preselected evidence. It leaves open whether an agent can discover issues unprompted, choose the right MCP tools, implement a fix or generalize to other websites.
