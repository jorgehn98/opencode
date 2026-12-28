//! Per-window ownership annotations of sessions (`Sessions.SetOwner`) and projects
//! (`Projects.SetOwner`), stored in `opencode_kernel::StateSlots` (zero `struct App` fields),
//! indexed by key for O(1) lookups and deterministic `plugin_id`-ordered badge selection. A
//! session's key is its id; a project's is its server and folder ([`project_key`]).

use std::collections::BTreeMap;

use opencode_kernel::Slot;
use opencode_kit::path::same_directory_key;
use opencode_kit::servers::ServerKey;
use opencode_plugin_spec::{ProjectOwnerSpec, SessionOwnerSpec};
use rustc_hash::FxHashMap;

use crate::App;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owner {
    pub vm: Option<u64>,
    pub hide_from_list: bool,
    pub icon: Option<String>,
    pub badge: Option<String>,
}

#[derive(Default)]
pub struct Owners {
    /// Monotonic revision bumped on every effective ownership change (tracked by nav cache stamps).
    pub version: u64,
    /// `session id or project key -> (plugin_id -> Owner)` so lookups are O(1) and badge order is deterministic.
    pub by_id: FxHashMap<String, BTreeMap<String, Owner>>,
}

impl Owners {
    fn bump(&mut self) {
        self.version = self.version.wrapping_add(1).max(1);
    }

    /// Approximate CPU-heap bytes retained by `by_id`.
    pub fn estimated_bytes(&self) -> usize {
        let mut total = self.by_id.capacity().saturating_mul(
            std::mem::size_of::<String>() + std::mem::size_of::<BTreeMap<String, Owner>>() + 1,
        );
        for (id, owners) in &self.by_id {
            total = total.saturating_add(id.capacity());
            for (pid, o) in owners {
                total = total
                    .saturating_add(pid.capacity())
                    .saturating_add(std::mem::size_of::<(String, Owner)>())
                    .saturating_add(o.icon.as_ref().map_or(0, String::capacity))
                    .saturating_add(o.badge.as_ref().map_or(0, String::capacity));
            }
        }
        total
    }
}

/// Kernel slot storing plugin session ownership metadata (`Sessions.SetOwner`).
pub static SESSION_OWNERS: Slot<Owners> = Slot::new();
/// The same for projects (`Projects.SetOwner`), which only use `hide_from_list`.
pub static PROJECT_OWNERS: Slot<Owners> = Slot::new();

/// Current monotonic revision of `SESSION_OWNERS` (0 when never written).
#[inline]
pub fn version(app: &App) -> u64 {
    app.kernel.slots.try_untracked(&SESSION_OWNERS).map_or(0, |s| s.version)
}

/// Current monotonic revision of `PROJECT_OWNERS` (0 when never written).
#[inline]
pub fn project_version(app: &App) -> u64 {
    app.kernel.slots.try_untracked(&PROJECT_OWNERS).map_or(0, |s| s.version)
}

pub fn set_owner(app: &mut App, plugin: &str, vm: Option<u64>, session_id: String, spec: Option<SessionOwnerSpec>) {
    let next = spec.map(|s| Owner {
        vm,
        hide_from_list: s.hide_from_list == Some(true),
        icon: s.icon.filter(|v| !v.is_empty()),
        badge: s.badge.filter(|v| !v.is_empty()),
    });
    if store(app, &SESSION_OWNERS, plugin, vm, session_id, next) {
        crate::plugin_host::bump();
    }
}

/// A project's mark covers one folder of one server, whatever project ids the folder gets.
fn project_key(server: &ServerKey, directory: &str) -> String {
    format!("{}\n{}", server.as_str(), same_directory_key(directory))
}

pub fn set_project_owner(app: &mut App, plugin: &str, vm: Option<u64>, server: &ServerKey, directory: &str, spec: Option<ProjectOwnerSpec>) {
    let next = spec.map(|s| Owner { vm, hide_from_list: s.hide_from_list == Some(true), ..Owner::default() });
    if store(app, &PROJECT_OWNERS, plugin, vm, project_key(server, directory), next) {
        projects_changed(app);
    }
}

