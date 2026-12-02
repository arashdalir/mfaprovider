//! Joining two copies of a vault that were changed apart (ADR-0008, ADR-0018).
//!
//! For every id the newest version or deletion marker wins. The outcome does not depend on
//! which copy is called local, except for the order of the list, which stays per device.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use sha2::{Digest, Sha256};

use super::model::{Entry, EntryId, Extra, Folder, Tombstone, VaultData};

const COUNTER: &str = "counter";

/// The merged vault and which copies it differs from. Order alone is not a difference.
#[derive(Debug)]
pub struct Merged {
    pub data: VaultData,
    pub local_changed: bool,
    pub remote_changed: bool,
}

/// What one copy, or the merge so far, knows about one id.
#[derive(Debug)]
enum Record {
    Present(Box<Entry>),
    Folder(Box<Folder>),
    Deleted(i64),
}

#[must_use]
pub fn merge(local: VaultData, remote: VaultData) -> Merged {
    let local_before = Summary::of(&local);
    let remote_before = Summary::of(&remote);
    let local_order: Vec<EntryId> = local.entries.iter().map(|entry| entry.id).collect();
    let local_folder_order: Vec<EntryId> = local.folders.iter().map(|folder| folder.id).collect();

    let (created_at, updated_at) = (
        local.created_at.min(remote.created_at),
        local.updated_at.max(remote.updated_at),
    );
    let extra = merge_extra(
        (local.updated_at, local.extra),
        (remote.updated_at, remote.extra),
    );
    let mut records = BTreeMap::new();
    collect(&mut records, local.entries, local.folders, local.tombstones);
    collect(
        &mut records,
        remote.entries,
        remote.folders,
        remote.tombstones,
    );

    let (entries, mut folders, tombstones) = split(records);
    break_cycles(&mut folders);
    let data = VaultData {
        created_at,
        updated_at,
        entries: in_local_order(entries, &local_order, |entry| (entry.id, entry.created_at)),
        folders: in_local_order(folders, &local_folder_order, |folder| {
            (folder.id, folder.created_at)
        }),
        unknown_items: union(local.unknown_items, remote.unknown_items),
        tombstones,
        // Settings of this device; whatever the other copy holds is not ours to take.
        syncs: local.syncs,
        placements: local.placements,
        extra,
    };
    let after = Summary::of(&data);
    Merged {
        local_changed: after != local_before,
        remote_changed: after != remote_before,
        data,
    }
}

fn collect(
    records: &mut BTreeMap<[u8; 16], (EntryId, Record)>,
    entries: Vec<Entry>,
    folders: Vec<Folder>,
    tombstones: Vec<Tombstone>,
) {
    let present = entries
        .into_iter()
        .map(|entry| (entry.id, Record::Present(Box::new(entry))));
    let folders = folders
        .into_iter()
        .map(|folder| (folder.id, Record::Folder(Box::new(folder))));
    let deleted = tombstones
        .into_iter()
        .map(|tombstone| (tombstone.id, Record::Deleted(tombstone.deleted_at)));
    for (id, record) in present.chain(folders).chain(deleted) {
        let key = *id.as_bytes();
        let winner = match records.remove(&key) {
            Some((_, known)) => resolve(known, record),
            None => record,
        };
        records.insert(key, (id, winner));
    }
}

fn resolve(first: Record, second: Record) -> Record {
    match (first, second) {
        (Record::Deleted(a), Record::Deleted(b)) => Record::Deleted(a.max(b)),
        (Record::Deleted(deleted_at), Record::Present(entry))
        | (Record::Present(entry), Record::Deleted(deleted_at)) => {
            if deleted_at >= entry.updated_at {
                Record::Deleted(deleted_at)
            } else {
                Record::Present(entry)
            }
        }
        (Record::Deleted(deleted_at), Record::Folder(folder))
        | (Record::Folder(folder), Record::Deleted(deleted_at)) => {
            if deleted_at >= folder.updated_at {
                Record::Deleted(deleted_at)
            } else {
                Record::Folder(folder)
            }
        }
        (Record::Present(a), Record::Present(b)) => Record::Present(resolve_entries(a, b)),
        (Record::Folder(a), Record::Folder(b)) => Record::Folder(resolve_folders(a, b)),
        // One id for an account and a folder cannot happen with random ids; the account stays.
        (Record::Present(entry), Record::Folder(_))
        | (Record::Folder(_), Record::Present(entry)) => Record::Present(entry),
    }
}

