# ADR-0008 · Reuse existing accessibility checks and test their blind spots

**Proposed** · Updated 2026-12-18 · [All decisions](README.md)

## Context

[JSX lint rules](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y#supported-rules) inspect source constructs such as event props. The browser sees the resolved component and its behavior. [axe-core](https://github.com/dequelabs/axe-core/blob/develop/doc/rule-descriptions.md) already evaluates many rendered conditions. Reimplementing all three in Rust would multiply maintenance and produce duplicate findings.

## Proposal

Keep source linting in the project. Test a caller-supplied axe result against a small fixture before deciding whether Diometra needs an optional in-browser adapter. Record tool version, enabled rules, scope, state and outcomes including incomplete checks. Keep unattributed imports separate when the originating state cannot be verified. No implicit downloads or injected scripts during normal measurement.

Group evidence only when element, state and specific issue match. Preserve the original rule IDs and uncertainty. Diometra should add the missing visual context, semantic relationship or interaction outcome. The [coverage map](../plans/rules.md) identifies candidate boundaries.

For Impeccable, continue the [selective port approach](../architecture.md). Compare numerical functions against pinned reference fixtures and retain attribution. Leave workflow, design judgments and upstream command dependencies outside the measurement library.

## Consequences

An external engine has version, distribution, licensing and page-execution costs. A normalized import is easier to isolate but may lack reliable identity. Keep both options out of the default runtime until the tradeoff is measured.

## Decision gate

Compare import and in-session execution on the same fixtures, including an open root and a rerender. Check ambiguous matches, duplicate findings, incomplete results, runtime and payload. Adopt an adapter only if it resolves a demonstrated gap. A passing engine scan cannot establish overall accessibility.
