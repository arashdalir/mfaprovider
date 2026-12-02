//! The phone's documents (ADR-0029), reached through the Kotlin plugin `DocumentsPlugin`. What
//! travels over the bridge is the encrypted sync file as base64, and document addresses that
//! only this side ever sees.

// Only Android calls the bridge; the pure parts are still unit-tested on every platform.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mfa_sync::ProviderError;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct ReadReply {
    found: bool,
    bytes: String,
}

#[derive(Deserialize)]
struct PickReply {
    uri: String,
}

#[derive(Serialize)]
struct PickArgs {
    purpose: &'static str,
}

#[derive(Serialize)]
struct ReadArgs<'a> {
    uri: &'a str,
    limit: usize,
}

#[derive(Serialize)]
struct WriteArgs<'a> {
    uri: &'a str,
    bytes: String,
}

fn unavailable(what: &str) -> ProviderError {
    ProviderError::Unavailable(what.to_owned())
}

fn bytes_of(reply: ReadReply) -> Result<Option<Vec<u8>>, ProviderError> {
    if !reply.found {
        return Ok(None);
    }
    let bytes = STANDARD
        .decode(reply.bytes.as_bytes())
        .map_err(|_| unavailable("the document came back garbled"))?;
    Ok((!bytes.is_empty()).then_some(bytes))
}

#[cfg(target_os = "android")]
pub use android::{AndroidDocuments, init, pick};

#[cfg(target_os = "android")]
mod android {
    use tauri::plugin::{PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Runtime};

    use super::*;
    use crate::ipc::dto::SyncFilePurpose;
    use crate::ipc::sync_file::DocumentAccess;

    const ANDROID_PACKAGE: &str = "dev.area51.android.mfaprovider";
    const PLUGIN_CLASS: &str = "DocumentsPlugin";

    struct Handle<R: Runtime>(PluginHandle<R>);

    /// Registers the Kotlin plugin; must be added to the builder.
    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        tauri::plugin::Builder::new("documents")
            .setup(|app, api| {
                let handle = api.register_android_plugin(ANDROID_PACKAGE, PLUGIN_CLASS)?;
                app.manage(Handle(handle));
                Ok(())
            })
            .build()
    }

    /// Opens the system's file picker. `None` if the user cancelled or it failed; the address is kept with permission to use
    /// it again after a restart.
    pub async fn pick<R: Runtime>(app: &AppHandle<R>, purpose: SyncFilePurpose) -> Option<String> {
        let handle = app.state::<Handle<R>>().0.clone();
        let purpose = match purpose {
            SyncFilePurpose::Create => "create",
            SyncFilePurpose::Open => "open",
        };
        tauri::async_runtime::spawn_blocking(move || {
            handle
                .run_mobile_plugin::<PickReply>("pick", PickArgs { purpose })
                .ok()
                .map(|reply| reply.uri)
        })
        .await
        .ok()
        .flatten()
    }

    pub struct AndroidDocuments<R: Runtime>(PluginHandle<R>);

    impl<R: Runtime> AndroidDocuments<R> {
        pub fn from_app(app: &AppHandle<R>) -> Self {
            Self(app.state::<Handle<R>>().0.clone())
        }
    }

    impl<R: Runtime> DocumentAccess for AndroidDocuments<R> {
        fn read(&self, uri: &str, limit: usize) -> Result<Option<Vec<u8>>, ProviderError> {
            self.0
                .run_mobile_plugin::<ReadReply>("read", ReadArgs { uri, limit })
                .map_err(|_| unavailable("the document cannot be read"))
                .and_then(bytes_of)
        }

        fn write(&self, uri: &str, bytes: &[u8]) -> Result<(), ProviderError> {
            let args = WriteArgs {
                uri,
                bytes: STANDARD.encode(bytes),
            };
            self.0
                .run_mobile_plugin::<serde::de::IgnoredAny>("write", args)
                .map(|_| ())
                .map_err(|_| unavailable("the document cannot be written"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(found: bool, bytes: &str) -> ReadReply {
        ReadReply {
            found,
            bytes: bytes.to_owned(),
        }
    }

    #[test]
    fn a_missing_document_is_no_file() {
        assert_eq!(bytes_of(reply(false, "")).unwrap(), None);
    }

    #[test]
    fn an_empty_document_is_no_file() {
        assert_eq!(bytes_of(reply(true, "")).unwrap(), None);
    }

    #[test]
    fn content_comes_back_as_it_was_sent() {
        let sent = STANDARD.encode([1u8, 2, 3]);
        assert_eq!(bytes_of(reply(true, &sent)).unwrap(), Some(vec![1, 2, 3]));
    }

    #[test]
    fn garbled_content_is_unavailable_not_a_panic() {
        assert!(matches!(
            bytes_of(reply(true, "not base64!")),
            Err(ProviderError::Unavailable(_))
        ));
    }
}
