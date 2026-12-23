# auto_tick research

[Index](__research__.md) · [Plan](../../plans/catalog/auto_tick.md) · [Verus setup](verus_setup.md)

## Observations

- Source: [`src/catalog.rs:90-103`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/catalog.rs#L90-L103) at `3fc7e26`.
- The only production caller is `main.rs:459`, which uses it when the person has no manual choice for the row.
- Existing tests: `project_days_wait_for_balanced_and_a_fresh_build_waits` and `a_parent_absorbs_its_child_and_a_running_path_stays_locked` call it.

## Rationale

- Monotonic ticking follows from the shape of the gate arrays: each level's array holds the lower level's gates plus one more. It does not need `balanced <= careful`. So the lemma holds for any `Leaf`, also for one a test builds by hand.
- The exact `r == ticks_at(...)` clause pins the result. Without it, a body that returns `false` always meets the locked, None and monotonic rules.
- `>=` and not `>` is the boundary. The SPOT at idle 24 with gate 24 and the refuted twin at idle 23 pin it.

## Proof strategy

- Verus proves `auto_tick` in place against `ticks_at`, with `can_tick`'s contract as its callee contract.
- `lemma_ticks_monotonic` is a `proof fn` beside `auto_tick`. It unfolds `ticks_at` for the three levels. Z3 should close it with no hints.
- Verus refused the iterator chain, so the body now uses an explicit `match` on `level` and the helper `gate_open_at`, which Verus verifies against `gate_open`.
