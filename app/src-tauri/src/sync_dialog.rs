//! The dialog in which the user picks the sync file. It is opened here so that the page never
//! supplies a path the app will write to (ADR-0026).

use std::path::PathBuf;

use crate::ipc::dto::SyncFilePurpose;

/// The picked file, or `None` if the user cancelled.
#[cfg(desktop)]
pub async fn pick(window: &tauri::Window, purpose: SyncFilePurpose) -> Option<PathBuf> {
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
            let opening = dialog.set_title("Choose the sync file").pick_file();
            opening.await
        }
    };
    picked.map(|file| file.path().to_path_buf())
}

/// Phones need the system's document access instead (step 5 of TASK-0017).
#[cfg(mobile)]
pub async fn pick(_window: &tauri::Window, _purpose: SyncFilePurpose) -> Option<PathBuf> {
    None
}