fn resolve_folders(first: Box<Folder>, second: Box<Folder>) -> Box<Folder> {
    let first_wins = match first.updated_at.cmp(&second.updated_at) {
        Ordering::Greater => true,
        Ordering::Less => false,
        // Arbitrary, but the same on every device.
        Ordering::Equal => folder_digest(&first) >= folder_digest(&second),
    };
    if first_wins {
        first
    } else {
        second
    }
}

fn resolve_entries(first: Box<Entry>, second: Box<Entry>) -> Box<Entry> {
    let highest_counter = shared_highest_counter(&first, &second);
    let first_wins = match first.updated_at.cmp(&second.updated_at) {
        Ordering::Greater => true,
        Ordering::Less => false,
        // Arbitrary, but the same on every device.
        Ordering::Equal => digest(&first) >= digest(&second),
    };
    let mut winner = if first_wins { first } else { second };
    if let Some(counter) = highest_counter {
        winner.params = std::mem::take(&mut winner.params).with(COUNTER, &counter.to_string());
    }
    winner
}

/// A counter that has been used must not be used again, whichever version wins.
fn shared_highest_counter(first: &Entry, second: &Entry) -> Option<u64> {
    if first.otp_type != second.otp_type || first.secret.as_bytes() != second.secret.as_bytes() {
        return None;
    }
    let counter = |entry: &Entry| entry.params.get(COUNTER)?.parse::<u64>().ok();
    Some(counter(first)?.max(counter(second)?))
}

fn split(
    records: BTreeMap<[u8; 16], (EntryId, Record)>,
) -> (Vec<Entry>, Vec<Folder>, Vec<Tombstone>) {
    let (mut entries, mut folders, mut tombstones) = (Vec::new(), Vec::new(), Vec::new());
    for (id, record) in records.into_values() {
        match record {
            Record::Present(entry) => entries.push(*entry),
            Record::Folder(folder) => folders.push(*folder),
            Record::Deleted(deleted_at) => tombstones.push(Tombstone { id, deleted_at }),
        }
    }
    (entries, folders, tombstones)
}

/// If folders were moved into each other on two devices, the folder in the loop that was
/// changed first is put at the top. Every device reaches the same result from the same
/// folders, so nothing needs to be saved to agree.
fn break_cycles(folders: &mut [Folder]) {
    let parents: HashMap<EntryId, Option<EntryId>> = folders
        .iter()
        .map(|folder| (folder.id, folder.parent))
        .collect();
    let mut cut = HashSet::new();
    for start in folders.iter().map(|folder| folder.id) {
        if let Some(cycle) = cycle_from(start, &parents) {
            let oldest = folders
                .iter()
                .filter(|folder| cycle.contains(&folder.id))
                .min_by_key(|folder| (folder.updated_at, *folder.id.as_bytes()))
                .map(|folder| folder.id);
            cut.extend(oldest);
        }
    }
    for folder in folders.iter_mut().filter(|folder| cut.contains(&folder.id)) {
        folder.parent = None;
    }
}

fn cycle_from(start: EntryId, parents: &HashMap<EntryId, Option<EntryId>>) -> Option<Vec<EntryId>> {
    let mut path = vec![start];
    let mut current = start;
    while let Some(Some(parent)) = parents.get(&current) {
        if let Some(at) = path.iter().position(|id| id == parent) {
            return Some(path.split_off(at));
        }
        path.push(*parent);
        current = *parent;
    }
    None
}

/// Records of unknown types cannot be merged; both copies' are kept, once each.
pub(super) fn union(
    mut local: Vec<ciborium::Value>,
    remote: Vec<ciborium::Value>,
) -> Vec<ciborium::Value> {
    for item in remote {
        if !local.contains(&item) {
            local.push(item);
        }
    }
    local
}

