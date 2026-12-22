# Glossary

<details>
<summary>Glossary</summary>

Shared vocabulary for humans and agents.

## Catalog

**Leaf**:
One folder row in the review list, with its idle hours, its three **gates** and its **locked** flag.
_Avoid_: item, row object

**Gate**:
An optional idle-hour count for one **level**. The gate is open when the **leaf**'s idle hours are at least that count. `None` means that level has no gate.
_Avoid_: threshold, wait

**Level**:
The cleanup level the person picks: `None`, `Careful`, `Balanced` or `Aggressive`.
_Avoid_: mode, preset

**Locked**:
A **leaf** that FolderLens never ticks, unlocks to a tick or moves to the Trash.
_Avoid_: protected, held

**Tick**:
FolderLens marks a **leaf** as part of the selection for the chosen **level**.
_Avoid_: select, check

**Hint**:
A catalog rule that names a group, a tier, list-only, and optional untouched or project day counts.
_Avoid_: rule entry

**Blocked hint**:
A **hint** that is list-only or whose tier is not `regenerable`.
_Avoid_: locked hint

## Checking

**Invariant**:
A rule about what the code does that must hold in every case, checked by its **tests** and, where the tools allow, by a **formal spec** or **formal model**.
_Avoid_: property, guarantee, promise

**Test**:
One concrete example of an **invariant**, with real values, checked against a **formal spec**, a **formal model**, or the running app.
_Avoid_: SPOT

**Formal spec**:
The contract written on the code itself and proven against it.

**Formal model**:
A description of the code's behaviour in a modelling language, checked in place of the code.

**gate_open**:
Proposed spec function: true when a **gate** is `Some(h)` and the idle hours are at least `h`.

**ticks_at**:
Proposed spec function: the **tick** rule for one **leaf** at one **level**.

**blocks**:
The code's test for a **blocked hint**.

**blocks_spec**:
Proposed spec function: true when the **hint** is list-only or its tier is not `regenerable`.

**sat_hours**:
Proposed spec function: a day count times 24, or `u32::MAX` when that product is larger.

## Relationships

- A **leaf** has exactly three **gates**, one each for Careful, Balanced and Aggressive.
- `gates` turns one **hint** into the three **gates** of each **leaf** that the hint matches.
- A higher **level** reads every **gate** that a lower **level** reads, plus one more.

## Flagged ambiguities

- "locked" means both the `Leaf.locked` flag and the fourth value that `gates` returns. Settled: **locked** is the flag. The fourth value says that a **blocked hint** set it.

## Trusted Computing Base

**Leaf values from `leaf_view`** *(assumed)*:
The proofs take each `Leaf` as given. They do not check how `main.rs` sets `locked` for Unlock or always-protected roots. → [`src/main.rs:410-425`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/main.rs#L410-L425)

**String comparison in `blocks`** *(assumed)*:
Until a probe shows Verus reads `hint.tier != "regenerable"`, the proofs assume that `blocks` returns `list_only || tier != "regenerable"`. → [`src/catalog.rs:396-398`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/catalog.rs#L396-L398)

</details>
