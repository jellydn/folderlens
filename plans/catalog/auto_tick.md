Status: draft

# auto_tick Specification

| Author(s) | Tags |
| --------- | ---- |
| jellydn   | `catalog`, `ticks`, `levels`, `verus` |

# Summary

- **What it does:** It decides if the chosen cleanup level ticks one folder row by default.
- **Entrypoints:**
  - `catalog::auto_tick(leaf, level)` → `auto_tick`: It returns true when the row can tick and one gate that the level reads is open.

[Plan](__plan__.md) · [Research](../../research/catalog/auto_tick.md) · [Proof strategy](../../research/catalog/auto_tick.md#proof-strategy)

```mermaid
flowchart TD
    call["auto_tick(leaf, level)"] --> ct{"can_tick(leaf)?"}
    ct -- "false" --> f["false"]
    ct -- "true" --> lv{"level"}
    lv -- "None: reads no gate" --> f
    lv -- "Careful: reads careful" --> open{"a read gate is open?"}
    lv -- "Balanced: reads careful, balanced" --> open
    lv -- "Aggressive: reads careful, balanced, aggressive" --> open
    open -- "yes" --> t["true"]
    open -- "no" --> f
```

**Caption:** Each higher level reads every gate of the level below it, plus one. The guarantee stops at the returned value. A manual choice in `main.rs` can override it.

Scope: the body of `auto_tick` in `src/catalog.rs`, with `can_tick` as a checked callee. Precondition: none. The function changes nothing.

## Decisions

- **May planning edit the source?** Options: documentation only, or contracts and Verus setup in `src/catalog.rs` and `Cargo.toml`. **Answer:** Add the contracts to `catalog.rs` and `Cargo.toml`, then run the checks. [chat, 22 Dec 15:42 UTC](pdd-chat:pk2533436e?at=2026-12-22T15%3A42%3A44.271Z)
- **Which tool checks this function?** Verus, in place. (Assumed decision.)
- **Is `blocks` trusted?** Yes. vstd has no spec for comparing a `String` with a `&str`. A probe of `r == (tier@ != "regenerable"@)` failed its postcondition. (Assumed decision.)
- **Is monotonic ticking about one row or about the whole list?** The plan states it for one row at fixed idle hours: if Careful ticks it, Balanced ticks it, and if Balanced ticks it, Aggressive ticks it. This holds for any gate values, also when balanced is greater than careful. (Assumed decision.)
- **Does the iterator chain stay?** Verus refuses it: "`core::iter::adapters::flatten::Flatten` is not supported" and "`core::array::iter::IntoIter` is not supported". Options: keep the chain and trust the body, or change that expression alone to an explicit `match` on the level with the helper `gate_open_at`. **Answer:** Change `auto_tick` to the `match` form and keep the contract as is. [chat, 23 Dec 03:08 UTC](pdd-chat:pk3aa922e9?at=2026-12-23T03%3A08%3A27.661Z)

# Entrypoints

## 1. `catalog::auto_tick(leaf, level)` → [`auto_tick`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L168)

- **Description:** It returns true when the row can tick and one gate that the level reads is open.

### Formal Spec

<details>
<summary>Formal spec</summary>

[`src/catalog.rs:144-151`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L151)

```rust
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        // Level None never ticks.
        level == Level::None ==> !r,
        // A level ticks a row only when the row can tick and a gate that the level reads is open.
        r == ticks_at(*leaf, level),
```

[`src/catalog.rs:182-186`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L182-L186)

```rust
pub proof fn lemma_ticks_monotonic(leaf: Leaf)
    ensures
        // Ticks are monotonic from Careful to Balanced to Aggressive.
        ticks_at(leaf, Level::Careful) ==> ticks_at(leaf, Level::Balanced),
        ticks_at(leaf, Level::Balanced) ==> ticks_at(leaf, Level::Aggressive),
```

[`src/catalog.rs:116-126`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L116-L126)

```rust
pub open spec fn ticks_at(leaf: Leaf, level: Level) -> bool {
    &&& !leaf.locked
    &&& (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)
    &&& match level {
        Level::None => false,
        Level::Careful => gate_open(leaf.careful, leaf.idle_h),
        Level::Balanced => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h),
        Level::Aggressive => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h)
            || gate_open(leaf.aggressive, leaf.idle_h),
    }
}
```

[`src/catalog.rs:108-113`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L108-L113)

```rust
pub open spec fn gate_open(gate: Option<u32>, idle_h: u32) -> bool {
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}
```

</details>

### Invariants

<details>
<summary>A locked item never ticks.</summary>

```mermaid
flowchart LR
    row["locked, idle 500 h, gates 24, 24, 1"] --> c["Careful: false"]
    row --> b["Balanced: false"]
    row --> a["Aggressive: false"]
```

**Caption:** A locked row stays unticked at every level, even when every gate is open.

**Formal spec**

[`src/catalog.rs:144-151`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L151)

```rust
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        level == Level::None ==> !r,
        r == ticks_at(*leaf, level),
```

**Tests**

<details>
<summary>Scenario: a toolchain folder stays unticked at Aggressive</summary>

```gherkin
@unit @passed @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a toolchain folder stays unticked at Aggressive
  Given the toolchain fixture row is locked
  When  auto_tick reads it at level Aggressive
  Then  it returns false
```

</details>

<details>
<summary>Scenario: a locked row with open gates is not ticked at Aggressive</summary>

```gherkin
@test @proved @spot_locked_no_tick
Scenario: a locked row with open gates is not ticked at Aggressive
  Given a locked leaf with idle 500 hours and gates Some(24), Some(24), Some(1)
  When  auto_tick reads it at level Aggressive
  Then  it returns false
```

</details>

</details>

<details>
<summary>Level None never ticks.</summary>

```mermaid
flowchart LR
    row["unlocked, idle 500 h, gates 24, 24, 1"] --> n["None: false"]
```

**Caption:** Level None reads no gate, so no row ticks.

**Formal spec**

[`src/catalog.rs:144-151`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L151)

```rust
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        leaf.locked ==> !r,
        // Level None never ticks.
        level == Level::None ==> !r,
        r == ticks_at(*leaf, level),
```

**Tests**

<details>
<summary>Scenario: an old log folder is not ticked at None</summary>

```gherkin
@unit @passed @a_parent_absorbs_its_child_and_a_running_path_stays_locked
Scenario: an old log folder is not ticked at None
  Given the logs fixture row is unlocked with careful Some(168) and open
  When  auto_tick reads it at level None
  Then  it returns false
```

</details>

</details>

<details>
<summary>A level ticks a row only when the row can tick and a gate that the level reads is open.</summary>

```mermaid
flowchart LR
    row["unlocked, idle 30 h, gates None, 336, 1"] --> c["Careful reads no gate: false"]
    row --> b["Balanced reads 336: 30 < 336, false"]
    row --> a["Aggressive reads 336 and 1: 30 >= 1, true"]
```

**Caption:** Only the gates that the level reads count. An open gate that the level does not read does not tick the row.

**Formal spec**

[`src/catalog.rs:144-151`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L151)

```rust
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        leaf.locked ==> !r,
        level == Level::None ==> !r,
        // A level ticks a row only when the row can tick and a gate that the level reads is open.
        r == ticks_at(*leaf, level),
```

[`src/catalog.rs:116-126`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L116-L126)

```rust
pub open spec fn ticks_at(leaf: Leaf, level: Level) -> bool {
    &&& !leaf.locked
    &&& (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)
    &&& match level {
        Level::None => false,
        Level::Careful => gate_open(leaf.careful, leaf.idle_h),
        Level::Balanced => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h),
        Level::Aggressive => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h)
            || gate_open(leaf.aggressive, leaf.idle_h),
    }
}
```

[`src/catalog.rs:108-113`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L108-L113)

```rust
pub open spec fn gate_open(gate: Option<u32>, idle_h: u32) -> bool {
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}
```

**Tests**

<details>
<summary>Scenario: a fresh build waits for Aggressive</summary>

```gherkin
@unit @passed @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a fresh build waits for Aggressive
  Given the build fixture row with no day field and idle 2 hours
  When  auto_tick reads it at level Balanced and at level Aggressive
  Then  Balanced returns false and Aggressive returns true
```

</details>

<details>
<summary>Scenario: an open gate at exactly its hour count ticks</summary>

```gherkin
@test @proved @spot_gate_boundary
Scenario: an open gate at exactly its hour count ticks
  Given an unlocked leaf with idle 24 hours and gates Some(24), None, None
  When  auto_tick reads it at level Careful
  Then  it returns true
```

</details>

<details>
<summary>Scenario: one hour short of the gate still ticks (wrong)</summary>

```gherkin
@test @refuted @refuted_gate_off_by_one
Scenario: one hour short of the gate still ticks (wrong)
  Given an unlocked leaf with idle 23 hours and gates Some(24), None, None
  When  auto_tick reads it at level Careful
  Then  it returns true
```

</details>

<details>
<summary>Scenario: an open gate that the level does not read does not tick</summary>

```gherkin
@test @proved @spot_unread_gate_ignored
Scenario: an open gate that the level does not read does not tick
  Given an unlocked leaf with idle 500 hours and gates None, Some(24), None
  When  auto_tick reads it at level Careful and at level Balanced
  Then  Careful returns false and Balanced returns true
```

</details>

<details>
<summary>Scenario: only Aggressive ticks a row with only an Aggressive gate</summary>

```gherkin
@test @proved @spot_aggressive_only_gate
Scenario: only Aggressive ticks a row with only an Aggressive gate
  Given an unlocked leaf with idle 5 hours and gates None, None, Some(1)
  When  auto_tick reads it at level Balanced and at level Aggressive
  Then  Balanced returns false and Aggressive returns true
```

</details>

</details>

<details>
<summary>Ticks are monotonic from Careful to Balanced to Aggressive.</summary>

```mermaid
flowchart LR
    i10["idle 10 h, gates 336, 24, 1"] --> c10["Careful false"] --> b10["Balanced false"] --> a10["Aggressive true"]
    i30["idle 30 h, gates 336, 24, 1"] --> c30["Careful false"] --> b30["Balanced true"] --> a30["Aggressive true"]
    i400["idle 400 h, gates 336, 24, 1"] --> c400["Careful true"] --> b400["Balanced true"] --> a400["Aggressive true"]
```

**Caption:** Once a level ticks a row, each higher level ticks it too. No row goes from ticked back to unticked as the level goes up.

**Formal spec**

[`src/catalog.rs:144-151`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L144-L151)

```rust
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        leaf.locked ==> !r,
        level == Level::None ==> !r,
        r == ticks_at(*leaf, level),
```

[`src/catalog.rs:182-186`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L182-L186)

```rust
pub proof fn lemma_ticks_monotonic(leaf: Leaf)
    ensures
        // Ticks are monotonic from Careful to Balanced to Aggressive.
        ticks_at(leaf, Level::Careful) ==> ticks_at(leaf, Level::Balanced),
        ticks_at(leaf, Level::Balanced) ==> ticks_at(leaf, Level::Aggressive),
```

[`src/catalog.rs:116-126`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L116-L126)

```rust
pub open spec fn ticks_at(leaf: Leaf, level: Level) -> bool {
    &&& !leaf.locked
    &&& (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)
    &&& match level {
        Level::None => false,
        Level::Careful => gate_open(leaf.careful, leaf.idle_h),
        Level::Balanced => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h),
        Level::Aggressive => gate_open(leaf.careful, leaf.idle_h) || gate_open(leaf.balanced, leaf.idle_h)
            || gate_open(leaf.aggressive, leaf.idle_h),
    }
}
```

[`src/catalog.rs:108-113`](https://github.com/jellydn/folderlens/blob/8a76ba97c97069f3d094476cf6b4d00f5117631a/src/catalog.rs#L108-L113)

```rust
pub open spec fn gate_open(gate: Option<u32>, idle_h: u32) -> bool {
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}
```

**Tests**

<details>
<summary>Scenario: a dependency folder ticks at Balanced but not at Careful</summary>

```gherkin
@unit @passed @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a dependency folder ticks at Balanced but not at Careful
  Given the deps fixture row with project days 14 and idle 20 days
  When  auto_tick reads it at level Careful and at level Balanced
  Then  Careful returns false and Balanced returns true
```

</details>

<details>
<summary>Scenario: Balanced ticks but Aggressive does not (wrong)</summary>

```gherkin
@test @refuted @refuted_monotonic_drop
Scenario: Balanced ticks but Aggressive does not (wrong)
  Given an unlocked leaf with idle 30 hours and gates Some(336), Some(24), Some(1)
  When  auto_tick reads it at level Balanced and at level Aggressive
  Then  Balanced returns true and Aggressive returns false
```

</details>

</details>

# Glossary

[Glossary](glossary.md)