/// Known records keep their places; the others follow, oldest first.
pub(super) fn in_local_order<T>(
    mut entries: Vec<T>,
    local_order: &[EntryId],
    key: impl Fn(&T) -> (EntryId, i64),
) -> Vec<T> {
    let places: HashMap<EntryId, usize> = local_order
        .iter()
        .enumerate()
        .map(|(place, id)| (*id, place))
        .collect();
    entries.sort_by_key(|entry| {
        let (id, created_at) = key(entry);
        (
            places.get(&id).copied().unwrap_or(usize::MAX),
            created_at,
            *id.as_bytes(),
        )
    });
    entries
}

fn merge_extra((first_saved, first): (i64, Extra), (second_saved, second): (i64, Extra)) -> Extra {
    let first_is_newer = match first_saved.cmp(&second_saved) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => format!("{first:?}") >= format!("{second:?}"),
    };
    let (mut older, newer) = if first_is_newer {
        (second, first)
    } else {
        (first, second)
    };
    older.extend(newer);
    older
}

/// What a copy holds, ignoring order. Entries are compared by a digest of all their fields,
/// which sees every difference without keeping a second copy of any secret.
#[derive(PartialEq, Eq)]
struct Summary {
    entries: HashSet<(EntryId, [u8; 32])>,
    folders: HashSet<(EntryId, [u8; 32])>,
    unknown_items: String,
    tombstones: HashSet<(EntryId, i64)>,
    extra: String,
}

impl Summary {
    fn of(data: &VaultData) -> Self {
        Self {
            entries: data
                .entries
                .iter()
                .map(|entry| (entry.id, digest(entry)))
                .collect(),
            folders: data
                .folders
                .iter()
                .map(|folder| (folder.id, folder_digest(folder)))
                .collect(),
            unknown_items: format!("{:?}", data.unknown_items),
            tombstones: data
                .tombstones
                .iter()
                .map(|tombstone| (tombstone.id, tombstone.deleted_at))
                .collect(),
            extra: format!("{:?}", data.extra),
        }
    }
}

