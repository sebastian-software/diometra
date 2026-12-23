# ADR-0009 · Distribute measurement tools and review guidance independently

**Proposed** · Updated 2026-12-23 · [All decisions](README.md)

## Context

A team may already have design rules, a preferred review skill and a browser connection. Others use only offline snapshots or run measurements in CI. A package installation cannot tell us which browser the user wants inspected or which design decisions apply.

## Proposal

Ship the CLI and its stdio MCP server as one versioned executable. Build native archives on pull requests, then publish the tested formats on a CLI tag. Generate a formula from the release checksums for the existing Homebrew tap. Keep [installation](../release.md) separate from connecting a tab.

Offer the same Diometra skill as a standalone directory, a small archive and the output of `diometra skill`. It teaches acquisition, evidence limits and efficient follow-up queries. Describe the tasks in its metadata so a host can select it alongside a project-specific design or accessibility skill. Keep both useful independently. Review guidance can ask for rendered evidence without naming a provider. Describe the available evidence in MCP tool descriptions too, since a host may expose tools without loading skills.

## Alternatives and costs

A hard dependency would make one pairing predictable but force a browser tool into copy, planning and source-only work. An installer that modifies agent configuration would also need to know the host, skill scope and authorized browser. Independent distribution costs a setup step and makes discovery sensitive to competing skill descriptions. A standalone skill can drift from the executable. Prefer the bundled copy when versions differ.

## What would settle this

Test discovery with a generic review request, a concrete visual question and unrelated controls. Vary competing skills and the presence of the MCP server. Record skill selection separately from successful browser calls and verified findings. If agents skip evidence, try a provider-neutral prompt to check the rendered result and measure the change before introducing any named dependency.
