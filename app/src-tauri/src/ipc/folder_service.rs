//! Folders as the page sees them (ADR-0030): a list, and making, changing and deleting them,
//! and putting an account in one. The screens offer one level, so no parent crosses this
//! border yet.

use mfa_core::vault::{
    Clock, EntryId, FolderChanges, NewFolder, Placement, Rng, Storage, VaultData,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dto::parse_entry_id;
use super::error::IpcError;
use super::service::VaultService;
use super::sync_service::{encode_target, parse_target};

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FolderView {
    pub id: String,
    pub name: String,
    /// A name from the palette the screens know.
    pub color: String,
    /// A name from the icon set the screens know.
    pub icon: String,
    /// How many accounts are in this folder.
    pub account_count: u32,
    /// The sync target whose file keeps this folder; none when it stays on this device only.
    pub sync_target: Option<String>,
}

/// What merging a folder into another would do (ADR-0039). Accounts are named by id only;
/// the page already has what it may show of them.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FolderMergeView {
    pub accounts_moved: u32,
    /// Copies that the merge deletes because they equal a kept account in everything.
    pub identical: Vec<String>,
    /// Accounts with the same codes that look different; the first is the older one.
    pub similar: Vec<Vec<String>>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct NewFolderRequest {
    pub name: String,
    pub color: String,
    pub icon: String,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct FolderChangesRequest {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
}

fn folder_views(data: &VaultData) -> Vec<FolderView> {
    data.folders
        .iter()
        .map(|folder| {
            let inside = data
                .entries
                .iter()
                .filter(|entry| entry.folder == Some(folder.id))
                .count();
            FolderView {
                id: folder.id.to_string(),
                name: folder.name.clone(),
                color: folder.color.clone(),
                icon: folder.icon.clone(),
                account_count: u32::try_from(inside).unwrap_or(u32::MAX),
                sync_target: data.target_of_folder(folder.id).map(encode_target),
            }
        })
        .collect()
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    pub fn list_folders(&mut self) -> Result<Vec<FolderView>, IpcError> {
        self.require_unlocked()?;
        Ok(folder_views(self.session.data()?))
    }

    pub fn add_folder(&mut self, request: NewFolderRequest) -> Result<String, IpcError> {
        let new = NewFolder {
            name: request.name,
            color: request.color,
            icon: request.icon,
            parent: None,
        };
        Ok(self.session.add_folder(new)?.to_string())
    }

    pub fn edit_folder(&mut self, id: &str, request: FolderChangesRequest) -> Result<(), IpcError> {
        let changes = FolderChanges {
            name: request.name,
            color: request.color,
            icon: request.icon,
            parent: None,
        };
        Ok(self.session.edit_folder(parse_entry_id(id)?, changes)?)
    }

    /// Never deletes an account: what was inside is left outside any folder.
    pub fn delete_folder(&mut self, id: &str) -> Result<(), IpcError> {
        Ok(self.session.delete_folder(parse_entry_id(id)?)?)
    }

    pub fn preview_folder_merge(
        &mut self,
        source: &str,
        into: &str,
    ) -> Result<FolderMergeView, IpcError> {
        let plan = self
            .session
            .plan_folder_merge(parse_entry_id(source)?, parse_entry_id(into)?)?;
        let texts = |ids: &[EntryId]| ids.iter().map(EntryId::to_string).collect();
        Ok(FolderMergeView {
            accounts_moved: u32::try_from(plan.accounts_moved).unwrap_or(u32::MAX),
            identical: texts(&plan.identical),
            similar: plan.similar.iter().map(|group| texts(group)).collect(),
        })
    }

    /// Merges `source` into `into`; `drop` names the look-alikes the person chose to delete.
    pub fn merge_folders(
        &mut self,
        source: &str,
        into: &str,
        drop: &[String],
    ) -> Result<(), IpcError> {
        let drop = drop
            .iter()
            .map(|id| parse_entry_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self
            .session
            .merge_folders(parse_entry_id(source)?, parse_entry_id(into)?, &drop)?)
    }

    /// Keeps a folder, with everything in it, in the file of a sync target, or on this device
    /// only with `None`. A folder that has been synced leaves its old file and is recreated
    /// under new ids, so the page lists folders and accounts again afterwards.
    pub fn place_folder(&mut self, id: &str, target: Option<&str>) -> Result<(), IpcError> {
        self.require_unlocked()?;
        let placement = match target {
            Some(target) => Placement::Target(parse_target(target)?),
            None => Placement::Local,
        };
        Ok(self.session.place_folder(parse_entry_id(id)?, placement)?)
    }

    /// Puts an account in a folder, or takes it out with `None`.
    pub fn put_entry_in_folder(
        &mut self,
        entry_id: &str,
        folder_id: Option<&str>,
    ) -> Result<(), IpcError> {
        let folder = folder_id.map(parse_entry_id).transpose()?;
        Ok(self
            .session
            .put_entry_in_folder(parse_entry_id(entry_id)?, folder)?)
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::IpcErrorCode;
    use super::super::service::test_support::{totp_request, unlocked};
    use super::*;

    fn work() -> NewFolderRequest {
        NewFolderRequest {
            name: "Work".into(),
            color: "blue".into(),
            icon: "briefcase".into(),
        }
    }

    #[test]
    fn a_new_folder_is_listed_empty() {
        let (mut service, _, _) = unlocked();
        let id = service.add_folder(work()).unwrap();

        let folders = service.list_folders().unwrap();

        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, id);
        assert_eq!(folders[0].name, "Work");
        assert_eq!(folders[0].account_count, 0);
    }

    #[test]
    fn an_account_in_a_folder_is_counted_and_shown_with_its_folder() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();
        let account = service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();

        service
            .put_entry_in_folder(&account, Some(&folder))
            .unwrap();

        assert_eq!(service.list_folders().unwrap()[0].account_count, 1);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries[0].folder_id.as_deref(), Some(folder.as_str()));
        assert_eq!(entries[1].folder_id, None);
    }

    #[test]
    fn merging_folders_moves_the_accounts_and_drops_the_chosen_look_alike() {
        let (mut service, _, _) = unlocked();
        let (stays, goes) = (
            service.add_folder(work()).unwrap(),
            service.add_folder(work()).unwrap(),
        );
        let kept = service.add_entry(totp_request("a")).unwrap();
        let other_name = service.add_entry(totp_request("b")).unwrap();
        service.put_entry_in_folder(&kept, Some(&stays)).unwrap();
        service
            .put_entry_in_folder(&other_name, Some(&goes))
            .unwrap();

        let plan = service.preview_folder_merge(&goes, &stays).unwrap();
        assert_eq!(plan.accounts_moved, 1);
        assert_eq!(plan.similar.len(), 1);
        service
            .merge_folders(&goes, &stays, std::slice::from_ref(&other_name))
            .unwrap();

        assert_eq!(service.list_folders().unwrap().len(), 1);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, kept);
    }

    #[test]
    fn a_folder_is_not_merged_into_itself() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();

        let refused = service.preview_folder_merge(&folder, &folder);

        assert_eq!(refused.unwrap_err().code, IpcErrorCode::InvalidInput);
    }

    #[test]
    fn deleting_a_folder_keeps_its_accounts() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();
        let account = service.add_entry(totp_request("a")).unwrap();
        service
            .put_entry_in_folder(&account, Some(&folder))
            .unwrap();

        service.delete_folder(&folder).unwrap();

        assert_eq!(service.list_folders().unwrap().len(), 0);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].folder_id, None);
    }

    #[test]
    fn a_folder_can_be_renamed_and_its_look_changed() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();

        service
            .edit_folder(
                &folder,
                FolderChangesRequest {
                    name: Some("Job".into()),
                    color: Some("green".into()),
                    icon: None,
                },
            )
            .unwrap();

        let shown = &service.list_folders().unwrap()[0];
        assert_eq!(
            (shown.name.as_str(), shown.color.as_str()),
            ("Job", "green")
        );
        assert_eq!(shown.icon, "briefcase");
    }

    #[test]
    fn bad_input_is_refused_with_a_reason_and_a_missing_folder_is_not_found() {
        let (mut service, _, _) = unlocked();
        let blank = NewFolderRequest {
            name: "  ".into(),
            ..work()
        };
        assert_eq!(
            service.add_folder(blank).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        let missing = "00000000-0000-4000-8000-000000000000";
        assert_eq!(
            service.delete_folder(missing).unwrap_err().code,
            IpcErrorCode::NotFound
        );
        assert_eq!(
            service.put_entry_in_folder("nope", None).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
    }

    #[test]
    fn nothing_works_while_locked() {
        let (mut service, _, _) = unlocked();
        service.lock();
        assert_eq!(
            service.list_folders().unwrap_err().code,
            IpcErrorCode::Locked
        );
        assert_eq!(
            service.add_folder(work()).unwrap_err().code,
            IpcErrorCode::Locked
        );
    }
}
