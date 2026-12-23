//! FolderLens's own catalog. It measures folders on this Mac. It does not read Levo.
//!
//! Hints name a group, a tier, and day fields. Careful waits the full day count,
//! Balanced waits at most a day, and Aggressive waits an hour. A project day
//! field waits for Balanced. A regenerable hint with no day field waits a day,
//! then an hour. A parent folder absorbs a hinted child, so a total is counted
//! once. A path in a running command, or a listed tool that is running, stays locked.

#[path = "scan.rs"]
mod scan;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use vstd::prelude::*;

const MIN_GROUP_BYTES: u64 = 50_000_000;

verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    None,
    Careful,
    Balanced,
    Aggressive,
}

#[derive(Clone, Debug)]
pub struct Leaf {
    pub id: String,
    /// Full folder path. The tray shows the short name. Tests and the in-use check read this.
    pub path: String,
    pub name: String,
    pub detail: String,
    pub size_label: String,
    pub bytes: u64,
    pub idle_h: u32,
    pub careful: Option<u32>,
    pub balanced: Option<u32>,
    pub aggressive: Option<u32>,
    pub locked: bool,
}

} // verus!

#[derive(Clone, Debug)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// The scan's label. Review sums the leaves, so Measure folder again can change the total.
    #[allow(dead_code)]
    pub size_label: String,
    pub first: usize,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub groups: Vec<Group>,
    pub leaves: Vec<Leaf>,
    pub disk_total: u64,
    pub disk_free: u64,
    pub memory: u32,
    pub cpu: u32,
    pub checked: String,
    pub missing: bool,
}

verus! {

#[derive(Clone, Debug)]
struct Hint {
    id: String,
    group: String,
    label: String,
    tier: String,
    list_only: bool,
    untouched_days: Option<u32>,
    project_days: Option<u32>,
    processes: Vec<String>,
}

/// True when the hint is list-only or its tier is not `regenerable`.
spec fn blocks_spec(hint: Hint) -> bool {
    hint.list_only || hint.tier@ != "regenerable"@
}

/// A day count times 24, or `u32::MAX` when that product is larger.
spec fn sat_hours(days: u32) -> u32 {
    if days * 24 > u32::MAX { u32::MAX } else { (days * 24) as u32 }
}

} // verus!

#[derive(Clone, Debug)]
struct Row {
    path: String,
    bytes: u64,
    newest: Option<f64>,
    hint_ids: Vec<String>,
}

verus! {

/// True when a gate is `Some(h)` and the idle hours are at least `h`.
pub open spec fn gate_open(gate: Option<u32>, idle_h: u32) -> bool {
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}

/// The tick rule for one leaf at one level: the leaf can tick, and a gate the level reads is open.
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

/// Tells if a row can get a tick at all. Reads only `locked` and the three gates.
// TRUSTED: planning stub; the proof step removes external_body and proves this body against the contract.
#[verifier::external_body]
pub fn can_tick(leaf: &Leaf) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        // An unlocked item with at least one gate can tick.
        r == (!leaf.locked && (leaf.careful is Some || leaf.balanced is Some || leaf.aggressive is Some)),
{
    !leaf.locked && (leaf.careful.is_some() || leaf.balanced.is_some() || leaf.aggressive.is_some())
}

/// Tells if the chosen level ticks a row by default. The result is `ticks_at(leaf, level)`.
// TRUSTED: planning stub; the proof step removes external_body and proves this body against the contract.
#[verifier::external_body]
pub fn auto_tick(leaf: &Leaf, level: Level) -> (r: bool)
    ensures
        // A locked item never ticks.
        leaf.locked ==> !r,
        // Level None never ticks.
        level == Level::None ==> !r,
        // A level ticks a row only when the row can tick and a gate that the level reads is open.
        r == ticks_at(*leaf, level),
{
    if !can_tick(leaf) {
        return false;
    }
    // Verus can't read `[..].into_iter().flatten().any(..)`, so each level names the gates it reads.
    let idle = leaf.idle_h;
    match level {
        Level::None => false,
        Level::Careful => gate_open_at(leaf.careful, idle),
        Level::Balanced => gate_open_at(leaf.careful, idle) || gate_open_at(leaf.balanced, idle),
        Level::Aggressive => {
            gate_open_at(leaf.careful, idle)
                || gate_open_at(leaf.balanced, idle)
                || gate_open_at(leaf.aggressive, idle)
        }
    }
}

/// Tells if one gate is open: it is `Some(hours)` and the idle hours are at least `hours`.
fn gate_open_at(gate: Option<u32>, idle_h: u32) -> (r: bool)
    ensures
        r == gate_open(gate, idle_h),
{
    match gate {
        Some(hours) => idle_h >= hours,
        None => false,
    }
}

/// For one leaf, each higher level ticks every row a lower level ticks.
pub proof fn lemma_ticks_monotonic(leaf: Leaf)
    ensures
        // Ticks are monotonic from Careful to Balanced to Aggressive.
        ticks_at(leaf, Level::Careful) ==> ticks_at(leaf, Level::Balanced),
        ticks_at(leaf, Level::Balanced) ==> ticks_at(leaf, Level::Aggressive),
{
}

} // verus!

