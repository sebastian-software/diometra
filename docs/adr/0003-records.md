# ADR-0003 · Replay immutable evidence and acquire fresh state explicitly

**Accepted** · Updated 2026-12-18 · [All decisions](README.md)

## Context

A resize, font load, component rerender or keyboard action can invalidate both a screenshot and a dependency graph. Tracking every source of invalidation would make a partially refreshed result difficult to trust.

## Decision

Keep each capture, measurement, inspection, screenshot and token graph as a separate observation. A snapshot here means a frozen observation, with the specific formats defined in the [CLI](../../cli/src/snapshot.rs) and [measurement reader](../../measurement/src/lib.rs). Keep record IDs local to the [session store](../../cli/src/mcp/store.rs), row offsets local to a measurement and element references local to a shot. Reacquire after a change. Never patch a graph in place.

A [view](../reading.md) pairs an image and a measurement at one size. Bracketing the image with stable reads reduces drift but cannot guarantee an atomic capture. Keep image pixels, viewport CSS pixels, document offsets and scale distinct. Crop and locate use the original image. Inspect by shot defaults to the recorded view. It returns saved geometry, typography and requested CSS, naming missing fields explicitly. A caller must opt into live measurements with `source: "live"` when using a shot reference. A detached target fails on that path. The current viewport can differ from the saved one even when the element is identical. Matching dimensions alone cannot establish that the DOM is unchanged.

The [Chrome extension](../../extension/README.md) invalidates the displayed overlay when it observes a page change. It takes a fresh measurement after batching events. The content script accepts drawings only for the current revision. Export preserves the measurement string the Wasm reader consumed. Panel labels are transient. [The browser test](../../tools/check_extension.mjs) replays a downloaded file before and after the tab changes.

## Consequences

A caller can compare old and new states without touching the browser. The cost is storage and occasional recapture. Release unused records. File exports can retain sensitive images or names. Prefer a scoped capture, keep exports local and use synthetic fixtures in the repository.

## Review

Run the [real Chrome regression](../../tools/check_frozen.py) for restored mobile views and same-size edits. Exercise scroll, DPR, responsive widths and restoration after an error in [check_reading.py](../../tools/check_reading.py). Test replacement at the same selector and old record replay in [bench_header.py](../../tools/bench_header.py). Reconsider incremental capture only with a measured bottleneck and equivalence tests against a full recapture.
