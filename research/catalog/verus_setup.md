# Verus setup for the catalog

[Index](__research__.md) · [Plans](../../plans/catalog/__plan__.md)

## Observations

- `pdd-kit tool backend src/catalog.rs::auto_tick` (also `can_tick`, `gates`) reported: Verus says "couldn't find file `.../pdd-kit-verus-probe-.../scan.rs`". The probe copied `catalog.rs` without `scan.rs`, which `catalog.rs` includes with `#[path = "scan.rs"]` at line 9. This is a probe setup error, not a refusal of the code.
- `pdd-kit tool verus ready` reports: "no crate sets [package.metadata.verus] yet". The pinned Verus is 0.2026.11.29.f823b28 with Rust 1.100.0. The project pins Rust 1.99.1 in `rust-toolchain.toml`.
- The crate is one binary crate. It depends on `rune` from git, `security-framework`, `ureq`, and macOS-only `block2` and `libc`. `cargo verus verify` must build all of them.

## Setup done

- `pdd-kit tool verus install` installed Verus 0.2026.11.29.f823b28. `rustup component add rust-src --toolchain 1.100.0-aarch64-apple-darwin` added the standard library source that the trust account reads.
- `pdd-kit tool verus scaffold --crate .` added `vstd`, `[package.metadata.verus]` and the cfg lint to `Cargo.toml`, and `src/verus_specs.rs`.
- `tests/opencode_continuation.rs` imports `vstd::prelude::*`, because Verus compiles every test crate.
- `auto_tick` now uses an explicit `match` on the level with the verified helper `gate_open_at`, as the owner approved. The contract did not change.
- `can_tick`, `auto_tick` and `gates` carry their contracts as planning stubs (`external_body`). `blocks` is trusted.
- The repository's `target` link pointed to a folder that did not exist. Creating that folder fixed the build.
- The trust account reads the build tools from `PATH`. mise shims made it fail. The checks ran with the mise folders taken off `PATH`.

## Probe results

- Refused: `gates.into_iter().flatten().any(|hours| leaf.idle_h >= hours)`. Verus says "`core::iter::adapters::flatten::Flatten` is not supported" and "`core::array::iter::IntoIter` is not supported".
- Verified: an explicit `match` on the level with a gate helper `open_at`, against `ticks_at` (probe: 7 verified, 0 errors before the `blocks` probe).
- Verified: `days.saturating_mul(24)` against `sat_hours`, and `24.min(c)`.
- Failed: `h.tier != "regenerable"` against `r == (h.tier@ != "regenerable"@)`. So `blocks` is a trusted piece.

## Check results

- `pdd-kit tool verus trust --crate . --files src/catalog.rs,src/verus_specs.rs`: exit 0, "trust account: justified". All 6 refuted twins fail, as they must.
- `pdd-kit tool verus mutate --kind spec` on `src/catalog.rs`: 30 mutants, 22 killed, 4 survived, 4 unviable, score 85%. The 4 survivors are claimed equivalent: `u32::MAX % 24 == 15`, so `>` and `>=` agree in `sat_hours`; at 24 both branches of the Balanced `if` give 24; and `balanced <= careful` follows from the untouched-days clause. `spec-quality` reports PENDING REVIEW until an independent reviewer confirms these claims.
- `cargo test --locked`, `cargo fmt --check` and `cargo clippy --locked --all-targets` pass.

## Still to do before ready to prove

- Two independent reviewers from model families other than Claude, and their confirmation of the 4 equivalence claims.
- A full mutation run on the final source, then `spec-quality`.
