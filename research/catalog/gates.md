# gates research

[Index](__research__.md) · [Plan](../../plans/catalog/gates.md) · [Verus setup](verus_setup.md)

## Observations

- Source: [`src/catalog.rs:414-426`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/catalog.rs#L414-L426) and `blocks` at lines 396-398, at `3fc7e26`.
- `RULES` in `scan.rs` uses untouched days 14 and 7, and project days 14 twice. No rule uses 0.
- Caller: `assemble` at `catalog.rs:306`. It ORs the fourth value with `held` (a running command or tool) and clears the gates of a locked row.

## Rationale

- `balanced <= careful` holds only in the untouched-days branch. The other branches give `careful = None`, so the rule holds there with nothing to compare.
- Spec gap: with days 0, the result is `Some(0), Some(0), Some(1)`. Aggressive then waits longer than Balanced. This does not break `auto_tick`'s monotonic rule. It does break the module comment "Aggressive waits an hour" as an upper bound on the others.
- "saturating_mul does not overflow" is true by definition. The useful rule is the exact value `min(days × 24, u32::MAX)`. At 178,956,971 days or more, Careful waits `u32::MAX` hours.
- "A blocked hint gets no gates" here is about the returned tuple. That the row ends up locked also needs `assemble`, which is outside this plan.

## Proof strategy

- Verus proves the contract in place. `blocks` needs a spec (`blocks_spec`) that reads `hint.tier@`, or a `// TRUSTED:` contract if a probe shows Verus can't compare the `String`.
- `sat_hours` states the saturation. The proof needs vstd's spec for `u32::saturating_mul`, or a trusted contract in `src/verus_specs.rs`.
- SPOTs: days 7, days 0, days 200,000,000, a list-only regenerable hint. Refuted twin: days 0 with Balanced 24.