/// Project lists are memoized on the projects cell's version.
fn projects_changed(app: &mut App) {
    rune::Tracked::touch(&app.projects);
    crate::plugin_host::bump();
}

/// Writes or clears (`next: None`) `plugin`'s annotation of `id`; true when something changed.
fn store(app: &mut App, key: &'static Slot<Owners>, plugin: &str, vm: Option<u64>, id: String, next: Option<Owner>) -> bool {
    // Reject queued updates emitted by a replaced or un-adopted VM generation.
    if let Some(expected_vm) = vm {
        let current = rune::Tracked::untracked(&app.plugins)
            .list
            .iter()
            .any(|p| p.manifest.id == plugin && p.half.adopted_vm.get() == Some(expected_vm));
        if !current {
            return false;
        }
    }
    if next.is_none()
        && app.kernel.slots.try_untracked(key).is_none_or(|slot| {
            slot.by_id.get(&id).is_none_or(|owners| !owners.contains_key(plugin))
        })
    {
        return false;
    }
    let slot = app.kernel.slots.get_mut(key);
    let changed = match next {
        None => {
            if let Some(owners) = slot.by_id.get_mut(&id) {
                let removed = owners.remove(plugin).is_some();
                if owners.is_empty() {
                    slot.by_id.remove(&id);
                }
                removed
            } else {
                false
            }
        }
        Some(next) => {
            let owners = slot.by_id.entry(id).or_default();
            if owners.get(plugin) == Some(&next) {
                false
            } else {
                owners.insert(plugin.to_owned(), next);
                true
            }
        }
    };
    if changed {
        slot.bump();
    }
    changed
}

pub fn reap_plugin(app: &mut App, plugin: &str, keep_vm: Option<u64>) {
    if reap(app, &SESSION_OWNERS, plugin, keep_vm) {
        crate::plugin_host::bump();
    }
    if reap(app, &PROJECT_OWNERS, plugin, keep_vm) {
        projects_changed(app);
    }
}

fn reap(app: &mut App, key: &'static Slot<Owners>, plugin: &str, keep_vm: Option<u64>) -> bool {
    let Some(slot) = app.kernel.slots.try_get_mut(key) else { return false };
    let mut changed = false;
    slot.by_id.retain(|_, owners| {
        if let Some(cur) = owners.get(plugin)
            && !(keep_vm.is_some() && cur.vm == keep_vm)
        {
            owners.remove(plugin);
            changed = true;
        }
        !owners.is_empty()
    });
    if changed {
        slot.bump();
    }
    changed
}

/// Returns true when any plugin owner marked `session_id` with `hideFromList: true`.
#[inline]
pub fn is_hidden(app: &App, session_id: &str) -> bool {
    hidden_in(app, &SESSION_OWNERS, session_id)
}

/// Returns true when any plugin owner marked `directory` of `server` with `hideFromList: true`.
pub fn is_project_hidden(app: &App, server: &ServerKey, directory: &str) -> bool {
    // Building the key allocates: not without a mark.
    app.kernel.slots.try_untracked(&PROJECT_OWNERS).is_some_and(|slot| !slot.by_id.is_empty())
        && hidden_in(app, &PROJECT_OWNERS, &project_key(server, directory))
}

fn hidden_in(app: &App, key: &'static Slot<Owners>, id: &str) -> bool {
    let Some(slot) = app.kernel.slots.try_untracked(key) else { return false };
    slot.by_id
        .get(id)
        .is_some_and(|owners| owners.values().any(|o| o.hide_from_list))
}

/// Returns the deterministic badge label (lowest lexicographic `plugin_id`) for `session_id`.
#[inline]
pub fn badge_of<'a>(app: &'a App, session_id: &str) -> Option<&'a str> {
    let slot = app.kernel.slots.try_untracked(&SESSION_OWNERS)?;
    slot.by_id
        .get(session_id)?
        .values()
        .find_map(|o| o.badge.as_deref())
}

/// Approximate retained bytes for memory breakdown.
pub fn estimated_bytes(app: &App) -> usize {
    [&SESSION_OWNERS, &PROJECT_OWNERS]
        .into_iter()
        .filter_map(|key| app.kernel.slots.try_untracked(key))
        .map(Owners::estimated_bytes)
        .sum()
}
