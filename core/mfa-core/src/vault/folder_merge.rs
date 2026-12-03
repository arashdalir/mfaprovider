//! Merging one folder into another (ADR-0039). Nothing here compares secrets for anyone to see:
//! it only says which accounts hold the same one.

use std::collections::{HashMap, HashSet};

use super::entries::EntryError;
use super::model::{Entry, EntryId, Folder, Tombstone, VaultData};
use super::rng::Rng;

/// What merging one folder into another would do.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FolderMergePlan {
    /// Accounts that leave the merged-away folder or one inside it.
    pub accounts_moved: usize,
    /// Copies equal to a kept account in everything; the merge deletes them.
    pub identical: Vec<EntryId>,
    /// Accounts with the same type, secret and parameters that differ in what the person sees.
    /// The one to keep by default comes first; all of them stay unless the person says otherwise.
    pub similar: Vec<Vec<EntryId>>,
}

/// Which folders disappear into which, and which only get another parent.
struct Shape {
    merged: HashMap<EntryId, EntryId>,
    reparented: Vec<(EntryId, EntryId)>,
}

impl VaultData {
    /// # Errors
    /// [`EntryError::NoFolder`], or [`EntryError::FolderCycle`] if `into` is `source` or inside it.
    pub fn plan_folder_merge(
        &self,
        source: EntryId,
        into: EntryId,
    ) -> Result<FolderMergePlan, EntryError> {
        let shape = self.merge_shape(source, into)?;
        let accounts_moved = self
            .entries
            .iter()
            .filter(|entry| entry.folder.is_some_and(|f| shape.merged.contains_key(&f)))
            .count();
        let mut plan = FolderMergePlan {
            accounts_moved,
            ..FolderMergePlan::default()
        };
        for mut group in self.same_secret_groups(&shape) {
            group.sort_by_key(|entry| (entry.created_at, *entry.id.as_bytes()));
            let mut distinct: Vec<&Entry> = Vec::new();
            for entry in group {
                if distinct.iter().any(|kept| looks_the_same(kept, entry)) {
                    plan.identical.push(entry.id);
                } else {
                    distinct.push(entry);
                }
            }
            if distinct.len() > 1 {
                plan.similar
                    .push(distinct.iter().map(|entry| entry.id).collect());
            }
        }
        Ok(plan)
    }

    /// Moves everything in `source` into `into`, deletes `source`, the identical copies and the
    /// accounts in `drop`. A record that leaves a sync file by moving gets a new id and the old
    /// one a deletion marker, as when a folder is placed elsewhere (ADR-0034).
    ///
    /// # Errors
    /// As [`VaultData::plan_folder_merge`]; [`EntryError::NotADuplicate`] if `drop` names an
    /// account the plan does not offer, or every account of one group.
    pub fn merge_folders(
        &mut self,
        source: EntryId,
        into: EntryId,
        drop: &[EntryId],
        now_ms: i64,
        rng: &mut dyn Rng,
    ) -> Result<(), EntryError> {
        let plan = self.plan_folder_merge(source, into)?;
        check_choice(&plan, drop)?;
        let shape = self.merge_shape(source, into)?;
        for id in plan.identical.iter().chain(drop) {
            self.delete_entry(*id, now_ms)?;
        }
        let leaving = self.records_leaving_their_file(&shape, into);
        self.move_contents(&shape, now_ms);
        for old in shape.merged.keys() {
            self.folders.retain(|folder| folder.id != *old);
            self.placements.remove(old);
            self.tombstones.push(Tombstone {
                id: *old,
                deleted_at: now_ms,
            });
        }
        self.rekey(&leaving, now_ms, rng);
        Ok(())
    }

    fn merge_shape(&self, source: EntryId, into: EntryId) -> Result<Shape, EntryError> {
        for id in [source, into] {
            if !self.folders.iter().any(|folder| folder.id == id) {
                return Err(EntryError::NoFolder(id));
            }
        }
        if self.folder_tree(source).contains(&into) {
            return Err(EntryError::FolderCycle);
        }
        let mut shape = Shape {
            merged: HashMap::from([(source, into)]),
            reparented: Vec::new(),
        };
        let mut pairs = vec![(source, into)];
        while let Some((from, to)) = pairs.pop() {
            for child in self.children_of(from) {
                let twin = self
                    .children_of(to)
                    .find(|other| same_name(other, child) && !shape.merged.contains_key(&other.id));
                match twin {
                    Some(twin) => {
                        shape.merged.insert(child.id, twin.id);
                        pairs.push((child.id, twin.id));
                    }
                    None => shape.reparented.push((child.id, to)),
                }
            }
        }
        Ok(shape)
    }

    fn children_of(&self, parent: EntryId) -> impl Iterator<Item = &Folder> {
        self.folders
            .iter()
            .filter(move |folder| folder.parent == Some(parent))
    }

