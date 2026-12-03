//! Which sync target each record is kept in on this device (ADR-0034), and what changes that.
//!
//! A top-level folder, or an account outside folders, is kept where the user placed it; with no
//! placement it follows the default target, the first one joined. Everything inside a folder
//! follows the folder. A record is written to the file of its target only.
//!
//! A sync round works on a [`Partition`]: the records of one target are moved out as a
//! [`VaultData`] of their own, merged with the file, and moved back. Nothing is copied, so no
//! secret exists twice.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::entries::EntryError;
use super::merge::{in_local_order, union};
use super::model::{Entry, EntryId, Folder, Placement, Tombstone, VaultData};
use super::rng::Rng;
use super::sync_file::SyncId;
use super::sync_state::SyncState;

/// What to do with a target's records on this device when the target is turned off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveRecords {
    /// They stay, and are kept on this device only.
    Keep,
    /// They are removed from this device. The file itself is left alone.
    Remove,
}

/// Answers which target a record belongs to; `None` is "this device only".
struct Resolver<'a> {
    data: &'a VaultData,
    default: Option<SyncId>,
}

impl Resolver<'_> {
    fn folder_exists(&self, id: EntryId) -> bool {
        self.data.folders.iter().any(|folder| folder.id == id)
    }

    fn target(&self, placement: Placement) -> Option<SyncId> {
        match placement {
            Placement::Local => None,
            Placement::Target(target) => (self.default == Some(target)
                || self.data.syncs.iter().any(|sync| sync.sync_id == target))
            .then_some(target),
        }
    }

    fn of_folder(&self, id: EntryId) -> Option<SyncId> {
        let mut current = id;
        for _ in 0..=self.data.folders.len() {
            if let Some(placement) = self.data.placements.get(&current) {
                return self.target(*placement);
            }
            let parent = self
                .data
                .folders
                .iter()
                .find(|folder| folder.id == current)
                .and_then(|folder| folder.parent)
                .filter(|parent| self.folder_exists(*parent));
            match parent {
                Some(parent) => current = parent,
                None => break,
            }
        }
        self.default
    }

    fn of_entry(&self, entry: &Entry) -> Option<SyncId> {
        if let Some(placement) = self.data.placements.get(&entry.id) {
            return self.target(*placement);
        }
        match entry.folder.filter(|folder| self.folder_exists(*folder)) {
            Some(folder) => self.of_folder(folder),
            None => self.default,
        }
    }

    /// Whether the user's own placement, or none at all, is what decides for this folder.
    fn folder_is_top(&self, folder: &Folder) -> bool {
        self.data.placements.contains_key(&folder.id)
            || folder
                .parent
                .is_none_or(|parent| !self.folder_exists(parent))
    }

    fn entry_is_top(&self, entry: &Entry) -> bool {
        self.data.placements.contains_key(&entry.id)
            || entry
                .folder
                .is_none_or(|folder| !self.folder_exists(folder))
    }
}

impl VaultData {
    /// The device's default target: the first one it joined.
    #[must_use]
    pub fn default_target(&self) -> Option<SyncId> {
        self.syncs.first().map(|sync| sync.sync_id)
    }

    #[must_use]
    pub fn sync_state(&self, target: SyncId) -> Option<&SyncState> {
        self.syncs.iter().find(|sync| sync.sync_id == target)
    }

    pub fn sync_state_mut(&mut self, target: SyncId) -> Option<&mut SyncState> {
        self.syncs.iter_mut().find(|sync| sync.sync_id == target)
    }

    /// Where a folder is kept; `None` means on this device only.
    #[must_use]
    pub fn target_of_folder(&self, folder: EntryId) -> Option<SyncId> {
        Resolver {
            data: self,
            default: self.default_target(),
        }
        .of_folder(folder)
    }

    pub(super) fn target_of_entry(&self, entry: &Entry) -> Option<SyncId> {
        Resolver {
            data: self,
            default: self.default_target(),
        }
        .of_entry(entry)
    }

