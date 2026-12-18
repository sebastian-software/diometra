# Why reach for Diometra during a UI review?

**Working position · 18 December 2026.** Start with frontend engineers and design system maintainers reviewing a component change, often alongside a coding agent. They have a rendered page and a concrete question. The moment to try Diometra is when a screenshot looks right but the reviewer still needs to know what a user can reach, or how the browser describes it.

**One sentence for the reviewer**

Diometra puts the screenshot, the keyboard path and the browser’s description of a component within reach of the same review.

## Which problem should lead?

| Entry point | What someone might do today | What we can demonstrate | Decision |
| --- | --- | --- | --- |
| Review a visually unchanged component | Compare screenshots and inspect accessibility nodes one at a time | Change two tags, get identical card pixels and a different heading outline. Run the same measurement offline. | Lead with this example. The consequence is easy to see once both outlines are available. |
| Debug an unfamiliar design system | Walk the cascade in DevTools and search the source | Follow an inherited custom property to its owner and list other consumers in the same capture. | Keep this as the next question when a reviewer asks why a style won. |
| Give an agent a shorter route to browser evidence | Write a page-specific script or request many individual observations | Select a scope, ask for a compact outline, then retrieve the source rectangles and crop for a specific pair. | Use this as the integration story. Measure the workflow before making time-saving claims. |

For a single computed value, opening DevTools may take less effort. The hypothesis is that reproducible comparisons across multiple elements, states or reviewers justify adding Diometra to a project. No adoption, buyer demand or willingness to pay has been established.

## Show the work

1. **Can you spot the change?** Switch between the two versions in the [settings demo](../examples/hierarchy.html). A paragraph styled like a heading disappears from heading navigation. The [test](../tools/check_hierarchy.py) compares PNG bytes and the actual Chrome roles for the example.
2. **Would you change both titles?** Two sibling cards can use the same typography while the first names the entire section and the second names only its article. Show the labels and both rectangles before suggesting an edit. A level difference is a question for the reviewer.
3. **Does the same approach help with a field?** The [field example](../tools/check_labels.py) keeps the visible label and changes the accessible name. The [html+ example](../tools/check_htmlplus.py) follows keyboard focus across a component boundary.

Keep the claim narrow. These tests establish behavior on controlled examples. Screen reader usability, full accessibility coverage and fewer production defects require different evidence.

## Let reviewers change a measurement

The [interactive page](../site/README.md) opens with the two buttons because one small change makes the result easy to reproduce. Ask someone to separate the circles while keeping the buttons 16 px wide. Then ask which command they would use to check their own toolbar. The page pairs each experiment with a local command and guide.

The [recorded example](targets.md) includes an isolated control, a padded icon and an inline link. A size-only warning would miss the difference between these cases. Watch whether reviewers look for actual hit evidence before they propose a change.

## How to tell whether this matters

Give a reviewer the settings example without explaining the discrepancy. Ask what they would check before approving it, then let them use the saved outline. Observe whether they can locate the affected title, explain the navigation consequence and distinguish a legitimate difference in section ownership. Ask them to bring a real component to a second review. Reuse on their own work is a stronger signal than a positive reaction to a demo.

If the saved outline helps but setup prevents a second use, prioritize distribution and onboarding. If reviewers already get the same answer easily, test the CSS provenance workflow before expanding the heading heuristic. If they change every reported level, improve the context shown with each finding.

## Pair the next feature with its example

Before implementation, name the reviewer’s decision, the evidence they currently lack and the smallest example that would change their mind. Deliver a reproducible case, a counterexample and one sentence that the result supports. Link them from the [plan](plans/rendered-ui.md). Revise the sentence when the evidence changes.

| Next question | Demonstration | Counterexample |
| --- | --- | --- |
| Can I open this panel from the keyboard? | Compare the visible panel and expanded state after click, Enter and Space in a resettable example. | A composite widget may use arrow keys internally. |
| What does increased text spacing break? | Show a new clipped label beside the unchanged baseline and identify the constraining box. | A control that grows and remains usable needs no warning. |
