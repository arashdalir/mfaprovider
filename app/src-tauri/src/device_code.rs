//! The short code that tells this device's password apart in a password manager (ADR-0021).
//! It comes from an id the system keeps through a reinstall; only the code leaves this module.

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Runtime};

const DOMAIN: &[u8] = b"mfa-provider device code\0";

/// Four hex characters, or `None` where the system offers no id.
pub fn read<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    system_id(app)
        .filter(|id| !id.trim().is_empty())
        .map(|id| code_of(id.trim()))
}

fn code_of(id: &str) -> String {
    let digest = Sha256::new()
        .chain_update(DOMAIN)
        .chain_update(id)
        .finalize();
    format!("{:02x}{:02x}", digest[0], digest[1])
}

#[cfg(windows)]
fn system_id<R: Runtime>(_app: &AppHandle<R>) -> Option<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Cryptography")
        .and_then(|key| key.get_value("MachineGuid"))
        .ok()
}

#[cfg(target_os = "android")]
fn system_id<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    android::android_id(app)
}

#[cfg(not(any(windows, target_os = "android")))]
fn system_id<R: Runtime>(_app: &AppHandle<R>) -> Option<String> {
    None
}

#[cfg(target_os = "android")]
pub use android::init;

#[cfg(target_os = "android")]
mod android {
    use serde::Deserialize;
    use tauri::plugin::{PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Runtime};

    #[derive(Deserialize)]
    struct IdReply {
        id: String,
    }

    struct Handle<R: Runtime>(PluginHandle<R>);

    /// Registers the Kotlin plugin; must be added to the builder.
    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        tauri::plugin::Builder::new("device-id")
            .setup(|app, api| {
                let handle = api
                    .register_android_plugin("dev.area51.android.mfaprovider", "DeviceIdPlugin")?;
                app.manage(Handle(handle));
                Ok(())
            })
            .build()
    }

    pub fn android_id<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
        app.state::<Handle<R>>()
            .0
            .run_mobile_plugin::<IdReply>("read", ())
            .ok()
            .map(|reply| reply.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_four_hex_characters_and_always_the_same_for_one_id() {
        let code = code_of("0123456789abcdef");
        assert_eq!(code, code_of("0123456789abcdef"));
        assert_eq!(code.len(), 4);
        assert!(code.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(code, code_of("fedcba9876543210"));
    }
}