    /// The accounts a join of `target` would compare with the file.
    pub(super) fn keys_of(&self, target: SyncId, default: Option<SyncId>) -> HashSet<EntryId> {
        let resolver = Resolver {
            data: self,
            default,
        };
        self.entries
            .iter()
            .filter(|entry| resolver.of_entry(entry) == Some(target))
            .map(|entry| entry.id)
            .collect()
    }

    /// Moves the records that belong to `target` out into a vault of their own. Deletion
    /// markers are copied to it, since an id says nothing about where it was kept. `default`
    /// is what records without a placement follow.
    pub(super) fn split_for(
        mut self,
        target: SyncId,
        default: Option<SyncId>,
    ) -> (Self, Partition) {
        let resolver = Resolver {
            data: &self,
            default,
        };
        let mine_entries: HashSet<EntryId> = self
            .entries
            .iter()
            .filter(|entry| resolver.of_entry(entry) == Some(target))
            .map(|entry| entry.id)
            .collect();
        let mine_folders: HashSet<EntryId> = self
            .folders
            .iter()
            .filter(|folder| resolver.of_folder(folder.id) == Some(target))
            .map(|folder| folder.id)
            .collect();
        let entry_order: Vec<EntryId> = self.entries.iter().map(|entry| entry.id).collect();
        let folder_order: Vec<EntryId> = self.folders.iter().map(|folder| folder.id).collect();

        let takes_unknown = default == Some(target);
        let (entries, other_entries) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| mine_entries.contains(&entry.id));
        let (folders, other_folders) = std::mem::take(&mut self.folders)
            .into_iter()
            .partition(|folder| mine_folders.contains(&folder.id));
        let view = Self {
            created_at: self.created_at,
            updated_at: self.updated_at,
            entries,
            folders,
            unknown_items: if takes_unknown {
                std::mem::take(&mut self.unknown_items)
            } else {
                Vec::new()
            },
            tombstones: self.tombstones.clone(),
            syncs: Vec::new(),
            placements: BTreeMap::new(),
            extra: self.extra.clone(),
        };
        self.entries = other_entries;
        self.folders = other_folders;
        let partition = Partition {
            rest: self,
            entry_order,
            folder_order,
            target,
            default,
            takes_unknown,
        };
        (view, partition)
    }

    fn contains_id(&self, id: EntryId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
            || self.folders.iter().any(|folder| folder.id == id)
            || self.tombstones.iter().any(|tombstone| tombstone.id == id)
    }

    pub(super) fn fresh_id(&self, rng: &mut dyn Rng) -> EntryId {
        loop {
            let id = EntryId::random(rng);
            if !self.contains_id(id) {
                return id;
            }
        }
    }

    fn forget_placements_of_missing_records(&mut self) {
        let present: HashSet<EntryId> = self
            .entries
            .iter()
            .map(|entry| entry.id)
            .chain(self.folders.iter().map(|folder| folder.id))
            .collect();
        self.placements.retain(|id, _| present.contains(id));
    }

    /// Keeps a top-level folder, with everything in it, in the file of `to`, or on this device
    /// only. A folder that has been in a file leaves it: it is recreated under new ids, with the
    /// same creation dates, and its old ids are recorded as deleted so that the old file's other
    /// devices drop it (ADR-0034).
    ///
    /// # Errors
    /// [`EntryError::NoFolder`], [`EntryError::NotTopLevel`] for a folder inside another, or
    /// [`EntryError::NoSuchTarget`].
    pub fn place_folder(
        &mut self,
        folder: EntryId,
        to: Placement,
        now_ms: i64,
        rng: &mut dyn Rng,
    ) -> Result<(), EntryError> {
        let found = self
            .folders
            .iter()
            .find(|candidate| candidate.id == folder)
            .ok_or(EntryError::NoFolder(folder))?;
        let resolver = Resolver {
            data: self,
            default: self.default_target(),
        };
        if found
            .parent
            .is_some_and(|parent| resolver.folder_exists(parent))
        {
            return Err(EntryError::NotTopLevel);
        }
        let destination = match to {
            Placement::Local => None,
            Placement::Target(target) => {
                if self.sync_state(target).is_none() {
                    return Err(EntryError::NoSuchTarget);
                }
                Some(target)
            }
        };
        let was_in_a_file = resolver
            .of_folder(folder)
            .is_some_and(|from| Some(from) != destination);
        if was_in_a_file {
            self.recreate_tree(folder, to, now_ms, rng);
        } else {
            self.placements.insert(folder, to);
        }
        Ok(())
    }

    fn recreate_tree(&mut self, root: EntryId, to: Placement, now_ms: i64, rng: &mut dyn Rng) {
        let tree = self.folder_tree(root);
        let in_tree = |entry: &Entry| entry.folder.is_some_and(|folder| tree.contains(&folder));
        let old_ids: Vec<EntryId> = tree
            .iter()
            .copied()
            .chain(
                self.entries
                    .iter()
                    .filter(|entry| in_tree(entry))
                    .map(|entry| entry.id),
            )
            .collect();
        let mut renamed: HashMap<EntryId, EntryId> = HashMap::new();
        for old in &old_ids {
            let fresh = loop {
                let candidate = self.fresh_id(rng);
                if !renamed.values().any(|taken| *taken == candidate) {
                    break candidate;
                }
            };
            renamed.insert(*old, fresh);
            self.tombstones.push(Tombstone {
                id: *old,
                deleted_at: now_ms,
            });
        }
        for folder in &mut self.folders {
            if let Some(fresh) = renamed.get(&folder.id) {
                folder.id = *fresh;
                folder.updated_at = now_ms;
                folder.parent = folder
                    .parent
                    .map(|parent| *renamed.get(&parent).unwrap_or(&parent));
            }
        }
        for entry in &mut self.entries {
            if let Some(fresh) = renamed.get(&entry.id) {
                entry.id = *fresh;
                entry.updated_at = now_ms;
                entry.folder = entry
                    .folder
                    .map(|folder| *renamed.get(&folder).unwrap_or(&folder));
            }
        }
        for old in &old_ids {
            self.placements.remove(old);
        }
        self.placements.insert(renamed[&root], to);
    }

    /// The folder and every folder inside it.
    pub(super) fn folder_tree(&self, root: EntryId) -> HashSet<EntryId> {
        let mut tree = HashSet::from([root]);
        loop {
            let before = tree.len();
            for folder in &self.folders {
                if folder.parent.is_some_and(|parent| tree.contains(&parent)) {
                    tree.insert(folder.id);
                }
            }
            if tree.len() == before {
                return tree;
            }
        }
    }

    /// Makes `target` the default: what records without a placement follow. Those that had
    /// followed the old default are placed there first, so nothing moves.
    ///
    /// # Errors
    /// [`EntryError::NoSuchTarget`].
    pub fn set_default_target(&mut self, target: SyncId) -> Result<(), EntryError> {
        let position = self
            .syncs
            .iter()
            .position(|sync| sync.sync_id == target)
            .ok_or(EntryError::NoSuchTarget)?;
        if let Some(old) = self.default_target().filter(|old| *old != target) {
            let resolver = Resolver {
                data: self,
                default: Some(old),
            };
            let unplaced: Vec<EntryId> = self
                .folders
                .iter()
                .filter(|folder| resolver.folder_is_top(folder))
                .map(|folder| folder.id)
                .chain(
                    self.entries
                        .iter()
                        .filter(|entry| resolver.entry_is_top(entry))
                        .map(|entry| entry.id),
                )
                .filter(|id| !self.placements.contains_key(id))
                .collect();
            for id in unplaced {
                self.placements.insert(id, Placement::Target(old));
            }
        }
        let state = self.syncs.remove(position);
        self.syncs.insert(0, state);
        Ok(())
    }

    /// Takes `target` out of the list and deals with its records as asked.
    pub fn leave_target(&mut self, target: SyncId, what: LeaveRecords) {
        let resolver = Resolver {
            data: self,
            default: self.default_target(),
        };
        let folders: Vec<(EntryId, bool)> = self
            .folders
            .iter()
            .filter(|folder| resolver.of_folder(folder.id) == Some(target))
            .map(|folder| (folder.id, resolver.folder_is_top(folder)))
            .collect();
        let entries: Vec<(EntryId, bool)> = self
            .entries
            .iter()
            .filter(|entry| resolver.of_entry(entry) == Some(target))
            .map(|entry| (entry.id, resolver.entry_is_top(entry)))
            .collect();
        match what {
            LeaveRecords::Keep => {
                for (id, is_top) in folders.into_iter().chain(entries) {
                    if is_top {
                        self.placements.insert(id, Placement::Local);
                    }
                }
            }
            LeaveRecords::Remove => {
                let doomed: HashSet<EntryId> =
                    folders.iter().chain(&entries).map(|(id, _)| *id).collect();
                self.entries.retain(|entry| !doomed.contains(&entry.id));
                self.folders.retain(|folder| !doomed.contains(&folder.id));
                self.forget_placements_of_missing_records();
            }
        }
        self.syncs.retain(|sync| sync.sync_id != target);
    }

    /// Adds a target, under a name no other target has: "Sync", then "Sync 2" and so on, if the
    /// name it has is taken.
    pub(super) fn add_target(&mut self, mut state: SyncState) {
        let wanted = state.name.clone();
        let mut number = 1;
        while self.syncs.iter().any(|sync| sync.name == state.name) {
            number += 1;
            state.name = format!("{wanted} {number}");
        }
        self.syncs.push(state);
    }

    /// Puts a new key set in the place of the old one; whatever was kept in the old file is
    /// kept in the new one.
    pub(super) fn replace_target(&mut self, old: SyncId, state: SyncState) {
        let new = state.sync_id;
        for placement in self.placements.values_mut() {
            if *placement == Placement::Target(old) {
                *placement = Placement::Target(new);
            }
        }
        match self.syncs.iter_mut().find(|sync| sync.sync_id == old) {
            Some(slot) => *slot = state,
            None => self.syncs.push(state),
        }
    }
}

