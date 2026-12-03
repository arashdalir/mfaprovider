//! Wire types between the Rust core and the UI (ADR-0012).
//!
//! Outgoing types carry display data and the current code, never a seed. A seed travels
//! in exactly two places: `secret_base32` in the `*Request` types (the user typing or
//! scanning it in) and `RevealedSecret` (the one command behind re-authentication).
//! `no_secrets` tests enforce this layout.

use std::collections::BTreeMap;

use mfa_core::otp::{OtpRegistry, ParamKind, ParamSpec, Params};
use mfa_core::password_strength::PasswordStrength;
use mfa_core::secret::Secret;
use mfa_core::vault::{
    CodeOutcome, Entry, EntryChanges, EntryCode, EntryId, JoinPreview, NewEntry, SyncSecret,
    VaultData,
};
use mfa_formats::otpauth::to_otpauth;
use mfa_formats::qr_encode::qr_svg;
use mfa_sync::RoundOutcome;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::error::{IpcError, IpcErrorCode};

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PasswordStrengthView {
    /// From 0, guessed almost at once, to 4.
    pub score: u8,
    pub warning: Option<String>,
}

impl From<PasswordStrength> for PasswordStrengthView {
    fn from(strength: PasswordStrength) -> Self {
        Self {
            score: strength.score,
            warning: strength.warning,
        }
    }
}

/// What the user is picking a sync file for.
#[derive(Clone, Copy, Debug, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncFilePurpose {
    /// A new file, to turn sync on.
    Create,
    /// An existing one, to join.
    Open,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncStatusView {
    /// Whether any sync target is turned on.
    pub enabled: bool,
    /// Where the default target's sync file is, for display.
    pub location: Option<String>,
    /// Every sync target this device has joined, the default first.
    pub targets: Vec<SyncTargetView>,
    pub auto: AutoSyncView,
}