    /// Accounts that will share a folder after the merge and hold the same secret and settings.
    fn same_secret_groups(&self, shape: &Shape) -> Vec<Vec<&Entry>> {
        let destinations: HashSet<EntryId> = shape.merged.values().copied().collect();
        let mut groups: Vec<(EntryId, Vec<&Entry>)> = Vec::new();
        for entry in &self.entries {
            let Some(folder) = entry.folder else { continue };
            let after = *shape.merged.get(&folder).unwrap_or(&folder);
            if !destinations.contains(&after) {
                continue;
            }
            let group = groups
                .iter_mut()
                .find(|(at, members)| *at == after && same_code_source(members[0], entry));
            match group {
                Some((_, members)) => members.push(entry),
                None => groups.push((after, vec![entry])),
            }
        }
        groups
            .into_iter()
            .map(|(_, members)| members)
            .filter(|members| members.len() > 1)
            .collect()
    }

    fn records_leaving_their_file(&self, shape: &Shape, into: EntryId) -> Vec<EntryId> {
        let destination = self.target_of_folder(into);
        let leaves = |from: Option<_>| from.is_some() && from != destination;
        let mut moved_folders: HashSet<EntryId> = HashSet::new();
        for (child, _) in &shape.reparented {
            moved_folders.extend(self.folder_tree(*child));
        }
        let folders = moved_folders
            .iter()
            .copied()
            .filter(|folder| leaves(self.target_of_folder(*folder)));
        let entries = self
            .entries
            .iter()
            .filter(|entry| {
                entry
                    .folder
                    .is_some_and(|f| shape.merged.contains_key(&f) || moved_folders.contains(&f))
            })
            .filter(|entry| leaves(self.target_of_entry(entry)))
            .map(|entry| entry.id);
        folders.chain(entries).collect()
    }

    fn move_contents(&mut self, shape: &Shape, now_ms: i64) {
        for entry in &mut self.entries {
            if let Some(to) = entry.folder.and_then(|from| shape.merged.get(&from)) {
                entry.folder = Some(*to);
                entry.updated_at = now_ms;
                self.placements.remove(&entry.id);
            }
        }
        for (child, parent) in &shape.reparented {
            for folder in self.folders.iter_mut().filter(|f| f.id == *child) {
                folder.parent = Some(*parent);
                folder.updated_at = now_ms;
            }
            self.placements.remove(child);
        }
    }

    fn rekey(&mut self, old_ids: &[EntryId], now_ms: i64, rng: &mut dyn Rng) {
        for old in old_ids {
            let fresh = self.fresh_id(rng);
            for entry in &mut self.entries {
                if entry.id == *old {
                    entry.id = fresh;
                    entry.updated_at = now_ms;
                }
                if entry.folder == Some(*old) {
                    entry.folder = Some(fresh);
                }
            }
            for folder in &mut self.folders {
                if folder.id == *old {
                    folder.id = fresh;
                    folder.updated_at = now_ms;
                }
                if folder.parent == Some(*old) {
                    folder.parent = Some(fresh);
                }
            }
            self.placements.remove(old);
            self.tombstones.push(Tombstone {
                id: *old,
                deleted_at: now_ms,
            });
        }
    }
}

fn check_choice(plan: &FolderMergePlan, drop: &[EntryId]) -> Result<(), EntryError> {
    let offered = |id: &EntryId| plan.similar.iter().any(|group| group.contains(id));
    let empties_a_group = plan
        .similar
        .iter()
        .any(|group| group.iter().all(|id| drop.contains(id)));
    let repeats = drop.iter().collect::<HashSet<_>>().len() != drop.len();
    if repeats || empties_a_group || !drop.iter().all(offered) {
        return Err(EntryError::NotADuplicate);
    }
    Ok(())
}

fn same_name(a: &Folder, b: &Folder) -> bool {
    a.name.trim().to_lowercase() == b.name.trim().to_lowercase()
}

/// Whether two accounts produce the same codes.
fn same_code_source(a: &Entry, b: &Entry) -> bool {
    a.otp_type == b.otp_type && a.secret.as_bytes() == b.secret.as_bytes() && a.params == b.params
}

