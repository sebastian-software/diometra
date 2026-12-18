# ADR-0001 · Keep measurements independent of design advice

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

An agent can ask Chrome for a computed font size. The harder question is whether a heading appears closer to the previous section than to its own text, across three widths. Answering that repeatedly requires consistent grouping, coordinates and evidence.

## Decision

Diometra is a local Rust tool for examining rendered interfaces. A person, an agent or another program chooses a question. The browser adapter collects the relevant facts. [diometra-core](../../core/src/lib.rs) computes geometry and relationships from supplied inputs. The [CLI](../../cli/src/main.rs) owns browser access, file formats and MCP. The optional [skill](../../skills/diometra/SKILL.md) teaches economical queries and how to inspect a finding. The caller owns design intent, severity and changes.

For a new instrument, start with a question, a useful comparison and a counterexample. Return the inputs and method behind an observation. Keep [review hints](0005-attention.md) optional. A deliberate four-line headline and an accidental wrap may have identical measurements.

## Consequences

The binary works without a skill manager. It can print the skill for separate installation, including via a manager such as Dalo. It never silently installs skills or edits a site. Browser automation, a universal design score, automatic redesign and certification are outside scope. A direct CDP query remains a good choice for a one-off value.

## Review

Replay a [recorded example](../../examples/reading.json) without Chrome or a model. A change to a style preference should require no change to its measurements. Revisit the crate boundary when another consumer needs the same computation.