/// The records that were not moved out, and what is needed to put the others back.
pub(super) struct Partition {
    rest: VaultData,
    entry_order: Vec<EntryId>,
    folder_order: Vec<EntryId>,
    target: SyncId,
    default: Option<SyncId>,
    takes_unknown: bool,
}

impl Partition {
    /// Puts `view`, after a merge, back with the rest. A record in `view` whose id the rest
    /// already holds is ignored: another target's records are never changed by this file.
    /// Records the file brought are placed in this target if they would not be kept there
    /// anyway (a folder or account outside the folders' targets).
    pub(super) fn rejoin(self, view: VaultData) -> VaultData {
        let Self {
            mut rest,
            entry_order,
            folder_order,
            target,
            default,
            takes_unknown,
        } = self;
        let foreign: HashSet<EntryId> = rest
            .entries
            .iter()
            .map(|entry| entry.id)
            .chain(rest.folders.iter().map(|folder| folder.id))
            .collect();
        let known: HashSet<EntryId> = entry_order.iter().chain(&folder_order).copied().collect();
        rest.entries.extend(
            view.entries
                .into_iter()
                .filter(|entry| !foreign.contains(&entry.id)),
        );
        rest.folders.extend(
            view.folders
                .into_iter()
                .filter(|folder| !foreign.contains(&folder.id)),
        );
        rest.entries = in_local_order(rest.entries, &entry_order, |entry| {
            (entry.id, entry.created_at)
        });
        rest.folders = in_local_order(rest.folders, &folder_order, |folder| {
            (folder.id, folder.created_at)
        });
        rest.tombstones = view
            .tombstones
            .into_iter()
            .filter(|tombstone| !foreign.contains(&tombstone.id))
            .collect();
        rest.created_at = view.created_at;
        rest.updated_at = view.updated_at;
        rest.extra = view.extra;
        if takes_unknown {
            rest.unknown_items = union(rest.unknown_items, view.unknown_items);
        }
        rest.place_newcomers(&known, target, default);
        rest.forget_placements_of_missing_records();
        rest
    }
}

