//! Making, changing, filling and deleting folders (ADR-0030). Like the account operations,
//! each validates before it changes anything, so an error leaves the data untouched.

use super::entries::EntryError;
use super::model::{EntryId, Extra, Folder, Tombstone, VaultData};

pub const MAX_FOLDER_NAME_CHARS: usize = 64;
const MAX_LOOK_CHARS: usize = 32;

/// What the user supplies when making a folder.
#[derive(Debug, PartialEq, Eq)]
pub struct NewFolder {
    pub name: String,
    pub color: String,
    pub icon: String,
    pub parent: Option<EntryId>,
}

/// Fields to change; `None` leaves a field as it is.
#[derive(Debug, Default)]
pub struct FolderChanges {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    /// `Some(None)` takes the folder out of its parent.
    pub parent: Option<Option<EntryId>>,
}

/// A colour or icon name is a short lowercase token, so that nothing a person typed can end up
/// as markup or a path wherever the screens use it.
fn is_look_token(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MAX_LOOK_CHARS
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn clean_name(name: &str) -> Result<String, EntryError> {
    let name = name.trim();
    let length = name.chars().count();
    if length == 0 || length > MAX_FOLDER_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(EntryError::BadFolderName);
    }
    Ok(name.to_owned())
}

fn check_look(color: &str, icon: &str) -> Result<(), EntryError> {
    if is_look_token(color) && is_look_token(icon) {
        Ok(())
    } else {
        Err(EntryError::BadFolderLook)
    }
}

impl VaultData {
    fn folder_position(&self, id: EntryId) -> Result<usize, EntryError> {
        self.folders
            .iter()
            .position(|folder| folder.id == id)
            .ok_or(EntryError::NoFolder(id))
    }

    fn require_folder(&self, id: EntryId) -> Result<(), EntryError> {
        self.folder_position(id).map(|_| ())
    }

