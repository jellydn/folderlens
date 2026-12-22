Status: draft

# gates Specification

| Author(s) | Tags |
| --------- | ---- |
| jellydn   | `catalog`, `hints`, `gates`, `verus` |

# Summary

- **What it does:** It turns one catalog hint into the idle-hour gates of each level, or locks the rows of a blocked hint.
- **Entrypoints:**
  - `catalog::gates(hint)` → `gates`: It returns the Careful, Balanced and Aggressive gates for a hint, and true when the hint is blocked.

[Plan](__plan__.md) · [Research](../../research/catalog/gates.md) · [Proof strategy](../../research/catalog/gates.md#proof-strategy)

```mermaid
flowchart TD
    hint["Hint from RULES in scan.rs"] --> g{"gates(hint)"}
    g -- "blocked: list-only or tier not regenerable" --> b["None, None, None, true"]
    g -- "untouched days d" --> u["Some(c), Some(min(24, c)), Some(1), false, with c = d × 24 saturated"]
    g -- "project days d" --> p["None, Some(d × 24 saturated), Some(1), false"]
    g -- "no day field" --> n["None, Some(24), Some(1), false"]
    b --> asm["assemble puts the gates on each Leaf"]
    u --> asm
    p --> asm
    n --> asm
```

**Caption:** `gates` has four outcomes. The guarantee stops at the returned tuple. `assemble` then also clears the gates of a row that a running command holds.

Scope: the body of `gates` in `src/catalog.rs`, with `blocks` as its callee. Precondition: none. The function changes nothing.

## Decisions

- **Does a module-private helper get its own plan?** `gates` is private to `catalog`. The owner named it, so it gets its own pair. Its callers are `assemble` and, through it, `load_live` and `refresh_live`. (Assumed decision.)
- **What does "saturating_mul does not overflow" promise?** `saturating_mul` can't wrap by its definition. The plan states the stronger rule: the hour count is exactly `min(days × 24, u32::MAX)`. (Assumed decision.)
- **Must Aggressive wait no longer than Balanced?** With untouched or project days 0, Balanced waits 0 hours and Aggressive waits 1 hour. `auto_tick` still ticks monotonically, because a higher level reads every lower gate. Today `RULES` uses only 7 and 14 days. (Still open.)

# Entrypoints

## 1. `catalog::gates(hint)` → [`gates`](https://github.com/jellydn/folderlens/blob/3fc7e26e846ef663cb490b097700afe4ed87b0cc/src/catalog.rs#L414-L426)

- **Description:** It returns the Careful, Balanced and Aggressive gates for a hint, and true when the hint is blocked.

### Formal Spec

<details>
<summary>Formal spec</summary>

Not written yet. Proposed contract for `src/catalog.rs`:

```rust
// proposed
fn gates(hint: &Hint) -> (r: (Option<u32>, Option<u32>, Option<u32>, bool))
    ensures
        // A blocked hint gets no gates.
        blocks_spec(*hint) ==> r == (None::<u32>, None::<u32>, None::<u32>, true),
        // An open hint gets an Aggressive gate of one hour and is not marked locked.
        !blocks_spec(*hint) ==> r.2 == Some(1u32) && !r.3,
        // Balanced waits no longer than Careful.
        (r.0 is Some && r.1 is Some) ==> r.1->Some_0 <= r.0->Some_0,
        // A day count becomes its hours, saturated at u32::MAX.
        !blocks_spec(*hint) && hint.untouched_days is Some ==>
            r.0 == Some(sat_hours(hint.untouched_days->Some_0)) && r.1 == Some(min(24, sat_hours(hint.untouched_days->Some_0))),
        !blocks_spec(*hint) && hint.untouched_days is None && hint.project_days is Some ==>
            r.0 is None && r.1 == Some(sat_hours(hint.project_days->Some_0)),
        // An open hint with no day field waits 24 hours for Balanced.
        !blocks_spec(*hint) && hint.untouched_days is None && hint.project_days is None ==>
            r.0 is None && r.1 == Some(24u32),

// proposed
spec fn sat_hours(days: u32) -> u32 {
    if days as int * 24 > u32::MAX as int { u32::MAX } else { (days * 24) as u32 }
}
```

</details>

### Invariants

<details>
<summary>A blocked hint gets no gates.</summary>

```mermaid
flowchart LR
    h["rustup hint: tier costly, list-only"] --> r["None, None, None, true"]
    h2["cargo-target hint: tier regenerable"] --> r2["None, Some(24), Some(1), false"]
```

**Caption:** A list-only hint or a hint whose tier is not regenerable gets no gate, and the flag says it is blocked.

**Formal spec**

Not written yet. See the proposed contract above.

**Tests**

<details>
<summary>Scenario: a toolchain hint locks its row</summary>

```gherkin
@test @planned @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a toolchain hint locks its row
  Given the rustup hint with tier costly and list-only true
  When  assemble builds the toolchain row through gates
  Then  the row is locked
```

</details>

<details>
<summary>Scenario: a regenerable list-only hint is still blocked</summary>

```gherkin
@test @planned @spot_list_only_blocks
Scenario: a regenerable list-only hint is still blocked
  Given a hint with tier regenerable, list-only true and untouched days 7
  When  gates reads the hint
  Then  it returns None, None, None and true
```

</details>

</details>

<details>
<summary>An open hint gets an Aggressive gate of one hour and is not marked locked.</summary>

```mermaid
flowchart LR
    h["open hint, any day field"] --> a["Aggressive Some(1), blocked false"]
```

**Caption:** Every open hint lets Aggressive tick a row after one idle hour.

**Formal spec**

Not written yet. See the proposed contract above.

**Tests**

<details>
<summary>Scenario: a fresh build folder ticks at Aggressive after two hours</summary>

```gherkin
@test @planned @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a fresh build folder ticks at Aggressive after two hours
  Given the cargo-target hint with no day field and a build row idle 2 hours
  When  assemble builds the row through gates
  Then  auto_tick at Aggressive returns true
```

</details>

</details>

<details>
<summary>Balanced waits no longer than Careful.</summary>

```mermaid
flowchart LR
    d7["untouched days 7"] --> c7["Careful 168, Balanced 24"]
    d0["untouched days 0"] --> c0["Careful 0, Balanced 0"]
```

**Caption:** Balanced is the smaller of 24 hours and the Careful wait. When the hint has no untouched days, Careful has no gate.

**Formal spec**

Not written yet. See the proposed contract above.

**Tests**

<details>
<summary>Scenario: seven untouched days wait a week for Careful and a day for Balanced</summary>

```gherkin
@test @planned @spot_untouched_seven_days
Scenario: seven untouched days wait a week for Careful and a day for Balanced
  Given an open hint with untouched days 7
  When  gates reads the hint
  Then  it returns Some(168), Some(24), Some(1) and false
```

</details>

<details>
<summary>Scenario: Balanced waits longer than Careful (wrong)</summary>

```gherkin
@test @planned @refuted_balanced_over_careful
Scenario: Balanced waits longer than Careful (wrong)
  Given an open hint with untouched days 0
  When  gates reads the hint
  Then  Careful is Some(0) and Balanced is Some(24)
```

</details>

Still open: must Aggressive also wait no longer than Balanced? Until someone answers, the plan assumes no, because days 0 gives Balanced 0 and Aggressive 1.

</details>

<details>
<summary>A day count becomes its hours, saturated at u32::MAX.</summary>

```mermaid
flowchart LR
    d14["project days 14"] --> h14["Balanced 336"]
    big["untouched days 200000000"] --> hmax["Careful 4294967295, not a wrapped value"]
```

**Caption:** Days times 24 gives the hours. A product above the u32 maximum stays at the maximum.

**Formal spec**

Not written yet. See the proposed contract above.

**Tests**

<details>
<summary>Scenario: fourteen project days wait two weeks for Balanced</summary>

```gherkin
@test @planned @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: fourteen project days wait two weeks for Balanced
  Given the node-modules hint with project days 14
  When  assemble builds the deps row through gates
  Then  balanced is Some(336) and careful is None
```

</details>

<details>
<summary>Scenario: seven untouched days give a Careful gate of 168 hours</summary>

```gherkin
@test @planned @a_parent_absorbs_its_child_and_a_running_path_stays_locked
Scenario: seven untouched days give a Careful gate of 168 hours
  Given the logs hint with untouched days 7
  When  assemble builds the logs row through gates
  Then  careful is Some(168)
```

</details>

<details>
<summary>Scenario: a very large day count saturates</summary>

```gherkin
@test @planned @spot_days_saturate
Scenario: a very large day count saturates
  Given an open hint with untouched days 200000000
  When  gates reads the hint
  Then  it returns Some(4294967295), Some(24), Some(1) and false
```

</details>

</details>

<details>
<summary>An open hint with no day field waits 24 hours for Balanced.</summary>

```mermaid
flowchart LR
    h["cargo-target hint, no day field"] --> r["None, Some(24), Some(1), false"]
```

**Caption:** Without a day field, Careful has no gate, Balanced waits a day and Aggressive waits an hour.

**Formal spec**

Not written yet. See the proposed contract above.

**Tests**

<details>
<summary>Scenario: a build folder idle two hours is not ticked at Balanced</summary>

```gherkin
@test @planned @project_days_wait_for_balanced_and_a_fresh_build_waits
Scenario: a build folder idle two hours is not ticked at Balanced
  Given the cargo-target hint with no day field and a build row idle 2 hours
  When  assemble builds the row through gates
  Then  auto_tick at Balanced returns false
```

</details>

</details>

# Glossary

[Glossary](glossary.md)
