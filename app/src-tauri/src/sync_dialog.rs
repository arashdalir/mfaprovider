//! The dialog in which the user picks the sync file. It is opened here so that the page never
//! supplies a path the app will write to (ADR-0026).

use crate::ipc::dto::SyncFilePurpose;
use crate::ipc::sync_file::SyncFile;

/// The picked file, or `None` if the user cancelled.
#[cfg(desktop)]
pub async fn pick(window: &tauri::Window, purpose: SyncFilePurpose) -> Option<SyncFile> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter("Sync file", &["mfasync"]);
    let picked = match purpose {
        SyncFilePurpose::Create => {
            let saving = dialog
                .set_title("Where to keep the sync file")
                .set_file_name("mfa-provider.mfasync")
                .save_file();
            saving.await
        }
        SyncFilePurpose::Open => {
            // A cloud app may have kept another extension (OneDrive on a phone keeps .txt).
            let opening = dialog
                .add_filter("All files", &["*"])
                .set_title("Choose the sync file")
                .pick_file();
            opening.await
        }
    };
    picked.map(|file| SyncFile::Path(file.path().to_path_buf()))
}

/// Phones use the system's file picker, which hands out a document (ADR-0029).
#[cfg(target_os = "android")]
pub async fn pick(window: &tauri::Window, purpose: SyncFilePurpose) -> Option<SyncFile> {
    use tauri::Manager;

    crate::documents::pick(window.app_handle(), purpose)
        .await
        .map(SyncFile::Document)
}

#[cfg(all(mobile, not(target_os = "android")))]
pub async fn pick(_window: &tauri::Window, _purpose: SyncFilePurpose) -> Option<SyncFile> {
    None
}