/// Whether nothing the person can see tells two such accounts apart.
fn looks_the_same(a: &Entry, b: &Entry) -> bool {
    a.issuer == b.issuer
        && a.account == b.account
        && a.notes == b.notes
        && a.tags == b.tags
        && a.icon == b.icon
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::Secret;
    use crate::vault::model::{Extra, Placement};
    use crate::vault::test_support::{entry, id, sync_state, CountingRng};

    fn folder(number: u8, name: &str, parent: Option<u8>) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            parent: parent.map(id),
            created_at: 0,
            updated_at: 0,
            extra: Extra::new(),
        }
    }

    /// An account in `folder` whose secret is `secret`, created at `number`.
    fn account(number: u8, folder: u8, secret: u8) -> Entry {
        let mut entry = entry(number);
        entry.folder = Some(id(folder));
        entry.secret = Secret::new(vec![secret; 10]);
        entry.issuer = "Issuer".into();
        entry.account = "me".into();
        entry.created_at = i64::from(number);
        entry
    }

    /// Folder 100 stays, folder 101 is merged into it.
    fn two_work_folders(entries: Vec<Entry>) -> VaultData {
        let mut data = VaultData::empty(0);
        data.folders = vec![folder(100, "Work", None), folder(101, "Work", None)];
        data.entries = entries;
        data
    }

    fn merge(data: &mut VaultData, drop: &[EntryId]) -> Result<(), EntryError> {
        data.merge_folders(id(101), id(100), drop, 50, &mut CountingRng(0))
    }

    fn ids_in(data: &VaultData, folder: u8) -> Vec<EntryId> {
        data.entries
            .iter()
            .filter(|e| e.folder == Some(id(folder)))
            .map(|e| e.id)
            .collect()
    }

    fn deleted(data: &VaultData, gone: u8) -> bool {
        data.tombstones.iter().any(|t| t.id == id(gone))
    }

    #[test]
    fn everything_moves_and_the_emptied_folder_is_deleted_with_a_marker() {
        let mut data = two_work_folders(vec![account(1, 100, 1), account(2, 101, 2)]);
        merge(&mut data, &[]).unwrap();
        assert_eq!(ids_in(&data, 100), [id(1), id(2)]);
        assert_eq!(data.folders.len(), 1);
        assert!(deleted(&data, 101));
        assert_eq!(data.entries[1].updated_at, 50);
    }

    #[test]
    fn identical_accounts_are_kept_once_the_older_one() {
        let mut data = two_work_folders(vec![account(2, 100, 7), account(1, 101, 7)]);
        let plan = data.plan_folder_merge(id(101), id(100)).unwrap();
        assert_eq!((plan.accounts_moved, plan.identical), (1, vec![id(2)]));
        merge(&mut data, &[]).unwrap();
        assert_eq!(ids_in(&data, 100), [id(1)]);
        assert!(deleted(&data, 2));
    }

    #[test]
    fn near_copies_stay_unless_the_person_drops_one() {
        let mut renamed = account(2, 101, 7);
        renamed.notes = "other".into();
        let accounts = || vec![account(1, 100, 7), account(2, 101, 7)];
        let mut data = two_work_folders(accounts());
        data.entries[1] = renamed;
        let plan = data.plan_folder_merge(id(101), id(100)).unwrap();
        assert_eq!(plan.similar, [vec![id(1), id(2)]]);

        merge(&mut data, &[id(2)]).unwrap();
        assert_eq!(ids_in(&data, 100), [id(1)]);
    }

    #[test]
    fn different_secrets_are_never_duplicates() {
        let data = two_work_folders(vec![account(1, 100, 1), account(2, 101, 2)]);
        let plan = data.plan_folder_merge(id(101), id(100)).unwrap();
        assert_eq!(plan.identical, []);
        assert_eq!(plan.similar, Vec::<Vec<EntryId>>::new());
    }

    #[test]
    fn a_choice_the_plan_did_not_offer_changes_nothing() {
        let mut near = account(2, 101, 7);
        near.notes = "other".into();
        let mut data = two_work_folders(vec![account(1, 100, 7), account(3, 101, 3)]);
        data.entries.push(near);
        for drop in [vec![id(3)], vec![id(1), id(2)], vec![id(2), id(2)]] {
            assert_eq!(merge(&mut data, &drop), Err(EntryError::NotADuplicate));
        }
        assert_eq!(data.folders.len(), 2);
        assert_eq!(data.tombstones, []);
    }

    #[test]
    fn subfolders_with_the_same_name_are_merged_and_others_come_along() {
        let mut data = two_work_folders(vec![account(1, 111, 1)]);
        data.folders.extend([
            folder(110, "Mail", Some(100)),
            folder(111, "mail ", Some(101)),
            folder(112, "VPN", Some(101)),
        ]);
        merge(&mut data, &[]).unwrap();
        assert_eq!(ids_in(&data, 110), [id(1)]);
        let vpn = data.folders.iter().find(|f| f.id == id(112)).unwrap();
        assert_eq!(vpn.parent, Some(id(100)));
        assert!(deleted(&data, 111));
    }

    #[test]
    fn a_folder_cannot_be_merged_into_itself_or_its_own_inside() {
        let mut data = two_work_folders(Vec::new());
        data.folders.push(folder(110, "Mail", Some(101)));
        for into in [101, 110] {
            assert_eq!(
                data.plan_folder_merge(id(101), id(into)),
                Err(EntryError::FolderCycle)
            );
        }
        assert!(data.plan_folder_merge(id(101), id(9)).is_err());
    }

    #[test]
    fn what_leaves_a_sync_file_gets_a_new_id_and_the_old_one_a_marker() {
        let mut data = two_work_folders(vec![account(1, 101, 1)]);
        let (private, work) = (sync_state("private"), sync_state("work"));
        let (mut private, mut work) = (private, work);
        private.sync_id = [1; 16];
        work.sync_id = [2; 16];
        data.syncs = vec![private, work];
        data.placements.insert(id(101), Placement::Target([2; 16]));

        merge(&mut data, &[]).unwrap();

        assert_ne!(data.entries[0].id, id(1));
        assert_eq!(data.entries[0].folder, Some(id(100)));
        assert!(deleted(&data, 1));
        assert_eq!(data.target_of_entry(&data.entries[0]), Some([1; 16]));
    }
}