fn digest(entry: &Entry) -> [u8; 32] {
    let mut hasher = Sha256::new();
    let mut field = |bytes: &[u8]| {
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    field(entry.secret.as_bytes());
    field(entry.otp_type.as_bytes());
    field(entry.issuer.as_bytes());
    field(entry.account.as_bytes());
    for (name, value) in entry.params.iter() {
        field(name.as_bytes());
        field(value.as_bytes());
    }
    for tag in &entry.tags {
        field(b"tag");
        field(tag.as_bytes());
    }
    field(entry.notes.as_bytes());
    if let Some(icon) = &entry.icon {
        field(b"icon");
        field(icon.as_bytes());
    }
    if let Some(folder) = entry.folder {
        field(b"folder");
        field(folder.as_bytes());
    }
    field(&entry.created_at.to_le_bytes());
    field(&entry.updated_at.to_le_bytes());
    field(format!("{:?}", entry.extra).as_bytes());
    hasher.finalize().into()
}

fn folder_digest(folder: &Folder) -> [u8; 32] {
    let mut hasher = Sha256::new();
    let mut field = |bytes: &[u8]| {
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    field(folder.id.as_bytes());
    field(folder.name.as_bytes());
    field(folder.color.as_bytes());
    field(folder.icon.as_bytes());
    if let Some(parent) = folder.parent {
        field(b"parent");
        field(parent.as_bytes());
    }
    field(&folder.created_at.to_le_bytes());
    field(&folder.updated_at.to_le_bytes());
    field(format!("{:?}", folder.extra).as_bytes());
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otp::Params;
    use crate::secret::Secret;

    fn id(last: u8) -> EntryId {
        let mut bytes = [0_u8; 16];
        bytes[15] = last;
        EntryId::from_bytes(bytes)
    }

    fn entry(number: u8, account: &str, updated_at: i64) -> Entry {
        Entry {
            id: id(number),
            otp_type: "totp".into(),
            issuer: String::new(),
            account: account.into(),
            secret: Secret::new(vec![number; 20]),
            params: Params::new(),
            icon: None,
            tags: Vec::new(),
            notes: String::new(),
            folder: None,
            created_at: i64::from(number),
            updated_at,
            extra: Extra::new(),
        }
    }

    fn counting(number: u8, counter: u64, updated_at: i64) -> Entry {
        let mut counting = entry(number, "hotp", updated_at);
        counting.otp_type = "hotp".into();
        counting.params = Params::new().with(COUNTER, &counter.to_string());
        counting
    }

    fn vault(entries: Vec<Entry>, deleted: &[(u8, i64)]) -> VaultData {
        let mut data = VaultData::empty(0);
        data.entries = entries;
        data.tombstones = deleted
            .iter()
            .map(|&(number, deleted_at)| Tombstone {
                id: id(number),
                deleted_at,
            })
            .collect();
        data
    }

    fn accounts(data: &VaultData) -> Vec<&str> {
        data.entries.iter().map(|e| e.account.as_str()).collect()
    }

    fn flags(merged: &Merged) -> (bool, bool) {
        (merged.local_changed, merged.remote_changed)
    }

    #[test]
    fn equal_copies_change_nothing() {
        let copy = || vault(vec![entry(1, "a", 10)], &[(2, 5)]);
        let merged = merge(copy(), copy());
        assert_eq!(flags(&merged), (false, false));
        assert_eq!(merged.data, copy());
    }

    #[test]
    fn each_side_receives_what_the_other_added() {
        let merged = merge(
            vault(vec![entry(1, "mine", 10)], &[]),
            vault(vec![entry(2, "theirs", 10)], &[]),
        );
        assert_eq!(accounts(&merged.data), ["mine", "theirs"]);
        assert_eq!(flags(&merged), (true, true));
    }

    #[test]
    fn the_newer_edit_wins_from_either_side() {
        let old = || vault(vec![entry(1, "old", 10)], &[]);
        let new = || vault(vec![entry(1, "new", 20)], &[]);
        let took = merge(old(), new());
        assert_eq!(accounts(&took.data), ["new"]);
        assert_eq!(flags(&took), (true, false));
        let kept = merge(new(), old());
        assert_eq!(accounts(&kept.data), ["new"]);
        assert_eq!(flags(&kept), (false, true));
    }

    #[test]
    fn edits_in_the_same_millisecond_resolve_the_same_way_on_both_devices() {
        let a = || vault(vec![entry(1, "apple", 10)], &[]);
        let b = || vault(vec![entry(1, "banana", 10)], &[]);
        let (ab, ba) = (merge(a(), b()), merge(b(), a()));
        assert_eq!(accounts(&ab.data), accounts(&ba.data));
        assert_ne!(flags(&ab), (false, false));
        assert_eq!(flags(&ab), (ba.remote_changed, ba.local_changed));
    }

    #[test]
    fn a_deletion_removes_the_older_version_and_wins_a_tie() {
        for edited_at in [10, 20] {
            let merged = merge(
                vault(vec![entry(1, "a", edited_at)], &[]),
                vault(vec![], &[(1, 20)]),
            );
            assert_eq!(accounts(&merged.data), [""; 0]);
            assert_eq!(merged.data.tombstones.len(), 1);
            assert_eq!(flags(&merged), (true, false));
        }
    }

    #[test]
    fn an_edit_after_a_deletion_brings_the_account_back() {
        let merged = merge(
            vault(vec![], &[(1, 20)]),
            vault(vec![entry(1, "again", 30)], &[]),
        );
        assert_eq!(accounts(&merged.data), ["again"]);
        assert_eq!(merged.data.tombstones, []);
    }

    #[test]
    fn the_later_of_two_deletion_times_is_kept() {
        let merged = merge(vault(vec![], &[(1, 20)]), vault(vec![], &[(1, 40)]));
        assert_eq!(merged.data.tombstones[0].deleted_at, 40);
        assert_eq!(flags(&merged), (true, false));
    }

    #[test]
    fn a_counter_never_goes_back() {
        let merged = merge(
            vault(vec![counting(1, 9, 10)], &[]),
            vault(vec![counting(1, 4, 20)], &[]),
        );
        let kept = &merged.data.entries[0];
        assert_eq!((kept.params.get(COUNTER), kept.updated_at), (Some("9"), 20));
        assert_eq!(flags(&merged), (true, true));
    }

    #[test]
    fn a_replaced_secret_starts_its_own_counter() {
        let mut replaced = counting(1, 0, 20);
        replaced.secret = Secret::new(vec![99; 20]);
        let merged = merge(
            vault(vec![counting(1, 9, 10)], &[]),
            vault(vec![replaced], &[]),
        );
        assert_eq!(merged.data.entries[0].params.get(COUNTER), Some("0"));
    }

    #[test]
    fn a_different_order_alone_is_not_a_change_and_each_side_keeps_its_own() {
        let merged = merge(
            vault(vec![entry(2, "b", 1), entry(1, "a", 1)], &[]),
            vault(vec![entry(1, "a", 1), entry(2, "b", 1)], &[]),
        );
        assert_eq!(accounts(&merged.data), ["b", "a"]);
        assert_eq!(flags(&merged), (false, false));
    }

    #[test]
    fn accounts_new_to_this_device_follow_oldest_first() {
        let merged = merge(
            vault(vec![entry(9, "local", 1)], &[]),
            vault(vec![entry(3, "younger", 1), entry(2, "older", 1)], &[]),
        );
        assert_eq!(accounts(&merged.data), ["local", "older", "younger"]);
    }

    #[test]
    fn unknown_fields_from_both_sides_survive_and_the_later_save_wins() {
        let with = |saved: i64, pairs: &[(&str, &str)]| {
            let mut data = vault(vec![], &[]);
            data.updated_at = saved;
            for (key, value) in pairs {
                data.extra
                    .insert((*key).into(), ciborium::Value::Text((*value).into()));
            }
            data
        };
        let merged = merge(
            with(10, &[("shared", "early"), ("mine", "1")]),
            with(20, &[("shared", "late"), ("theirs", "2")]),
        );
        let text = |key: &str| merged.data.extra[key].as_text().unwrap();
        assert_eq!(
            (text("shared"), text("mine"), text("theirs")),
            ("late", "1", "2")
        );
        assert_eq!(merged.data.updated_at, 20);
    }

    #[test]
    fn sync_settings_stay_with_the_local_copy_and_are_not_a_difference() {
        let with = |location: &str| {
            let mut data = vault(vec![], &[]);
            data.syncs
                .push(crate::vault::test_support::sync_state(location));
            data
        };
        let merged = merge(with("here"), with("there"));
        assert_eq!(merged.data.syncs, with("here").syncs);
        assert_eq!(flags(&merged), (false, false));
        assert_eq!(merge(vault(vec![], &[]), with("there")).data.syncs, vec![]);
    }

    #[test]
    fn merging_again_after_a_merge_settles() {
        let a = || {
            vault(
                vec![entry(1, "a", 30), counting(2, 7, 10), entry(4, "d", 5)],
                &[(3, 8)],
            )
        };
        let b = || {
            vault(
                vec![entry(1, "b", 20), counting(2, 3, 40), entry(3, "c", 4)],
                &[(4, 50)],
            )
        };
        let first = merge(a(), b()).data;
        let again = merge(merge(a(), b()).data, merge(b(), a()).data);
        assert_eq!(flags(&again), (false, false));
        assert_eq!(accounts(&again.data), accounts(&first));
    }

    fn folder(number: u8, name: &str, parent: Option<u8>, updated_at: i64) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            parent: parent.map(id),
            created_at: i64::from(number),
            updated_at,
            extra: Extra::new(),
        }
    }

    fn with_folders(mut data: VaultData, folders: Vec<Folder>) -> VaultData {
        data.folders = folders;
        data
    }

    fn folder_names(data: &VaultData) -> Vec<&str> {
        let mut names: Vec<_> = data.folders.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn folders_made_on_both_devices_are_all_kept() {
        let a = with_folders(vault(vec![], &[]), vec![folder(10, "Work", None, 5)]);
        let b = with_folders(vault(vec![], &[]), vec![folder(11, "Home", None, 6)]);
        let merged = merge(a, b);
        assert_eq!(folder_names(&merged.data), ["Home", "Work"]);
        assert_eq!(flags(&merged), (true, true));
    }

    #[test]
    fn the_later_edit_of_a_folder_wins() {
        let a = with_folders(vault(vec![], &[]), vec![folder(10, "Work", None, 5)]);
        let b = with_folders(vault(vec![], &[]), vec![folder(10, "Job", None, 9)]);
        assert_eq!(folder_names(&merge(a, b).data), ["Job"]);
    }

    #[test]
    fn a_folder_deleted_after_its_last_edit_stays_deleted() {
        let a = with_folders(vault(vec![], &[]), vec![folder(10, "Work", None, 5)]);
        let b = vault(vec![], &[(10, 8)]);
        let merged = merge(a, b);
        assert_eq!(folder_names(&merged.data), Vec::<&str>::new());
        assert_eq!(merged.data.tombstones.len(), 1);
    }

    #[test]
    fn a_folder_edited_after_it_was_deleted_elsewhere_comes_back() {
        let a = with_folders(vault(vec![], &[]), vec![folder(10, "Work", None, 9)]);
        let b = vault(vec![], &[(10, 8)]);
        let merged = merge(a, b);
        assert_eq!(folder_names(&merged.data), ["Work"]);
        assert_eq!(merged.data.tombstones, vec![]);
    }

    #[test]
    fn moving_an_account_on_one_device_reaches_the_other() {
        let mut moved = entry(1, "a", 20);
        moved.folder = Some(id(10));
        let folders = || vec![folder(10, "Work", None, 5)];
        let a = with_folders(vault(vec![entry(1, "a", 10)], &[]), folders());
        let b = with_folders(vault(vec![moved], &[]), folders());
        let merged = merge(a, b);
        assert_eq!(merged.data.entries[0].folder, Some(id(10)));
        assert_eq!(flags(&merged), (true, false));
    }

    #[test]
    fn an_account_whose_folder_was_deleted_elsewhere_is_kept_and_left_where_it_points() {
        let mut inside = entry(1, "a", 10);
        inside.folder = Some(id(10));
        let a = with_folders(vault(vec![inside], &[]), vec![folder(10, "Work", None, 5)]);
        let b = vault(vec![], &[(10, 8)]);
        let merged = merge(a, b);
        assert_eq!(accounts(&merged.data), ["a"]);
        assert_eq!(folder_names(&merged.data), Vec::<&str>::new());
    }

    #[test]
    fn folders_moved_into_each_other_are_untangled_the_same_way_on_every_device() {
        // One device put 10 inside 11, the other 11 inside 10; 10 was changed first.
        let a = with_folders(
            vault(vec![], &[]),
            vec![folder(10, "A", Some(11), 5), folder(11, "B", None, 3)],
        );
        let b = with_folders(
            vault(vec![], &[]),
            vec![folder(10, "A", None, 4), folder(11, "B", Some(10), 6)],
        );
        let parents = |data: &VaultData| {
            let mut found: Vec<_> = data.folders.iter().map(|f| (f.id, f.parent)).collect();
            found.sort();
            found
        };

        let one = merge(a, b).data;
        let a = with_folders(
            vault(vec![], &[]),
            vec![folder(10, "A", Some(11), 5), folder(11, "B", None, 3)],
        );
        let b = with_folders(
            vault(vec![], &[]),
            vec![folder(10, "A", None, 4), folder(11, "B", Some(10), 6)],
        );
        let other = merge(b, a).data;

        assert_eq!(parents(&one), parents(&other));
        assert!(one.folders.iter().any(|f| f.parent.is_none()));
    }

    #[test]
    fn records_of_unknown_types_from_both_copies_are_kept_once_each() {
        let odd = |name: &str| ciborium::Value::Text(name.into());
        let mut a = vault(vec![], &[]);
        a.unknown_items = vec![odd("x"), odd("y")];
        let mut b = vault(vec![], &[]);
        b.unknown_items = vec![odd("y"), odd("z")];
        assert_eq!(
            merge(a, b).data.unknown_items,
            vec![odd("x"), odd("y"), odd("z")]
        );
    }

    #[test]
    fn folder_order_stays_per_device() {
        let a = with_folders(
            vault(vec![], &[]),
            vec![folder(11, "B", None, 5), folder(10, "A", None, 5)],
        );
        let b = with_folders(
            vault(vec![], &[]),
            vec![folder(10, "A", None, 5), folder(11, "B", None, 5)],
        );
        let merged = merge(a, b);
        let order: Vec<_> = merged.data.folders.iter().map(|f| f.id).collect();
        assert_eq!(order, vec![id(11), id(10)]);
        assert_eq!(flags(&merged), (false, false));
    }
}
