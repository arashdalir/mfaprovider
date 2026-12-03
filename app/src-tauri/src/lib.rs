#[cfg(windows)]
mod browser_shortcuts;
mod device_code;
mod documents;
pub mod ipc;
#[cfg(any(target_os = "android", test))]
mod keystore;
pub mod platform;
mod sync_dialog;
#[cfg(any(windows, test))]
mod text_menu;

use std::time::Duration;

use mfa_core::biometric::BiometricProvider;
#[cfg(not(target_os = "android"))]
use mfa_core::biometric::NoBiometrics;
use mfa_core::vault::SystemEvent;
use tauri::Manager;

use ipc::commands::{self, AppState};
use ipc::sync_file::DocumentAccess;
#[cfg(not(target_os = "android"))]
use ipc::sync_file::NoDocuments;

const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Locks an idle vault even when the UI is not asking for anything (ADR-0003).
fn spawn_idle_ticker(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(IDLE_CHECK_INTERVAL);
            let state = handle.state::<AppState>();
            state.service().tick();
            if state.service().auto_sync_due() {
                spawn_sync_round(handle.clone());
            }
        }
    });
}

/// A round of its own thread, so that a slow file never delays the idle lock.
fn spawn_sync_round(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        let state = handle.state::<AppState>();
        let _stopped = StopOnDrop(&state);
        // How it went is recorded by the round itself and shown on the Sync screen.
        let _ = ipc::sync_service::sync_now(&*state);
    });
}

/// Tells the schedule the round is over, even if the thread panics.
struct StopOnDrop<'a>(&'a AppState);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.service().auto_sync_stopped();
    }
}

/// Minimising shows up as a resize to nothing and a lost focus; both are checked because the
/// order differs between platforms. Merely clicking another window does not lock.
fn lock_when_minimized(window: &tauri::Window, event: &tauri::WindowEvent) {
    let leaving = matches!(
        event,
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(false)
    );
    if !leaving || !window.is_minimized().unwrap_or(false) {
        return;
    }
    if let Some(state) = window.try_state::<AppState>() {
        state.service().notify(SystemEvent::Backgrounded);
    }
}

#[cfg(target_os = "android")]
fn biometric_provider(app: &tauri::App) -> Box<dyn BiometricProvider> {
    Box::new(keystore::AndroidBiometrics::from_app(app.handle()))
}

#[cfg(not(target_os = "android"))]
fn biometric_provider(_app: &tauri::App) -> Box<dyn BiometricProvider> {
    Box::new(NoBiometrics)
}

#[cfg(target_os = "android")]
fn document_access(app: &tauri::App) -> Box<dyn DocumentAccess> {
    Box::new(documents::AndroidDocuments::from_app(app.handle()))
}

#[cfg(not(target_os = "android"))]
fn document_access(_app: &tauri::App) -> Box<dyn DocumentAccess> {
    Box::new(NoDocuments)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(keystore::init())
        .plugin(documents::init())
        .plugin(device_code::init());
    builder
        .on_window_event(lock_when_minimized)
        .setup(|app| {
            let directory = app.path().app_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            app.manage(AppState::new(
                directory.join("vault.mfa"),
                biometric_provider(app),
                document_access(app),
            ));
            spawn_idle_ticker(app.handle().clone());
            #[cfg(windows)]
            for window in app.webview_windows().values() {
                browser_shortcuts::disable(window)?;
                text_menu::limit_to_editing(window)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault_status,
            commands::list_otp_types,
            commands::create_vault,
            commands::rate_password,
            commands::unlock,
            commands::biometric_status,
            commands::biometric_enable,
            commands::biometric_disable,
            commands::unlock_with_biometric,
            commands::set_biometric_reprompt_days,
            commands::lock,
            commands::record_activity,
            commands::report_backgrounded,
            commands::report_foregrounded,
            commands::expect_system_screen,
            commands::set_idle_lock,
            commands::list_entries,
            commands::add_entry,
            commands::edit_entry,
            commands::delete_entry,
            commands::app_version,
            commands::device_code,
            commands::open_project_page,
            commands::list_folders,
            commands::add_folder,
            commands::edit_folder,
            commands::delete_folder,
            commands::preview_folder_merge,
            commands::merge_folders,
            commands::place_folder,
            commands::put_entry_in_folder,
            commands::move_entry,
            commands::move_folder,
            commands::advance_counter,
            commands::reveal_secret,
            commands::change_password,
            commands::draft_from_link,
            commands::draft_from_image,
            commands::add_draft,
            commands::check_duplicate,
            commands::check_draft_duplicate,
            commands::discard_drafts,
            commands::list_import_formats,
            commands::import_preview,
            commands::import_apply,
            commands::import_discard,
            commands::sync_status,
            commands::choose_sync_file,
            commands::sync_begin_turn_on,
            commands::sync_finish_turn_on,
            commands::sync_preview_join,
            commands::sync_finish_join,
            commands::sync_cancel,
            commands::sync_now,
            commands::sync_look,
            commands::sync_reveal_secret,
            commands::sync_turn_off,
            commands::sync_rename,
            commands::sync_set_default,
            commands::set_auto_sync,
            commands::sync_warnings_seen,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
