# Living architecture decisions

Diometra helps a reviewer move from a visual question to reproducible evidence and back to the affected interface. The browser observes. Rust compares. The reviewer decides.

Start with the [implementation plan](../plans/rendered-ui.md) for what to build next, the [architecture map](../architecture.md) for code ownership or the [usage guide](../../README.md) for current commands.

| Record | Direction | Status |
| --- | --- | --- |
| [0001](0001-scope.md) | Keep measurements independent of design advice | Accepted |
| [0002](0002-browser.md) | Attach to a caller-owned browser session | Accepted |
| [0003](0003-records.md) | Replay immutable evidence and acquire fresh state explicitly | Accepted |
| [0004](0004-provenance.md) | Preserve authored CSS beside rendered values | Accepted |
| [0005](0005-attention.md) | Make attention an optional, versioned interpretation | Accepted |
| [0006](0006-semantics.md) | Connect visible content, document structure and browser semantics | Accepted |
| [0007](0007-interaction.md) | Record bounded keyboard paths and controlled trials | Accepted |
| [0008](0008-reuse.md) | Reuse existing accessibility checks and test their blind spots | Proposed |
| [0009](0009-distribution.md) | Distribute measurement tools and review guidance independently | Proposed |

## How to change a decision

Use one permanent `docs/adr/NNNN-subject.md` per durable question. Start with **Proposed** for an unresolved direction. Record context, alternatives and cost, the specific proposal and what evidence would settle it. Mark **Accepted** when the direction is agreed. Use **Retired** if a question stops applying and link any replacement both ways. Status describes the decision. Implementation progress belongs in the plan.

Edit the same file when a decision changes. Update its date, explain the new reason and consequences, and update this table and the affected tests or guides together. Keep earlier versions in Git. That gives readers one current answer at the cost of needing history to reconstruct past choices. Never reuse an ID. Keep configuration values and schemas in their owning code.

For example, read the current [attention decision](0005-attention.md) before adding a rule. If the rule changes an established interpretation, update the profile version and its counterexamples. A new measurement within that decision needs tests and usage docs, rarely another ADR.