/// How automatic sync is set and how the rounds have gone (ADR-0032).
#[derive(Debug, Serialize, TS)]
#[ts(export)]
// Independent facts for the screen, not a state.
#[allow(clippy::struct_excessive_bools)]
pub struct AutoSyncView {
    pub enabled: bool,
    pub interval_minutes: u32,
    /// The last round worked and nothing has been edited since it began.
    pub in_step: bool,
    /// Show the icon: sync is on and automatic sync is off, the device is not in step, or a
    /// warning has not been seen yet.
    pub needs_attention: bool,
    /// Unix milliseconds of the last round that worked, if one has since unlock.
    #[ts(type = "number | null")]
    pub last_good_ms: Option<i64>,
    pub problem: Option<SyncProblemView>,
    /// A warning of an earlier round the user has not seen yet.
    pub older_than_seen: bool,
    pub old_password_returned: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncProblemView {
    pub code: IpcErrorCode,
    #[ts(type = "number")]
    pub since_ms: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncTargetView {
    /// What the page passes back to name this target.
    pub id: String,
    /// What the user calls it.
    pub name: String,
    /// Where its sync file is, for display.
    pub location: String,
    /// What accounts and folders without a place of their own follow.
    pub is_default: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncJoinPreview {
    pub added: u32,
    pub duplicates: u32,
    pub removed: u32,
}

impl From<JoinPreview> for SyncJoinPreview {
    fn from(preview: JoinPreview) -> Self {
        let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
        Self {
            added: count(preview.added),
            duplicates: count(preview.duplicates),
            removed: count(preview.removed),
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
// Four independent facts about one round, as in `RoundOutcome`.
#[allow(clippy::struct_excessive_bools)]
pub struct SyncRoundView {
    pub wrote: bool,
    pub local_changed: bool,
    /// A read gave a file older than one this device has seen.
    pub older_than_seen: bool,
    /// A sync password this device replaced opens the file again.
    pub old_password_returned: bool,
    /// Targets that could not be synced, while the others were. Empty when all worked.
    pub failed: Vec<SyncFailureView>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncFailureView {
    pub target: String,
    pub name: String,
    pub code: IpcErrorCode,
}

impl From<RoundOutcome> for SyncRoundView {
    fn from(outcome: RoundOutcome) -> Self {
        Self {
            wrote: outcome.wrote,
            local_changed: outcome.local_changed,
            older_than_seen: outcome.older_than_seen,
            old_password_returned: outcome.old_password_returned,
            failed: Vec::new(),
        }
    }
}

/// What else a device password change did.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PasswordChangeView {
    /// Biometric unlock was on. Its wrap held the old vault key, so it is off now (ADR-0027).
    pub biometric_turned_off: bool,
}

/// What a second device or the recovery sheet needs. With the sync password and the file it
/// opens the sync file.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RevealedSyncSecret {
    pub sync_secret_text: String,
    pub qr_svg: Option<String>,
}

impl RevealedSyncSecret {
    pub fn of(secret: &SyncSecret) -> Self {
        Self {
            sync_secret_text: secret.to_text().to_string(),
            qr_svg: qr_svg(&secret.to_qr_payload()).ok(),
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum CodeState {
    Ready {
        text: String,
        /// Absent for counter-based codes, which change only when the user asks for the next.
        period_seconds: Option<u32>,
        seconds_remaining: Option<u32>,
    },
    /// No implementation for this entry's OTP type; the entry is kept untouched.
    Unsupported,
    Failed,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct EntryView {
    pub id: String,
    pub otp_type: String,
    pub issuer: String,
    pub account: String,
    pub icon: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
    /// The folder this account is in, if any.
    pub folder_id: Option<String>,
    /// Algorithm, digits, period, counter… — settings, not secrets.
    pub params: BTreeMap<String, String>,
    #[ts(type = "number")]
    pub created_at_ms: i64,
    #[ts(type = "number")]
    pub updated_at_ms: i64,
    pub code: CodeState,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct NewEntryRequest {
    pub otp_type: String,
    pub issuer: String,
    pub account: String,
    pub secret_base32: String,
    pub params: BTreeMap<String, String>,
    pub icon: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
}

/// Fields to change; `null` leaves a field as it is. The icon is removed with `clear_icon`.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct EntryChangesRequest {
    pub issuer: Option<String>,
    pub account: Option<String>,
    pub secret_base32: Option<String>,
    pub params: Option<BTreeMap<String, String>>,
    pub icon: Option<String>,
    pub clear_icon: bool,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
}

/// Whether biometric unlock can be used on this device, and where it stands.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BiometricStatus {
    /// The device offers it (a platform provider exists and a biometric is set up).
    pub available: bool,
    pub enabled: bool,
    /// Enabled, but the device password has not been typed for too long.
    pub password_due: bool,
    pub reprompt_days: u32,
}

/// How a candidate relates to an account the vault already holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DuplicateKind {
    /// Same name and same key: the account is already there.
    SameAccount,
    /// Same name, different key: perhaps a second account at the same service.
    SameNameOtherKey,
    /// Same key under another name: most likely the same account entered another way.
    SameKeyOtherName,
}

/// A vault account the candidate resembles; `matches` is its display name, never a secret.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DuplicateView {
    pub kind: DuplicateKind,
    pub matches: String,
}

/// The seed of one entry, returned only after the user re-enters the device password.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct RevealedSecret {
    pub secret_base32: String,
    /// The account as a QR code (SVG) another device can scan; absent for types without an
    /// `otpauth://` form. The link it encodes never leaves the core.
    pub qr_svg: Option<String>,
}

impl RevealedSecret {
    pub fn of(entry: &Entry) -> Self {
        Self {
            secret_base32: entry.secret.to_base32().to_string(),
            qr_svg: to_otpauth(entry).ok().and_then(|link| qr_svg(&link).ok()),
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ParamKindView {
    /// Bounds are limited to what fits in 32 bits, which no real parameter exceeds.
    Integer {
        min: u32,
        max: u32,
    },
    Choice {
        choices: Vec<String>,
    },
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ParamSpecView {
    pub name: String,
    pub kind: ParamKindView,
    pub default: String,
}

/// An OTP type the UI can offer, with the parameters its form should ask for.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct OtpTypeView {
    pub id: String,
    pub params: Vec<ParamSpecView>,
}

pub fn otp_type_views(registry: &OtpRegistry) -> Vec<OtpTypeView> {
    registry
        .types()
        .into_iter()
        .map(|otp_type| OtpTypeView {
            id: otp_type.id().to_owned(),
            params: otp_type.schema().iter().map(ParamSpecView::from).collect(),
        })
        .collect()
}

impl From<&ParamSpec> for ParamSpecView {
    fn from(spec: &ParamSpec) -> Self {
        let kind = match spec.kind {
            ParamKind::Integer { min, max } => ParamKindView::Integer {
                min: saturating_u32(min),
                max: saturating_u32(max),
            },
            ParamKind::Choice(choices) => ParamKindView::Choice {
                choices: choices.iter().map(|choice| (*choice).to_owned()).collect(),
            },
        };
        Self {
            name: spec.name.to_owned(),
            kind,
            default: spec.default.to_owned(),
        }
    }
}

/// An account read from a link or QR code, waiting for the user's confirmation. The secret
/// stays in Rust; only what the user may review and edit is shown.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DraftView {
    pub draft_id: u32,
    pub otp_type: String,
    pub issuer: String,
    pub account: String,
    pub params: BTreeMap<String, String>,
}

/// What the user may change before adding a draft; the secret and type are fixed.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct DraftEditsRequest {
    pub issuer: String,
    pub account: String,
    pub params: BTreeMap<String, String>,
    pub tags: Vec<String>,
    pub notes: String,
}

pub fn draft_views(drafts: &[NewEntry]) -> Vec<DraftView> {
    drafts
        .iter()
        .enumerate()
        .map(|(index, draft)| DraftView {
            draft_id: saturating_u32(index as u64),
            otp_type: draft.otp_type.clone(),
            issuer: draft.issuer.clone(),
            account: draft.account.clone(),
            params: draft
                .params
                .iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        })
        .collect()
}

/// The draft with the user's edits applied, as a definition ready to add. The secret is
/// copied (and wiped when that copy drops) so a rejected edit does not lose the draft.
pub fn apply_edits(draft: &NewEntry, edits: DraftEditsRequest) -> NewEntry {
    NewEntry {
        otp_type: draft.otp_type.clone(),
        issuer: edits.issuer,
        account: edits.account,
        secret: Secret::new(draft.secret.as_bytes().to_vec()),
        params: to_params(edits.params),
        icon: draft.icon.clone(),
        tags: edits.tags,
        notes: edits.notes,
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportFormatView {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportDecision {
    Skip,
    /// Add as a new entry (for duplicates and conflicts: keep both).
    Add,
    /// Overwrite the vault entry it matched.
    Replace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportStatus {
    New,
    /// Same name and secret as an entry already in the vault.
    DuplicateInVault,
    /// Same name and secret as an earlier item of this file.
    DuplicateInFile,
    /// Same name as a vault entry, but a different secret.
    Conflict,
    /// Already in the vault under a different name (same key, other issuer or account).
    AlreadyUnderOtherName,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportItemView {
    pub item_id: u32,
    /// Line number in the file.
    pub position: u32,
    pub otp_type: String,
    pub issuer: String,
    pub account: String,
    pub status: ImportStatus,
    /// The vault entry or earlier line it matches, by name only.
    pub matches: Option<String>,
    pub can_replace: bool,
    pub default_decision: ImportDecision,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SkippedItemView {
    pub position: u32,
    pub reason: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportPreview {
    pub items: Vec<ImportItemView>,
    pub skipped: Vec<SkippedItemView>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ImportChoice {
    pub item_id: u32,
    pub decision: ImportDecision,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ImportResult {
    pub added: u32,
    pub replaced: u32,
    pub skipped: u32,
}

pub fn entry_views(data: &VaultData, codes: Vec<EntryCode>) -> Vec<EntryView> {
    data.entries
        .iter()
        .zip(codes)
        .map(|(entry, code)| EntryView::new(entry, code.outcome))
        .collect()
}

impl EntryView {
    fn new(entry: &Entry, outcome: CodeOutcome) -> Self {
        Self {
            id: entry.id.to_string(),
            otp_type: entry.otp_type.clone(),
            issuer: entry.issuer.clone(),
            account: entry.account.clone(),
            icon: entry.icon.clone(),
            tags: entry.tags.clone(),
            notes: entry.notes.clone(),
            folder_id: entry.folder.map(|folder| folder.to_string()),
            params: entry
                .params
                .iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            created_at_ms: entry.created_at,
            updated_at_ms: entry.updated_at,
            code: CodeState::from(outcome),
        }
    }
}

impl From<CodeOutcome> for CodeState {
    fn from(outcome: CodeOutcome) -> Self {
        match outcome {
            CodeOutcome::Ready(live) => Self::Ready {
                text: live.code.as_str().to_owned(),
                period_seconds: live.validity.map(|v| saturating_u32(v.period_seconds)),
                seconds_remaining: live.validity.map(|v| saturating_u32(v.seconds_remaining)),
            },
            CodeOutcome::Unsupported => Self::Unsupported,
            CodeOutcome::Failed(_) => Self::Failed,
        }
    }
}

fn saturating_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub fn parse_entry_id(text: &str) -> Result<EntryId, IpcError> {
    EntryId::parse(text).ok_or_else(|| IpcError::invalid_input("not a valid entry id"))
}

fn parse_secret(text: &str) -> Result<Secret, IpcError> {
    Secret::from_base32(text).map_err(|_| IpcError::invalid_input("the secret is not valid base32"))
}

fn to_params(map: BTreeMap<String, String>) -> Params {
    map.iter().fold(Params::new(), |params, (name, value)| {
        params.with(name, value)
    })
}

impl TryFrom<NewEntryRequest> for NewEntry {
    type Error = IpcError;

    fn try_from(request: NewEntryRequest) -> Result<Self, IpcError> {
        Ok(Self {
            otp_type: request.otp_type,
            issuer: request.issuer,
            account: request.account,
            secret: parse_secret(&request.secret_base32)?,
            params: to_params(request.params),
            icon: request.icon,
            tags: request.tags,
            notes: request.notes,
        })
    }
}

impl TryFrom<EntryChangesRequest> for EntryChanges {
    type Error = IpcError;

    fn try_from(request: EntryChangesRequest) -> Result<Self, IpcError> {
        let icon = if request.clear_icon {
            Some(None)
        } else {
            request.icon.map(Some)
        };
        Ok(Self {
            issuer: request.issuer,
            account: request.account,
            secret: request
                .secret_base32
                .as_deref()
                .map(parse_secret)
                .transpose()?,
            params: request.params.map(to_params),
            icon,
            tags: request.tags,
            notes: request.notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use mfa_core::otp::OtpRegistry;

    use super::*;
    use crate::ipc::error::IpcErrorCode;

    const SEED: &[u8] = b"SuperSecretSeed!XY12";

    fn sample() -> (VaultData, EntryId) {
        let registry = OtpRegistry::with_builtins();
        let mut data = VaultData::empty(0);
        let id = EntryId::from_bytes([7; 16]);
        let new = NewEntry {
            otp_type: "totp".into(),
            issuer: "Example".into(),
            account: "me@example.com".into(),
            secret: Secret::new(SEED.to_vec()),
            params: Params::new(),
            icon: Some("example".into()),
            tags: vec!["work".into()],
            notes: "a note".into(),
        };
        data.add_entry(id, new, &registry, 1_700_000_000_123)
            .unwrap();
        (data, id)
    }

    fn views_at(data: &VaultData, now_ms: i64) -> Vec<EntryView> {
        let codes = data.codes(&OtpRegistry::with_builtins(), now_ms);
        entry_views(data, codes)
    }

    #[test]
    fn a_view_carries_display_data_and_the_current_code() {
        let (data, id) = sample();
        let views = views_at(&data, 59_000);
        let view = &views[0];
        assert_eq!(view.id, id.to_string());
        assert_eq!(view.issuer, "Example");
        assert_eq!(view.tags, ["work"]);
        let CodeState::Ready {
            text,
            period_seconds,
            seconds_remaining,
        } = &view.code
        else {
            panic!("expected a code, got {:?}", view.code);
        };
        assert_eq!(text.len(), 6);
        assert_eq!((*period_seconds, *seconds_remaining), (Some(30), Some(1)));
    }

    #[test]
    fn unsupported_and_failed_entries_are_marked_without_detail() {
        assert!(matches!(
            CodeState::from(CodeOutcome::Unsupported),
            CodeState::Unsupported
        ));
        let failed = CodeOutcome::Failed(mfa_core::otp::OtpError::EmptySecret);
        assert!(matches!(CodeState::from(failed), CodeState::Failed));
    }

    #[test]
    fn a_view_carries_the_entry_parameters() {
        let (mut data, id) = sample();
        let changes = EntryChanges {
            params: Some(Params::new().with("digits", "8").with("period", "60")),
            ..EntryChanges::default()
        };
        data.edit_entry(id, changes, &OtpRegistry::with_builtins(), 2)
            .unwrap();
        let json = serde_json::to_value(&views_at(&data, 0)[0]).unwrap();
        assert_eq!(
            json["params"],
            serde_json::json!({ "digits": "8", "period": "60" })
        );
    }

    #[test]
    fn timestamps_are_sent_as_json_numbers() {
        let (data, _) = sample();
        let json = serde_json::to_value(&views_at(&data, 0)[0]).unwrap();
        assert_eq!(
            json["created_at_ms"],
            serde_json::json!(1_700_000_000_123_i64)
        );
        assert!(json["updated_at_ms"].is_number());
    }

    #[test]
    fn code_state_is_tagged_by_state() {
        let (data, _) = sample();
        let json = serde_json::to_value(&views_at(&data, 0)[0]).unwrap();
        assert_eq!(json["code"]["state"], "ready");
        let unsupported = serde_json::to_value(CodeState::Unsupported).unwrap();
        assert_eq!(unsupported, serde_json::json!({ "state": "unsupported" }));
    }

    #[test]
    fn a_new_entry_request_becomes_a_core_entry_definition() {
        let request: NewEntryRequest = serde_json::from_value(serde_json::json!({
            "otp_type": "totp", "issuer": "I", "account": "a",
            "secret_base32": "MZXW6YTBOI", "params": { "digits": "8" },
            "icon": null, "tags": ["t"], "notes": ""
        }))
        .unwrap();
        let new = NewEntry::try_from(request).unwrap();
        assert_eq!(new.secret.as_bytes(), b"foobar");
        assert_eq!(new.params.get("digits"), Some("8"));
    }

    #[test]
    fn a_bad_secret_is_an_input_error_that_does_not_echo_it() {
        let request: NewEntryRequest = serde_json::from_value(serde_json::json!({
            "otp_type": "totp", "issuer": "I", "account": "a",
            "secret_base32": "not base32!!", "params": {},
            "icon": null, "tags": [], "notes": ""
        }))
        .unwrap();
        let error = NewEntry::try_from(request).unwrap_err();
        assert_eq!(error.code, IpcErrorCode::InvalidInput);
        assert!(!error.message.unwrap().contains("not base32!!"));
    }

    #[test]
    fn changes_translate_the_icon_cases() {
        let change = |icon: Option<&str>, clear_icon: bool| {
            EntryChanges::try_from(EntryChangesRequest {
                issuer: None,
                account: None,
                secret_base32: None,
                params: None,
                icon: icon.map(str::to_owned),
                clear_icon,
                tags: None,
                notes: None,
            })
            .unwrap()
            .icon
        };
        assert_eq!(change(None, false), None);
        assert_eq!(change(Some("i"), false), Some(Some("i".to_owned())));
        assert_eq!(change(Some("i"), true), Some(None));
        assert_eq!(change(None, true), Some(None));
    }

    #[test]
    fn otp_types_expose_their_parameter_schema() {
        let views = otp_type_views(&OtpRegistry::with_builtins());
        let ids: Vec<_> = views.iter().map(|view| view.id.as_str()).collect();
        assert_eq!(ids, ["hotp", "steam", "totp"]);
        let totp = views.iter().find(|view| view.id == "totp").unwrap();
        let period = totp.params.iter().find(|p| p.name == "period").unwrap();
        assert!(matches!(
            period.kind,
            ParamKindView::Integer { min: 1, max: 3600 }
        ));
        assert_eq!(period.default, "30");
        let algorithm = totp.params.iter().find(|p| p.name == "algorithm").unwrap();
        assert!(
            matches!(&algorithm.kind, ParamKindView::Choice { choices } if choices == &["SHA1", "SHA256", "SHA512"])
        );
        assert_eq!(
            views
                .iter()
                .find(|view| view.id == "steam")
                .unwrap()
                .params
                .len(),
            0
        );
    }

    #[test]
    fn huge_integer_bounds_saturate_instead_of_breaking_typescript() {
        let hotp = otp_type_views(&OtpRegistry::with_builtins())
            .into_iter()
            .find(|view| view.id == "hotp")
            .unwrap();
        let counter = hotp.params.iter().find(|p| p.name == "counter").unwrap();
        assert!(matches!(
            counter.kind,
            ParamKindView::Integer {
                min: 0,
                max: u32::MAX
            }
        ));
        let json = serde_json::to_value(counter).unwrap();
        assert_eq!(json["kind"]["max"], serde_json::json!(u32::MAX));
        assert_eq!(json["kind"]["kind"], "integer");
    }

    #[test]
    fn entry_ids_are_validated() {
        let (_, id) = sample();
        assert_eq!(parse_entry_id(&id.to_string()).unwrap(), id);
        assert_eq!(
            parse_entry_id("nope").unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
    }

    #[test]
    fn reveal_returns_the_seed_as_base32() {
        let (data, id) = sample();
        let revealed = RevealedSecret::of(data.entry(id).unwrap());
        assert_eq!(
            revealed.secret_base32,
            Secret::new(SEED.to_vec()).to_base32().as_str()
        );
    }

    #[test]
    fn reveal_also_returns_a_qr_picture_without_the_link_in_it() {
        let (data, id) = sample();
        let revealed = RevealedSecret::of(data.entry(id).unwrap());
        let picture = revealed.qr_svg.expect("a totp entry has a QR code");
        assert!(picture.contains("<svg"));
        assert!(!picture.contains(&revealed.secret_base32));
        assert!(!picture.contains("otpauth"));
    }

    #[test]
    fn a_type_without_a_link_form_has_no_qr_picture() {
        let (mut data, id) = sample();
        data.entries[0].otp_type = "mystery".into();
        let revealed = RevealedSecret::of(data.entry(id).unwrap());
        assert!(revealed.qr_svg.is_none());
    }
}
