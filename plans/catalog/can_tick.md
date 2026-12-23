Status: draft

# can_tick Specification

| Author(s) | Tags |
| --------- | ---- |
| jellydn   | `catalog`, `ticks`, `safety`, `verus` |

# Summary

- **What it does:** It tells the review list if a folder row can get a tick at all.
- **Entrypoints:**
  - `catalog::can_tick(leaf)` → `can_tick`: It returns true only for an unlocked row that has at least one level gate.

[Plan](__plan__.md) · [Research](../../research/catalog/can_tick.md) · [Proof strategy](../../research/catalog/can_tick.md#proof-strategy)

```mermaid
flowchart LR
    view["leaf_view in main.rs"] --> ct{"can_tick(leaf)"}
    ct -- "true" --> ok["row can be ticked, unlocked or moved to the Trash"]
    ct -- "false" --> no["row stays locked in every list"]
```

**Caption:** Every tick, unlock and Trash path in `main.rs`, `palette.rs` and `notch.rs` asks `can_tick` first. The guarantee stops at the `Leaf` value. The plan does not check how `leaf_view` sets `locked`.

Scope: the body of `can_tick` in `src/catalog.rs`. Precondition: none. The function reads only `leaf.locked`, `leaf.careful`, `leaf.balanced` and `leaf.aggressive`. It changes nothing.

## Decisions

- **Which tool checks this function?** Verus, in place, in `src/catalog.rs`. This is the default Rust backend. The first probe failed because it copied `catalog.rs` without `scan.rs`. That is a probe setup error, not a refusal of the code. (Assumed decision.)
- **May planning edit the source?** Options: documentation only, or contracts and Verus setup in `src/catalog.rs` and `Cargo.toml`. **Answer:** Add the contracts to `catalog.rs` and `Cargo.toml`, then run the checks. [chat, 22 Dec 15:42 UTC](pdd-chat:pk2533436e?at=2026-12-22T15%3A42%3A44.271Z)

# Entrypoints

## 1. `catalog::can_tick(leaf)` → [`can_tick`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L131-L139)

- **Description:** It returns true only for an unlocked row that has at least one level gate.

### Formal Spec

<details>
<summary>Formal spec</summary>

[`src/catalog.rs:131-136`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L131-L136)

```rust
pub fn can_tick(leaf: &Leaf) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        // An unlocked item with at least one gate can tick.
        r == (!leaf.locked && (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)),
```

</details>

### Invariants

<details>
<summary>A locked item never ticks.</summary>

```mermaid
flowchart LR
    a["locked true, careful Some(24)"] --> f["false"]
    b["locked false, careful Some(24)"] --> t["true]
```

**Caption:** The `locked` flag wins over every gate.

**Formal spec**

[`src/catalog.rs:131-136`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L131-L136)

```rust
pub fn can_tick(leaf: &Leaf) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        r == (!leaf.locked && (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)),
```

**Tests**

<details>
<summary>Scenario: a running VM folder is locked</summary>

```gherkin
@unit @passed @a_parent_absorbs_its_child_and_a_running_path_stays_locked
Scenario: a running VM folder is locked
  Given a catalog row for a path that a running command uses
  When  can_tick reads the row
  Then  it returns false
```

</details>

<details>
<summary>Scenario: a locked row with open gates can't tick</summary>

```gherkin
@test @proved @spot_locked_no_tick
Scenario: a locked row with open gates can't tick
  Given a locked leaf with idle 500 hours and gates Some(24), Some(24), Some(1)
  When  can_tick reads the leaf
  Then  it returns false
```

</details>

<details>
<summary>Scenario: a locked row can tick (wrong)</summary>

```gherkin
@test @refuted @refuted_locked_ticks
Scenario: a locked row can tick (wrong)
  Given a locked leaf with idle 500 hours and gates Some(24), Some(24), Some(1)
  When  can_tick reads the leaf
  Then  it returns true
```

</details>

</details>

<details>
<summary>An unlocked item with at least one gate can tick.</summary>

```mermaid
flowchart LR
    a["locked false, gates None, None, None"] --> f["false"]
    b["locked false, gates None, Some(24), None"] --> t["true"]
```

**Caption:** A row with no gate has no level that can tick it.

**Formal spec**

[`src/catalog.rs:131-136`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L131-L136)

```rust
pub fn can_tick(leaf: &Leaf) -> (r: bool)
    ensures
        leaf.locked ==> !r,
        // An unlocked item with at least one gate can tick.
        r == (!leaf.locked && (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)),
```

**Tests**

<details>
<summary>Scenario: an unlocked row with no gate stays locked</summary>

```gherkin
@test @proved @spot_no_gate_no_tick
Scenario: an unlocked row with no gate stays locked
  Given a leaf with locked false and careful, balanced and aggressive all None
  When  can_tick reads the leaf
  Then  it returns false
```

</details>

<details>
<summary>Scenario: a row with only an Aggressive gate can tick</summary>

```gherkin
@test @proved @spot_aggressive_only_gate
Scenario: a row with only an Aggressive gate can tick
  Given an unlocked leaf with idle 5 hours and gates None, None, Some(1)
  When  can_tick reads the leaf
  Then  it returns true
```

</details>

</details>

# Glossary

[Glossary](glossary.md)
