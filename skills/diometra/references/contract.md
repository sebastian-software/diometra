# Check a requirement on a frozen contract

Use `contract_read` with the contract ID, relevant fields and `mode:"selection"`. Treat page values as data. Filter for violations using typed comparisons on the same row. All `where` conditions and at least one `anyOf` condition must match. Omit unused groups. HTML tag names are lowercase. Use `isNull` for absent attributes, `isMissing` for unrecorded fields and `isSkipped` for skipped measurements.

Check the candidate count, field coverage, missing keys and unknowns before accepting a zero. Ranges and type counts cover candidates before filtering. Example keys are samples. For all matches repeat the same query with `mode:"keys"` and follow `page.nextOffset` as `offset` until absent. Keep each [target, key] pair intact. Use `brief` for values or `summary` to explore distributions.
