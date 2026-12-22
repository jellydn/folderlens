# catalog plans

The `catalog` module (`src/catalog.rs`) turns each hint into level gates, and each gate into a tick or no tick.

[Parent](../__plan__.md) · [Research](../../research/catalog/__research__.md) · [Glossary](glossary.md)

```mermaid
flowchart LR
    hint["Hint"] --> gates["gates"] --> leaf["Leaf with gates and locked"] --> can["can_tick"] --> auto["auto_tick at the chosen level"]
```

**Caption:** `gates` sets the gates. `can_tick` and `auto_tick` read them. Each step has its own plan.

- [gates](gates.md)
- [can_tick](can_tick.md)
- [auto_tick](auto_tick.md)
