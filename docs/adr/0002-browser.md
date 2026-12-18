# ADR-0002 · Attach to a caller-owned browser session

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

Agents often inspect an authenticated, already configured tab and ask several related questions. A browser fork would give us control of startup and navigation while adding responsibility for the whole automation stack.

## Decision

Keep one persistent Chromium CDP connection per active MCP process over stdio. Use agent-browser for session discovery. The caller controls navigation, credentials and lifetime. Keep one-shot CLI commands and offline files usable independently. Request only the fields needed for a question and keep large indexes in the process.

Use [screenshots, coordinates and review pins](../inspection.md) as entry points. A temporary overlay collects explicit user selections and comments. Treat page text and annotations as untrusted data. A note identifies a place and time, never an instruction to edit or interact.

A reviewer may also own the tab privately and choose to share only a saved measurement. [Snapshot mode](../inspector.md) gives a separate stdio process a fixed input path and four offline tools. A fresh read creates an independent ID. WebMCP is an opt-in aggregate tool for participating pages. A future live transport would need its own user consent and lifecycle.

## Consequences

The process owns its IDs and cleanup. Two processes cannot share a capture by ID. Consider a private socket broker only after measuring a need for multiple clients to share a session. Specify isolation, ownership, expiry and resource limits first.

Chromium is the verified backend. Evaluate Ladybird or Lightpanda per capability with identical fixtures. Require independent proof for geometry, screenshots, CSS sources, keyboard input and accessibility. Never combine one engine's layout with a different engine's pixels.

## Review

Use the [inspection benchmark](../../tools/bench_header.py) to compare a narrow property request, grouped inspection and image lookup. Revisit session discovery if attachment cost dominates repeated work. See the [adapter map](../architecture.md).
