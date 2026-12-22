# can_tick research

[Index](__research__.md) · [Plan](../../plans/catalog/can_tick.md) · [Verus setup](verus_setup.md)

## Observations

- Source: [`src/catalog.rs:86-88`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/catalog.rs#L86-L88) at `3fc7e26`.
- Callers: `main.rs` (`leaf_view`, tick, unlock and Trash paths), `palette.rs` and `notch.rs`. Every tick path asks `can_tick` first.
- `assemble` and the test helper `leaf` also clear all gates of a locked row. So a locked row from the catalog has no gate twice over.

## Rationale

- "A locked item never ticks" is the safety rule. `leaf_view` can set `locked = false` for a session Unlock. It sets `locked = true` again when `can_tick` then returns false. That logic is outside this plan and is a trusted input.
- The exact `r == ...` clause pins both directions. A wrong body that returns `false` always would meet `locked ==> !r` alone. The exact clause rejects it.

## Proof strategy

- Verus proves the contract in place on `can_tick`. The body is one boolean expression on `Option::is_some`, so the proof needs no hints.
- Refuted twin: a body that ignores `locked` must fail the first clause.
- Mutation: `mutate` should kill each changed `||` and the removed `!`.
