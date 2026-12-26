//! The rules that decide which leaves a cleanup level ticks. Verus proves them:
//! run `pdd-kit tool verus report`.
//!
//! A locked leaf never ticks. A higher level never ticks fewer leaves. A list-only
//! or non-regenerable hint opens no gate and locks its leaf. Balanced never waits
//! longer than Careful, and day counts become hours without wrapping.

use vstd::prelude::*;

verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    None,
    Careful,
    Balanced,
    Aggressive,
}

pub open spec fn rank(level: Level) -> int {
    match level {
        Level::None => 0,
        Level::Careful => 1,
        Level::Balanced => 2,
        Level::Aggressive => 3,
    }
}

pub open spec fn passes(gate: Option<u32>, idle_h: u32) -> bool {
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}

pub open spec fn tickable(locked: bool, careful: Option<u32>, balanced: Option<u32>, aggressive: Option<u32>) -> bool {
    !locked && (careful.is_some() || balanced.is_some() || aggressive.is_some())
}

/// None opens no gate. Careful opens careful, Balanced adds balanced, and
/// Aggressive adds aggressive. A leaf ticks when one open gate has passed.
pub open spec fn ticks(
    locked: bool,
    careful: Option<u32>,
    balanced: Option<u32>,
    aggressive: Option<u32>,
    idle_h: u32,
    level: Level,
) -> bool {
    tickable(locked, careful, balanced, aggressive) && match level {
        Level::None => false,
        Level::Careful => passes(careful, idle_h),
        Level::Balanced => passes(careful, idle_h) || passes(balanced, idle_h),
        Level::Aggressive => passes(careful, idle_h) || passes(balanced, idle_h) || passes(aggressive, idle_h),
    }
}

pub open spec fn is_regenerable(tier: &str) -> bool {
    tier@ == "regenerable"@
}

pub open spec fn hours(days: u32) -> u32 {
    if days * 24 > u32::MAX { u32::MAX } else { (days * 24) as u32 }
}

pub fn can_tick(locked: bool, careful: Option<u32>, balanced: Option<u32>, aggressive: Option<u32>) -> (r: bool)
    ensures r == tickable(locked, careful, balanced, aggressive)
{
    !locked && (careful.is_some() || balanced.is_some() || aggressive.is_some())
}

fn gate_passes(gate: Option<u32>, idle_h: u32) -> (r: bool)
    ensures r == passes(gate, idle_h)
{
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}

pub fn auto_tick(
    locked: bool,
    careful: Option<u32>,
    balanced: Option<u32>,
    aggressive: Option<u32>,
    idle_h: u32,
    level: Level,
) -> (r: bool)
    ensures r == ticks(locked, careful, balanced, aggressive, idle_h, level)
{
    if !can_tick(locked, careful, balanced, aggressive) {
        return false;
    }
    let (first, second, third) = match level {
        Level::None => (None, None, None),
        Level::Careful => (careful, None, None),
        Level::Balanced => (careful, balanced, None),
        Level::Aggressive => (careful, balanced, aggressive),
    };
    gate_passes(first, idle_h) || gate_passes(second, idle_h) || gate_passes(third, idle_h)
}

pub proof fn locked_never_ticks(
    careful: Option<u32>,
    balanced: Option<u32>,
    aggressive: Option<u32>,
    idle_h: u32,
    level: Level,
)
    ensures !ticks(true, careful, balanced, aggressive, idle_h, level)
{
}

pub proof fn higher_level_ticks_more(
    locked: bool,
    careful: Option<u32>,
    balanced: Option<u32>,
    aggressive: Option<u32>,
    idle_h: u32,
    lower: Level,
    higher: Level,
)
    requires
        rank(lower) <= rank(higher),
        ticks(locked, careful, balanced, aggressive, idle_h, lower),
    ensures ticks(locked, careful, balanced, aggressive, idle_h, higher)
{
}

/// A list-only or non-regenerable hint blocks its leaf.
pub fn blocks(list_only: bool, tier: &str) -> (r: bool)
    ensures r == (list_only || !is_regenerable(tier))
{
    list_only || !str_eq(tier, "regenerable")
}

fn str_eq(a: &str, b: &str) -> (r: bool)
    ensures r == (a@ == b@)
{
    let a_len = a.unicode_len();
    if a_len != b.unicode_len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a_len
        invariant
            a_len == a@.len(),
            a_len == b@.len(),
            i <= a_len,
            forall|j: int| 0 <= j < i ==> a@[j] == b@[j],
        decreases a_len - i,
    {
        if a.get_char(i) != b.get_char(i) {
            return false;
        }
        i += 1;
    }
    assert(a@ =~= b@);
    true
}

/// Gates in hours for careful, balanced and aggressive, and whether the tier locks the leaf.
pub fn gates(
    list_only: bool,
    tier: &str,
    untouched_days: Option<u32>,
    project_days: Option<u32>,
) -> (r: (Option<u32>, Option<u32>, Option<u32>, bool))
    ensures
        r.3 == (list_only || !is_regenerable(tier)),
        r.3 ==> r == (None::<u32>, None::<u32>, None::<u32>, true),
        !r.3 ==> r.2 == Some(1u32),
        (r.0.is_some() && r.1.is_some()) ==> r.1.unwrap() <= r.0.unwrap(),
        (!r.3 && untouched_days.is_some()) ==> r.0 == Some(hours(untouched_days.unwrap())),
        (!r.3 && untouched_days.is_none() && project_days.is_some()) ==>
            r.0.is_none() && r.1 == Some(hours(project_days.unwrap())),
        (!r.3 && untouched_days.is_none() && project_days.is_none()) ==>
            r.0.is_none() && r.1 == Some(24u32),
{
    if blocks(list_only, tier) {
        return (None, None, None, true);
    }
    if let Some(days) = untouched_days {
        let careful = days.saturating_mul(24);
        let balanced = 24.min(careful);
        return (Some(careful), Some(balanced), Some(1), false);
    }
    if let Some(days) = project_days {
        return (None, Some(days.saturating_mul(24)), Some(1), false);
    }
    (None, Some(24), Some(1), false)
}

} // verus!