impl VaultData {
    fn place_newcomers(
        &mut self,
        known: &HashSet<EntryId>,
        target: SyncId,
        default: Option<SyncId>,
    ) {
        let resolver = Resolver {
            data: self,
            default,
        };
        let strays: Vec<EntryId> = self
            .folders
            .iter()
            .filter(|folder| {
                !known.contains(&folder.id) && resolver.of_folder(folder.id) != Some(target)
            })
            .map(|folder| folder.id)
            .chain(
                self.entries
                    .iter()
                    .filter(|entry| {
                        !known.contains(&entry.id) && resolver.of_entry(entry) != Some(target)
                    })
                    .map(|entry| entry.id),
            )
            .collect();
        for id in strays {
            self.placements.insert(id, Placement::Target(target));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::merge::merge;
    use crate::vault::model::Extra;
    use crate::vault::test_support::{entry, id, sync_state};

    fn two_targets() -> (VaultData, SyncId, SyncId) {
        let mut data = VaultData::empty(0);
        let (mut private, mut work) = (sync_state("private"), sync_state("work"));
        private.sync_id = [1; 16];
        work.sync_id = [2; 16];
        let ids = (private.sync_id, work.sync_id);
        data.syncs = vec![private, work];
        (data, ids.0, ids.1)
    }

    #[test]
    fn a_file_cannot_change_a_record_kept_in_another_target() {
        let (mut data, private, work) = two_targets();
        let mut mine = entry(1);
        mine.account = "mine".into();
        data.entries.push(mine);
        data.placements.insert(id(1), Placement::Target(private));
        let mut theirs = entry(1);
        theirs.account = "edited-in-the-work-file".into();
        theirs.updated_at += 1_000;
        let mut remote = VaultData::empty(0);
        remote.entries.push(theirs);

        let (view, partition) = data.split_for(work, Some(private));
        let merged = merge(view, remote);
        let back = partition.rejoin(merged.data);

        assert_eq!(back.entries.len(), 1);
        assert_eq!(back.entries[0].account, "mine");
        assert_eq!(
            back.placements.get(&id(1)),
            Some(&Placement::Target(private))
        );
    }

    #[test]
    fn only_the_records_of_the_target_are_in_its_view_and_order_is_kept() {
        let (mut data, private, work) = two_targets();
        data.entries = vec![entry(1), entry(2), entry(3)];
        data.placements.insert(id(2), Placement::Target(work));

        let (view, partition) = data.split_for(work, Some(private));
        assert_eq!(view.entries.len(), 1);
        assert_eq!(view.entries[0].id, id(2));

        let back = partition.rejoin(view);
        let order: Vec<_> = back.entries.iter().map(|e| e.id).collect();
        assert_eq!(order, [id(1), id(2), id(3)]);
    }

    #[test]
    fn a_placement_pointing_to_a_target_that_is_gone_means_this_device_only() {
        let (mut data, _, _) = two_targets();
        data.entries = vec![entry(1)];
        data.placements.insert(id(1), Placement::Target([9; 16]));
        let resolver = Resolver {
            data: &data,
            default: data.default_target(),
        };
        assert_eq!(resolver.of_entry(&data.entries[0]), None);
    }

    #[test]
    fn a_folder_that_loops_through_its_parents_still_resolves() {
        let (mut data, private, _) = two_targets();
        let folder = |number: u8, parent: u8| Folder {
            id: id(number),
            name: "f".into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            parent: Some(id(parent)),
            created_at: 0,
            updated_at: 0,
            extra: Extra::new(),
        };
        data.folders = vec![folder(10, 11), folder(11, 10)];
        assert_eq!(data.target_of_folder(id(10)), Some(private));
    }
}