    /// Whether `ancestor` is `folder` itself or one of the folders it is inside.
    fn is_inside_or_is(&self, folder: EntryId, ancestor: EntryId) -> bool {
        let mut current = Some(folder);
        let mut steps = 0;
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            steps += 1;
            if steps > self.folders.len() {
                // A loop that did not include `ancestor`; the merge breaks those.
                return false;
            }
            current = self
                .folders
                .iter()
                .find(|folder| folder.id == id)
                .and_then(|folder| folder.parent);
        }
        false
    }

    /// # Errors
    /// [`EntryError::DuplicateId`], [`EntryError::BadFolderName`],
    /// [`EntryError::BadFolderLook`] or [`EntryError::NoFolder`] for a parent that is not there.
    pub fn add_folder(
        &mut self,
        id: EntryId,
        new: NewFolder,
        now_ms: i64,
    ) -> Result<(), EntryError> {
        if self.folders.iter().any(|folder| folder.id == id)
            || self.entries.iter().any(|entry| entry.id == id)
            || self.tombstones.iter().any(|tombstone| tombstone.id == id)
        {
            return Err(EntryError::DuplicateId(id));
        }
        let name = clean_name(&new.name)?;
        check_look(&new.color, &new.icon)?;
        if let Some(parent) = new.parent {
            self.require_folder(parent)?;
        }
        self.folders.push(Folder {
            id,
            name,
            color: new.color,
            icon: new.icon,
            parent: new.parent,
            created_at: now_ms,
            updated_at: now_ms,
            extra: Extra::new(),
        });
        Ok(())
    }

    /// # Errors
    /// [`EntryError::NoFolder`], an invalid name, colour or icon, or
    /// [`EntryError::FolderCycle`] for a parent that is the folder itself or inside it.
    pub fn edit_folder(
        &mut self,
        id: EntryId,
        changes: FolderChanges,
        now_ms: i64,
    ) -> Result<(), EntryError> {
        let position = self.folder_position(id)?;
        let name = changes.name.as_deref().map(clean_name).transpose()?;
        let folder = &self.folders[position];
        check_look(
            changes.color.as_deref().unwrap_or(&folder.color),
            changes.icon.as_deref().unwrap_or(&folder.icon),
        )?;
        if let Some(Some(parent)) = changes.parent {
            self.require_folder(parent)?;
            if self.is_inside_or_is(parent, id) {
                return Err(EntryError::FolderCycle);
            }
        }
        let folder = &mut self.folders[position];
        if let Some(name) = name {
            folder.name = name;
        }
        if let Some(color) = changes.color {
            folder.color = color;
        }
        if let Some(icon) = changes.icon {
            folder.icon = icon;
        }
        if let Some(parent) = changes.parent {
            folder.parent = parent;
        }
        folder.updated_at = now_ms;
        Ok(())
    }

    /// Puts an account in a folder, or takes it out with `None`.
    ///
    /// # Errors
    /// [`EntryError::NotFound`] or [`EntryError::NoFolder`].
    pub fn put_entry_in_folder(
        &mut self,
        id: EntryId,
        folder: Option<EntryId>,
        now_ms: i64,
    ) -> Result<(), EntryError> {
        let position = self.position_of(id)?;
        if let Some(folder) = folder {
            self.require_folder(folder)?;
        }
        let entry = &mut self.entries[position];
        entry.folder = folder;
        entry.updated_at = now_ms;
        Ok(())
    }

    /// Moves the folder so it ends up at index `position` of the folder list. The order is
    /// this device's own (ADR-0018), so the folder is not stamped as changed.
    ///
    /// # Errors
    /// [`EntryError::NoFolder`], or [`EntryError::PositionOutOfRange`].
    pub fn move_folder(&mut self, id: EntryId, position: usize) -> Result<(), EntryError> {
        let current = self.folder_position(id)?;
        let len = self.folders.len();
        if position >= len {
            return Err(EntryError::PositionOutOfRange { position, len });
        }
        let folder = self.folders.remove(current);
        self.folders.insert(position, folder);
        Ok(())
    }

    /// Deletes a folder and leaves a deletion marker. **Never deletes an account:** what was in
    /// the folder moves to the folder's own parent, or out of all folders.
    ///
    /// # Errors
    /// [`EntryError::NoFolder`].
    pub fn delete_folder(&mut self, id: EntryId, now_ms: i64) -> Result<(), EntryError> {
        let position = self.folder_position(id)?;
        let parent = self.folders.remove(position).parent;
        for entry in self
            .entries
            .iter_mut()
            .filter(|entry| entry.folder == Some(id))
        {
            entry.folder = parent;
            entry.updated_at = now_ms;
        }
        for inner in self
            .folders
            .iter_mut()
            .filter(|folder| folder.parent == Some(id))
        {
            inner.parent = parent;
            inner.updated_at = now_ms;
        }
        self.tombstones.push(Tombstone {
            id,
            deleted_at: now_ms,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{entry, id};
    use super::*;

    fn new_folder(name: &str, parent: Option<EntryId>) -> NewFolder {
        NewFolder {
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            parent,
        }
    }

    fn vault_with_folder() -> VaultData {
        let mut data = VaultData::empty(0);
        data.add_folder(id(100), new_folder("Work", None), 10)
            .unwrap();
        data
    }

    #[test]
    fn a_folder_moves_to_a_position_without_counting_as_a_change() {
        let mut data = vault_with_folder();
        data.add_folder(id(101), new_folder("Home", None), 20)
            .unwrap();

        data.move_folder(id(101), 0).unwrap();

        let names: Vec<&str> = data.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Home", "Work"]);
        assert_eq!(data.folders[0].updated_at, 20);
        assert_eq!(
            data.move_folder(id(101), 2),
            Err(EntryError::PositionOutOfRange {
                position: 2,
                len: 2
            })
        );
        assert!(data.move_folder(id(9), 0).is_err());
    }

    #[test]
    fn a_folder_is_added_with_a_trimmed_name() {
        let mut data = VaultData::empty(0);
        data.add_folder(id(100), new_folder("  Work  ", None), 10)
            .unwrap();
        assert_eq!(data.folders[0].name, "Work");
        assert_eq!(
            (data.folders[0].created_at, data.folders[0].updated_at),
            (10, 10)
        );
    }

    #[test]
    fn bad_names_and_looks_are_refused_and_change_nothing() {
        let mut data = VaultData::empty(0);
        let too_long = "x".repeat(MAX_FOLDER_NAME_CHARS + 1);
        for name in ["", "   ", "tab\there", too_long.as_str()] {
            assert_eq!(
                data.add_folder(id(1), new_folder(name, None), 0),
                Err(EntryError::BadFolderName),
                "{name:?}"
            );
        }
        for (color, icon) in [
            ("", "home"),
            ("Blue", "home"),
            ("blue", "../x"),
            ("blue", "<b>"),
        ] {
            let new = NewFolder {
                name: "A".into(),
                color: color.into(),
                icon: icon.into(),
                parent: None,
            };
            assert_eq!(
                data.add_folder(id(1), new, 0),
                Err(EntryError::BadFolderLook)
            );
        }
        assert_eq!(data.folders, vec![]);
    }

    #[test]
    fn a_used_id_or_a_missing_parent_is_refused() {
        let mut data = vault_with_folder();
        assert_eq!(
            data.add_folder(id(100), new_folder("Again", None), 0),
            Err(EntryError::DuplicateId(id(100)))
        );
        assert_eq!(
            data.add_folder(id(101), new_folder("Inner", Some(id(9))), 0),
            Err(EntryError::NoFolder(id(9)))
        );
        assert_eq!(data.folders.len(), 1);
    }

    #[test]
    fn editing_changes_only_the_given_fields_and_the_date() {
        let mut data = vault_with_folder();
        data.edit_folder(
            id(100),
            FolderChanges {
                name: Some("Job".into()),
                ..FolderChanges::default()
            },
            50,
        )
        .unwrap();
        let folder = &data.folders[0];
        assert_eq!(
            (folder.name.as_str(), folder.color.as_str()),
            ("Job", "blue")
        );
        assert_eq!(folder.updated_at, 50);
    }

    #[test]
    fn a_folder_cannot_be_put_inside_itself_or_inside_what_it_holds() {
        let mut data = vault_with_folder();
        data.add_folder(id(101), new_folder("Inner", Some(id(100))), 0)
            .unwrap();
        let into = |parent| FolderChanges {
            parent: Some(Some(parent)),
            ..FolderChanges::default()
        };
        assert_eq!(
            data.edit_folder(id(100), into(id(100)), 1),
            Err(EntryError::FolderCycle)
        );
        assert_eq!(
            data.edit_folder(id(100), into(id(101)), 1),
            Err(EntryError::FolderCycle)
        );
        assert_eq!(data.folders[0].parent, None);
    }

    #[test]
    fn an_account_goes_into_a_folder_and_out_again() {
        let mut data = vault_with_folder();
        data.entries.push(entry(1));
        data.put_entry_in_folder(id(1), Some(id(100)), 20).unwrap();
        assert_eq!(data.entries[0].folder, Some(id(100)));
        assert_eq!(data.entries[0].updated_at, 20);
        data.put_entry_in_folder(id(1), None, 30).unwrap();
        assert_eq!(data.entries[0].folder, None);
    }

    #[test]
    fn an_account_cannot_go_into_a_folder_that_is_not_there() {
        let mut data = VaultData::empty(0);
        data.entries.push(entry(1));
        assert_eq!(
            data.put_entry_in_folder(id(1), Some(id(9)), 0),
            Err(EntryError::NoFolder(id(9)))
        );
        assert_eq!(data.entries[0].folder, None);
    }

    #[test]
    fn deleting_a_folder_keeps_every_account_and_leaves_a_marker() {
        let mut data = vault_with_folder();
        data.entries.push(entry(1));
        data.entries.push(entry(2));
        data.entries[0].folder = Some(id(100));

        data.delete_folder(id(100), 70).unwrap();

        assert_eq!(data.folders, vec![]);
        assert_eq!(data.entries.len(), 2);
        assert_eq!(data.entries[0].folder, None);
        assert_eq!(data.entries[0].updated_at, 70);
        assert_eq!(
            data.tombstones,
            vec![Tombstone {
                id: id(100),
                deleted_at: 70
            }]
        );
    }

    #[test]
    fn what_was_in_a_deleted_folder_moves_up_to_its_parent() {
        let mut data = vault_with_folder();
        data.add_folder(id(101), new_folder("Inner", Some(id(100))), 0)
            .unwrap();
        data.add_folder(id(102), new_folder("Deep", Some(id(101))), 0)
            .unwrap();
        data.entries.push(entry(1));
        data.entries[0].folder = Some(id(101));

        data.delete_folder(id(101), 5).unwrap();

        assert_eq!(data.entries[0].folder, Some(id(100)));
        let deep = data
            .folders
            .iter()
            .find(|folder| folder.id == id(102))
            .unwrap();
        assert_eq!(deep.parent, Some(id(100)));
    }

    #[test]
    fn deleting_an_unknown_folder_changes_nothing() {
        let mut data = vault_with_folder();
        assert_eq!(
            data.delete_folder(id(9), 1),
            Err(EntryError::NoFolder(id(9)))
        );
        assert_eq!(data.tombstones, vec![]);
    }
}