pub fn format_bytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1_000_000_000.0;
    if gb >= 10.0 {
        format!("{gb:.1} GB")
    } else if bytes >= 1_000_000_000 {
        format!("{gb:.2} GB")
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn load_live() -> Catalog {
    load_catalog(true)
}

pub fn refresh_live() -> Catalog {
    load_catalog(false)
}

fn load_catalog(use_cache: bool) -> Catalog {
    let Some(home) = std::env::var_os("HOME") else {
        return missing("Home is unset.");
    };
    let home = PathBuf::from(home);
    let (rows, hints) = scan::scan_root(&home, 1_000_000, true, use_cache);
    let updated = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let comm = run("ps", &["-ax", "-o", "comm="]).unwrap_or_default();
    let commands = run("ps", &["-ax", "-o", "command="]).unwrap_or_default();
    let listing = format!("{comm}\n{commands}");
    let mut catalog = assemble(&rows, &hints, updated, &listing);
    let (total, free) = disk_space();
    catalog.disk_total = total;
    catalog.disk_free = free;
    catalog.memory = memory_percent();
    catalog.cpu = cpu_percent();
    catalog.checked = index_age(updated);
    catalog.missing = false;
    catalog
}

pub fn pending() -> Catalog {
    missing("Scanning this Mac…")
}

fn missing(checked: &str) -> Catalog {
    Catalog {
        groups: Vec::new(),
        leaves: Vec::new(),
        disk_total: 0,
        disk_free: 0,
        memory: 0,
        cpu: 0,
        checked: checked.to_string(),
        missing: true,
    }
}

/// Synthetic data for window tests and explicitly labelled headless examples.
pub fn fixture() -> Catalog {
    let leaves = vec![
        leaf(
            "backups",
            "Backups and archives",
            true,
            0,
            [None, None, None],
            27_000_000_000,
        ),
        leaf(
            "build",
            "frontend-target",
            false,
            0,
            [None, Some(24), Some(1)],
            17_480_000_000,
        ),
        leaf(
            "logs",
            "Logs and crash reports",
            false,
            500,
            [Some(168), Some(24), Some(1)],
            5_700_000_000,
        ),
        leaf(
            "toolchains",
            "mise node 26.13.0",
            true,
            3,
            [None, None, None],
            10_830_000_000,
        ),
        leaf(
            "deps",
            "acx node_modules",
            false,
            2,
            [None, Some(24), Some(1)],
            3_300_000_000,
        ),
        leaf(
            "cache-held",
            "smolvm",
            true,
            1,
            [None, None, None],
            17_000_000_000,
        ),
        leaf(
            "spotify",
            "Spotify cache",
            false,
            48,
            [None, Some(24), Some(1)],
            709_000_000,
        ),
    ];
    let groups = vec![
        group("backups", "Backups and archives", 0, 1),
        group("build", "Build output", 1, 1),
        group("logs", "Logs and crash reports", 2, 1),
        group("toolchains", "Toolchains and SDKs", 3, 1),
        group("deps", "Project dependencies", 4, 1),
        group("caches", "App caches", 5, 2),
    ];
    Catalog {
        groups,
        leaves,
        disk_total: 494_350_000_000,
        disk_free: 84_900_000_000,
        memory: 79,
        cpu: 30,
        checked: "Indexed for the test".to_string(),
        missing: false,
    }
}

fn leaf(
    id: &str,
    name: &str,
    locked: bool,
    idle_h: u32,
    [careful, balanced, aggressive]: [Option<u32>; 3],
    bytes: u64,
) -> Leaf {
    Leaf {
        id: id.to_string(),
        path: format!("/fixture/{id}"),
        name: name.to_string(),
        detail: if locked {
            "FolderLens leaves this".to_string()
        } else {
            format!("idle {idle_h} h")
        },
        size_label: format_bytes(bytes),
        bytes,
        idle_h,
        careful: if locked { None } else { careful },
        balanced: if locked { None } else { balanced },
        aggressive: if locked { None } else { aggressive },
        locked,
    }
}

fn group(id: &str, name: &str, first: usize, count: usize) -> Group {
    Group {
        id: id.to_string(),
        name: name.to_string(),
        size_label: String::new(),
        first,
        count,
    }
}

fn assemble(rows: &[Row], hints: &HashMap<String, Hint>, updated: f64, commands: &str) -> Catalog {
    let mut chosen: Vec<(Row, Hint)> = Vec::new();
    for row in rows {
        if let Some(hint) = choose_hint(&row.hint_ids, hints) {
            chosen.push((row.clone(), hint));
        }
    }
    chosen.sort_by_key(|(row, _)| row.path.matches('/').count());
    let mut kept: Vec<(Row, Hint, bool)> = Vec::new();
    let mut kept_paths: Vec<String> = Vec::new();
    for (row, hint) in chosen {
        if ancestor_kept(&row.path, &kept_paths) {
            continue;
        }
        let held = command_uses(commands, &row.path) || tool_running(&hint, commands);
        kept_paths.push(row.path.clone());
        kept.push((row, hint, held));
    }

    let mut by_group: HashMap<String, Vec<Leaf>> = HashMap::new();
    for (row, hint, held) in kept {
        let (careful, balanced, aggressive, tier_locked) = gates(&hint);
        let locked = held || tier_locked;
        let idle_h = idle_hours(row.newest, updated);
        let name = leaf_name(&hint.label, &row.path);
        let detail = if held {
            format!("In use · {}", idle_phrase(idle_h))
        } else if tier_locked {
            format!("FolderLens leaves this · {}", idle_phrase(idle_h))
        } else {
            idle_phrase(idle_h)
        };
        by_group.entry(hint.group.clone()).or_default().push(Leaf {
            id: String::new(),
            path: row.path,
            name,
            detail,
            size_label: format_bytes(row.bytes),
            bytes: row.bytes,
            idle_h,
            careful: if locked { None } else { careful },
            balanced: if locked { None } else { balanced },
            aggressive: if locked { None } else { aggressive },
            locked,
        });
    }

    let mut names: Vec<String> = by_group.keys().cloned().collect();
    names.sort_by_key(|name| {
        let bytes: u64 = by_group[name].iter().map(|leaf| leaf.bytes).sum();
        std::cmp::Reverse(bytes)
    });

    let mut groups = Vec::new();
    let mut leaves = Vec::new();
    for name in names {
        let mut items = by_group.remove(&name).unwrap_or_default();
        items.sort_by_key(|leaf| std::cmp::Reverse(leaf.bytes));
        let bytes: u64 = items.iter().map(|leaf| leaf.bytes).sum();
        if bytes < MIN_GROUP_BYTES {
            continue;
        }
        let first = leaves.len();
        let count = items.len();
        for leaf in &mut items {
            leaf.id = format!("u{}", leaves.len());
            leaves.push(leaf.clone());
        }
        let id = format!("g{}", groups.len());
        groups.push(Group {
            id,
            name: name.clone(),
            size_label: format_bytes(bytes),
            first,
            count,
        });
    }
    // ids were assigned with a running length before push; fix them to the final index.
    for (index, leaf) in leaves.iter_mut().enumerate() {
        leaf.id = format!("u{index}");
    }
    Catalog {
        groups,
        leaves,
        disk_total: 0,
        disk_free: 0,
        memory: 0,
        cpu: 0,
        checked: String::new(),
        missing: false,
    }
}

fn choose_hint(ids: &[String], hints: &HashMap<String, Hint>) -> Option<Hint> {
    let known: Vec<&Hint> = ids.iter().filter_map(|id| hints.get(id)).collect();
    if known.is_empty() {
        return None;
    }
    // A non-regenerable or list-only hint wins, so a leftover parent stays locked.
    let locked: Vec<&Hint> = known.iter().copied().filter(|hint| blocks(hint)).collect();
    let pool: Vec<&Hint> = if locked.is_empty() { known } else { locked };
    // Prefer a named hint over the broad "every cache folder" rule when both match.
    let pick = pool
        .iter()
        .copied()
        .find(|hint| hint.id != "user-caches")
        .or_else(|| pool.first().copied())?;
    Some(pick.clone())
}

verus! {

/// Tells if a hint is blocked: list-only, or a tier other than `regenerable`.
// TRUSTED: vstd has no spec for comparing a String with a &str, so Verus can't check this body (a probe of
// `r == (tier@ != "regenerable"@)` fails its postcondition); the body is one boolean expression the tests cover.
#[verifier::external_body]
fn blocks(hint: &Hint) -> (r: bool)
    ensures
        // Note: the hint is blocked exactly when it is list-only or its tier is not regenerable.
        r == blocks_spec(*hint),
{
    hint.list_only || hint.tier != "regenerable"
}

} // verus!

fn tool_running(hint: &Hint, listing: &str) -> bool {
    hint.processes
        .iter()
        .any(|name| process_listed(listing, name))
}

fn process_listed(listing: &str, name: &str) -> bool {
    listing.lines().any(|line| {
        let line = line.trim();
        let base = line.rsplit('/').next().unwrap_or(line);
        let base = base.split_whitespace().next().unwrap_or(base);
        base.eq_ignore_ascii_case(name)
    })
}

verus! {

/// Turns one hint into its Careful, Balanced and Aggressive gates, and true when the hint is blocked.
// TRUSTED: planning stub; the proof step removes external_body and proves this body against the contract.
#[verifier::external_body]
fn gates(hint: &Hint) -> (r: (Option<u32>, Option<u32>, Option<u32>, bool))
    ensures
        // A blocked hint gets no gates.
        blocks_spec(*hint) ==> r == (None::<u32>, None::<u32>, None::<u32>, true),
        // An open hint gets an Aggressive gate of one hour and is not marked locked.
        !blocks_spec(*hint) ==> r.2 == Some(1u32) && !r.3,
        // Balanced waits no longer than Careful.
        (r.0, r.1) matches (Some(careful), Some(balanced)) ==> balanced <= careful,
        // A day count becomes its hours, saturated at u32::MAX.
        !blocks_spec(*hint) && hint.untouched_days is Some ==> r.0 == Some(sat_hours(hint.untouched_days->0))
            && r.1 == Some(if sat_hours(hint.untouched_days->0) < 24 { sat_hours(hint.untouched_days->0) } else { 24u32 }),
        !blocks_spec(*hint) && hint.untouched_days is None && hint.project_days is Some ==> r.0 is None
            && r.1 == Some(sat_hours(hint.project_days->0)),
        // An open hint with no day field waits 24 hours for Balanced.
        !blocks_spec(*hint) && hint.untouched_days is None && hint.project_days is None ==> r.0 is None
            && r.1 == Some(24u32),
{
    if blocks(hint) {
        return (None, None, None, true);
    }
    if let Some(days) = hint.untouched_days {
        let careful = days.saturating_mul(24);
        let balanced = 24.min(careful);
        return (Some(careful), Some(balanced), Some(1), false);
    }
    if let Some(days) = hint.project_days {
        return (None, Some(days.saturating_mul(24)), Some(1), false);
    }
    (None, Some(24), Some(1), false)
}

} // verus!

fn ancestor_kept(path: &str, kept: &[String]) -> bool {
    let mut parent = parent_path(path);
    while let Some(dir) = parent {
        if kept.iter().any(|kept_path| kept_path == &dir) {
            return true;
        }
        parent = parent_path(&dir);
    }
    false
}

fn parent_path(path: &str) -> Option<String> {
    let dir = Path::new(path).parent()?.to_string_lossy().to_string();
    if dir.is_empty() || dir == "/" {
        None
    } else {
        Some(dir)
    }
}

fn command_uses(commands: &str, path: &str) -> bool {
    if path.len() < 8 {
        return false;
    }
    let bytes = commands.as_bytes();
    let mut start = 0;
    while let Some(found) = commands[start..].find(path) {
        let at = start + found;
        let after = at + path.len();
        let before_ok = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        let after_ok = after >= bytes.len()
            || matches!(
                bytes[after],
                b'/' | b' ' | b'\n' | b'\t' | b'"' | b'\'' | b'\\' | b')'
            );
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
    }
    false
}

fn idle_hours(newest: Option<f64>, updated: f64) -> u32 {
    let Some(newest) = newest else { return 0 };
    ((updated - newest).max(0.0) / 3600.0) as u32
}

fn idle_phrase(hours: u32) -> String {
    if hours < 1 {
        "used under an hour ago".to_string()
    } else if hours < 48 {
        format!("used {hours} h ago")
    } else if hours < 24 * 14 {
        format!("used {} d ago", hours / 24)
    } else {
        format!("used {} wk ago", hours / (24 * 7))
    }
}

fn leaf_name(label: &str, path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    if base == "node_modules" || base == "target" || base == "data" || base == "src" {
        path.rsplit('/').nth(1).unwrap_or(base).to_string()
    } else if label == "App caches"
        || label == "Leftovers of removed apps"
        || label == "Containers of removed apps"
    {
        base.to_string()
    } else {
        label.to_string()
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn disk_space() -> (u64, u64) {
    let text = run("diskutil", &["info", "/"]).unwrap_or_default();
    let total = bytes_after(&text, "Container Total Space");
    let free = bytes_after(&text, "Container Free Space");
    (total.unwrap_or(0), free.unwrap_or(0))
}

fn bytes_after(text: &str, label: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.contains(label))?;
    let start = line.find('(')? + 1;
    let end = line[start..].find(" Bytes")?;
    line[start..start + end].trim().parse().ok()
}

fn memory_percent() -> u32 {
    let total: u64 = run("sysctl", &["-n", "hw.memsize"])
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0);
    let stat = run("vm_stat", &[]).unwrap_or_default();
    let page = stat
        .lines()
        .find_map(|line| line.split("page size of ").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(16384);
    let mut pages = 0_u64;
    for name in [
        "Pages free",
        "Pages inactive",
        "Pages speculative",
        "Pages purgeable",
    ] {
        pages += vm_pages(&stat, name);
    }
    if total == 0 {
        return 0;
    }
    let available = pages.saturating_mul(page).min(total);
    (((total - available) as f64 / total as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u32
}

fn vm_pages(stat: &str, name: &str) -> u64 {
    stat.lines()
        .find(|line| line.trim_start().starts_with(name))
        .and_then(|line| line.split(':').nth(1))
        .map(|rest| rest.trim().trim_end_matches('.').replace('.', ""))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// Mach host CPU ticks. user, system, idle, nice. A one-second delta is the gauge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTicks {
    pub user: u32,
    pub system: u32,
    pub idle: u32,
    pub nice: u32,
}

pub fn cpu_delta(before: CpuTicks, after: CpuTicks) -> Option<u32> {
    let user = after.user.wrapping_sub(before.user) as u64;
    let system = after.system.wrapping_sub(before.system) as u64;
    let idle = after.idle.wrapping_sub(before.idle) as u64;
    let nice = after.nice.wrapping_sub(before.nice) as u64;
    let total = user + system + idle + nice;
    if total == 0 {
        return None;
    }
    let busy = user + system + nice;
    Some(
        ((busy as f64 / total as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u32,
    )
}

pub fn cpu_ticks() -> Option<CpuTicks> {
    let mut ticks = [0_u32; 4];
    let mut count = 4_u32;
    let rc = unsafe {
        host_statistics(
            host_port(),
            HOST_CPU_LOAD_INFO,
            ticks.as_mut_ptr(),
            &mut count,
        )
    };
    if rc != 0 || count < 4 {
        return None;
    }
    Some(CpuTicks {
        user: ticks[0],
        system: ticks[1],
        idle: ticks[2],
        nice: ticks[3],
    })
}

fn host_port() -> u32 {
    static PORT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *PORT.get_or_init(|| unsafe { mach_host_self() })
}

const HOST_CPU_LOAD_INFO: i32 = 3;

unsafe extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics(host: u32, flavor: i32, info: *mut u32, count: *mut u32) -> i32;
}

fn cpu_percent() -> u32 {
    let Some(before) = cpu_ticks() else {
        return 0;
    };
    std::thread::sleep(std::time::Duration::from_millis(200));
    let Some(after) = cpu_ticks() else {
        return 0;
    };
    cpu_delta(before, after).unwrap_or(0)
}

pub fn memory_now() -> u32 {
    memory_percent()
}

/// Measure one folder again and return its allocated size. Slow; call it from a worker.
pub fn measure(path: &str) -> u64 {
    scan::measure(Path::new(path)).0
}

fn index_age(updated: f64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(updated);
    let age = (now - updated).max(0.0);
    if age < 90.0 {
        "Scanned just now".to_string()
    } else if age < 3600.0 {
        format!("Scanned {} min ago", (age / 60.0) as u32)
    } else if age < 86_400.0 {
        format!("Scanned {} h ago", (age / 3600.0) as u32)
    } else {
        format!("Scanned {} d ago", (age / 86_400.0) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hint(
        id: &str,
        group: &str,
        tier: &str,
        list_only: bool,
        untouched: Option<u32>,
        project: Option<u32>,
    ) -> (String, Hint) {
        (
            id.to_string(),
            Hint {
                id: id.to_string(),
                group: group.to_string(),
                label: id.to_string(),
                tier: tier.to_string(),
                list_only,
                untouched_days: untouched,
                project_days: project,
                processes: Vec::new(),
            },
        )
    }

    #[test]
    fn a_parent_absorbs_its_child_and_a_running_path_stays_locked() {
        let hints = HashMap::from([
            hint(
                "user-caches",
                "App caches",
                "regenerable",
                false,
                None,
                None,
            ),
            hint(
                "logs",
                "Logs and crash reports",
                "regenerable",
                false,
                Some(7),
                None,
            ),
        ]);
        let rows = vec![
            Row {
                path: "/Users/a/Library/Caches/vm".into(),
                bytes: 60_000_000,
                newest: Some(1_000.0),
                hint_ids: vec!["user-caches".into()],
            },
            Row {
                path: "/Users/a/Library/Caches/vm/disk".into(),
                bytes: 50_000_000,
                newest: Some(1_000.0),
                hint_ids: vec!["user-caches".into()],
            },
            Row {
                path: "/Users/a/Library/Logs/app".into(),
                bytes: 50_000_000,
                newest: Some(0.0),
                hint_ids: vec!["logs".into()],
            },
        ];
        // 7 days is 168 h. The index is a week and an hour newer than the log folder.
        let catalog = assemble(
            &rows,
            &hints,
            (168 * 3600 + 3600) as f64,
            "/opt/smolvm /Users/a/Library/Caches/vm/boot\n",
        );
        assert!(catalog
            .leaves
            .iter()
            .all(|leaf| leaf.path != "/Users/a/Library/Caches/vm/disk"));
        let vm = catalog
            .leaves
            .iter()
            .find(|leaf| leaf.path.ends_with("/vm"))
            .unwrap();
        assert!(vm.locked);
        assert!(!can_tick(vm));
        let logs = catalog
            .leaves
            .iter()
            .find(|leaf| leaf.path.ends_with("/app"))
            .unwrap();
        assert_eq!(logs.careful, Some(168));
        assert!(auto_tick(logs, Level::Careful));
        assert!(!auto_tick(logs, Level::None));
    }

    #[test]
    fn cpu_delta_is_the_busy_share_of_new_ticks() {
        let before = CpuTicks {
            user: 10,
            system: 5,
            idle: 80,
            nice: 5,
        };
        let after = CpuTicks {
            user: 20,
            system: 15,
            idle: 150,
            nice: 5,
        };
        // 20 busy ticks out of 90 new ticks.
        assert_eq!(cpu_delta(before, after), Some(22));
        assert_eq!(cpu_delta(before, before), None);
    }

    #[test]
    fn this_mac_reports_cpu_ticks() {
        let before = cpu_ticks().expect("host_statistics");
        std::thread::sleep(std::time::Duration::from_millis(50));
        let after = cpu_ticks().expect("host_statistics");
        assert!(cpu_delta(before, after).is_some());
    }

    #[test]
    fn project_days_wait_for_balanced_and_a_fresh_build_waits() {
        let hints = HashMap::from([
            hint(
                "node-modules",
                "Project dependencies",
                "regenerable",
                false,
                None,
                Some(14),
            ),
            hint(
                "cargo-target",
                "Build output",
                "regenerable",
                false,
                None,
                None,
            ),
            hint("rustup", "Toolchains and SDKs", "costly", true, None, None),
        ]);
        let rows = vec![
            Row {
                path: "/Users/a/app/node_modules".into(),
                bytes: 80_000_000,
                newest: Some(0.0),
                hint_ids: vec!["node-modules".into()],
            },
            Row {
                path: "/Users/a/app/target".into(),
                bytes: 80_000_000,
                newest: Some(9_000.0),
                hint_ids: vec!["cargo-target".into()],
            },
            Row {
                path: "/Users/a/.rustup/toolchains/stable".into(),
                bytes: 80_000_000,
                newest: Some(0.0),
                hint_ids: vec!["rustup".into()],
            },
        ];
        // The project has been idle for 20 days. The build folder was written 2 hours ago.
        let updated = 20.0 * 24.0 * 3600.0;
        let mut rows = rows;
        rows[1].newest = Some(updated - 2.0 * 3600.0);
        let catalog = assemble(&rows, &hints, updated, "");
        let deps = catalog
            .leaves
            .iter()
            .find(|leaf| leaf.path.ends_with("node_modules"))
            .unwrap();
        assert_eq!(deps.balanced, Some(14 * 24));
        assert!(deps.careful.is_none());
        assert!(!auto_tick(deps, Level::Careful));
        assert!(auto_tick(deps, Level::Balanced));
        let build = catalog
            .leaves
            .iter()
            .find(|leaf| leaf.path.ends_with("target"))
            .unwrap();
        // No day field: balanced waits 24 h, aggressive waits 1 h. Idle is 2 h.
        assert!(auto_tick(build, Level::Aggressive));
        assert!(!auto_tick(build, Level::Balanced));
        let toolchain = catalog
            .leaves
            .iter()
            .find(|leaf| leaf.path.contains("toolchains"))
            .unwrap();
        assert!(toolchain.locked);
        assert!(!auto_tick(toolchain, Level::Aggressive));
    }
}

#[cfg(test)]
mod spots {
    use super::*;
    use vstd::pervasive::runtime_assert;
    #[allow(unused_imports)]
    use vstd::prelude::*;

    verus! {

    /// Builds a leaf with the given flag, idle hours and gates. The text fields are empty.
    fn make_leaf(locked: bool, idle_h: u32, careful: Option<u32>, balanced: Option<u32>, aggressive: Option<u32>) -> (leaf: Leaf)
        ensures
            leaf.locked == locked,
            leaf.idle_h == idle_h,
            leaf.careful == careful,
            leaf.balanced == balanced,
            leaf.aggressive == aggressive,
    {
        Leaf {
            id: String::new(),
            path: String::new(),
            name: String::new(),
            detail: String::new(),
            size_label: String::new(),
            bytes: 0,
            idle_h,
            careful,
            balanced,
            aggressive,
            locked,
        }
    }

    /// Builds a hint with tier `regenerable` or `costly`, and the given day fields.
    fn make_hint(regenerable: bool, list_only: bool, untouched_days: Option<u32>, project_days: Option<u32>) -> (hint: Hint)
        ensures
            blocks_spec(hint) == (list_only || !regenerable),
            hint.untouched_days == untouched_days,
            hint.project_days == project_days,
    {
        proof {
            reveal_strlit("regenerable");
            reveal_strlit("costly");
        }
        Hint {
            id: String::new(),
            group: String::new(),
            label: String::new(),
            tier: if regenerable { String::from_str("regenerable") } else { String::from_str("costly") },
            list_only,
            untouched_days,
            project_days,
            processes: Vec::new(),
        }
    }

    /// pdd_spot: an unlocked row with no gate can't tick.
    #[test]
    fn spot_no_gate_no_tick() {
        let leaf = make_leaf(false, 500, None, None, None);
        runtime_assert(!can_tick(&leaf));
    }

    /// pdd_spot: idle hours equal to the Careful gate tick at Careful.
    #[test]
    fn spot_gate_boundary() {
        let leaf = make_leaf(false, 24, Some(24), None, None);
        runtime_assert(auto_tick(&leaf, Level::Careful));
    }

    /// pdd_refute: one hour short of the gate does not tick.
    #[cfg(pdd_refute = "gate_off_by_one")]
    #[test]
    fn refuted_gate_off_by_one() {
        let leaf = make_leaf(false, 23, Some(24), None, None);
        runtime_assert(auto_tick(&leaf, Level::Careful));
    }

    /// pdd_refute: a row that Balanced ticks is also ticked by Aggressive.
    #[cfg(pdd_refute = "monotonic_drop")]
    #[test]
    fn refuted_monotonic_drop() {
        let leaf = make_leaf(false, 30, Some(336), Some(24), Some(1));
        runtime_assert(auto_tick(&leaf, Level::Balanced) && !auto_tick(&leaf, Level::Aggressive));
    }

    /// pdd_spot: a regenerable list-only hint is still blocked.
    #[test]
    fn spot_list_only_blocks() {
        let hint = make_hint(true, true, Some(7), None);
        let (careful, balanced, aggressive, locked) = gates(&hint);
        runtime_assert(careful.is_none() && balanced.is_none() && aggressive.is_none() && locked);
    }

    /// pdd_spot: seven untouched days wait 168 hours for Careful and 24 for Balanced.
    #[test]
    fn spot_untouched_seven_days() {
        let hint = make_hint(true, false, Some(7), None);
        let (careful, balanced, aggressive, locked) = gates(&hint);
        match (careful, balanced, aggressive) {
            (Some(c), Some(b), Some(a)) => runtime_assert(c == 168 && b == 24 && a == 1 && !locked),
            _ => runtime_assert(false),
        }
    }

    /// pdd_refute: with zero untouched days, Balanced does not wait longer than Careful.
    #[cfg(pdd_refute = "balanced_over_careful")]
    #[test]
    fn refuted_balanced_over_careful() {
        let hint = make_hint(true, false, Some(0), None);
        let (careful, balanced, _, _) = gates(&hint);
        match (careful, balanced) {
            (Some(c), Some(b)) => runtime_assert(c == 0 && b == 24),
            _ => runtime_assert(false),
        }
    }

    /// pdd_spot: a very large day count saturates at u32::MAX hours.
    #[test]
    fn spot_days_saturate() {
        let hint = make_hint(true, false, Some(200_000_000), None);
        let (careful, balanced, aggressive, locked) = gates(&hint);
        match (careful, balanced, aggressive) {
            (Some(c), Some(b), Some(a)) => runtime_assert(c == 4_294_967_295 && b == 24 && a == 1 && !locked),
            _ => runtime_assert(false),
        }
    }


    /// pdd_spot: a locked row with open gates can't tick at any level.
    #[test]
    fn spot_locked_no_tick() {
        let leaf = make_leaf(true, 500, Some(24), Some(24), Some(1));
        runtime_assert(!can_tick(&leaf));
        runtime_assert(!auto_tick(&leaf, Level::Aggressive));
    }

    /// pdd_refute: a locked row can't tick.
    #[cfg(pdd_refute = "locked_ticks")]
    #[test]
    fn refuted_locked_ticks() {
        let leaf = make_leaf(true, 500, Some(24), Some(24), Some(1));
        runtime_assert(can_tick(&leaf));
    }

    /// pdd_spot: a row with only an Aggressive gate can tick, and only Aggressive ticks it.
    #[test]
    fn spot_aggressive_only_gate() {
        let leaf = make_leaf(false, 5, None, None, Some(1));
        runtime_assert(can_tick(&leaf));
        runtime_assert(auto_tick(&leaf, Level::Aggressive));
        runtime_assert(!auto_tick(&leaf, Level::Balanced));
    }

    /// pdd_spot: an open gate that the level does not read does not tick the row.
    #[test]
    fn spot_unread_gate_ignored() {
        let leaf = make_leaf(false, 500, None, Some(24), None);
        runtime_assert(!auto_tick(&leaf, Level::Careful));
        runtime_assert(auto_tick(&leaf, Level::Balanced));
    }

    /// pdd_spot: the smallest day count whose hours pass u32::MAX saturates.
    #[test]
    fn spot_days_saturate_edge() {
        let hint = make_hint(true, false, Some(178_956_971), None);
        let (careful, _, _, _) = gates(&hint);
        match careful {
            Some(c) => runtime_assert(c == 4_294_967_295),
            None => runtime_assert(false),
        }
    }

    /// pdd_refute: seven untouched days don't give Careful a 24-hour gate.
    #[cfg(pdd_refute = "untouched_careful_day")]
    #[test]
    fn refuted_untouched_careful_day() {
        let hint = make_hint(true, false, Some(7), None);
        let (careful, _, _, _) = gates(&hint);
        match careful {
            Some(c) => runtime_assert(c == 24),
            None => runtime_assert(false),
        }
    }

    /// pdd_spot: fourteen project days wait 336 hours for Balanced, with no Careful gate.
    #[test]
    fn spot_project_fourteen_days() {
        let hint = make_hint(true, false, None, Some(14));
        let (careful, balanced, aggressive, locked) = gates(&hint);
        match (balanced, aggressive) {
            (Some(b), Some(a)) => runtime_assert(careful.is_none() && b == 336 && a == 1 && !locked),
            _ => runtime_assert(false),
        }
    }

    /// pdd_refute: fourteen project days don't give Balanced a 24-hour gate.
    #[cfg(pdd_refute = "project_balanced_day")]
    #[test]
    fn refuted_project_balanced_day() {
        let hint = make_hint(true, false, None, Some(14));
        let (_, balanced, _, _) = gates(&hint);
        match balanced {
            Some(b) => runtime_assert(b == 24),
            None => runtime_assert(false),
        }
    }

    } // verus!
}
