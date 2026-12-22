# Verus setup for the catalog

[Index](__research__.md) · [Plans](../../plans/catalog/__plan__.md)

## Observations

- `pdd-kit tool backend src/catalog.rs::auto_tick` (also `can_tick`, `gates`) reported: Verus says "couldn't find file `.../pdd-kit-verus-probe-.../scan.rs`". The probe copied `catalog.rs` without `scan.rs`, which `catalog.rs` includes with `#[path = "scan.rs"]` at line 9. This is a probe setup error, not a refusal of the code.
- `pdd-kit tool verus ready` reports: "no crate sets [package.metadata.verus] yet". The pinned Verus is 0.2026.11.29.f823b28 with Rust 1.100.0. The project pins Rust 1.99.1 in `rust-toolchain.toml`.
- The crate is one binary crate. It depends on `rune` from git, `security-framework`, `ureq`, and macOS-only `block2` and `libc`. `cargo verus verify` must build all of them.

## Source changes that proving needs (not made: the request was plan only)

1. Add `[package.metadata.verus] verify = true` and a `vstd` dependency to `Cargo.toml` (`pdd-kit tool verus scaffold --crate .`).
2. Put `Level`, `Leaf`, `Hint`, `blocks`, `can_tick`, `auto_tick` and `gates` inside a `verus!` block in `src/catalog.rs`, so Verus sees the fields. `Leaf` and `Hint` hold `String` and `Vec<String>` fields.
3. Add the contracts from the three plans, the spec functions `gate_open`, `ticks_at`, `blocks_spec` and `sat_hours`, and the lemma `lemma_ticks_monotonic`.
4. Add the `pdd_spot` tests and the `pdd_refute` twins that the plans tag `@planned`.

## Hypotheses to probe before proving

- Verus may refuse `[..].into_iter().flatten().any(|hours| ..)` in `auto_tick`. If so, change that expression alone to an explicit `match`.
- Verus may not read `hint.tier != "regenerable"` on a `String`. If so, `blocks` gets a `// TRUSTED:` contract, or a spec on `hint.tier@`.
- `saturating_mul` on `u32` needs a vstd spec. If vstd has none, the proof needs a trusted contract for it in `src/verus_specs.rs`.
