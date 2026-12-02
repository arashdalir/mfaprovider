//! CBOR payload and padding (ADR-0011, docs/specs/vault-format-v1.md).

use std::collections::BTreeMap;

use ciborium::value::Integer;
use ciborium::Value;
use zeroize::{Zeroize, Zeroizing};

use super::error::VaultError;
use super::migrate::{self, CURRENT_VERSION};
use super::model::{Entry, EntryId, Extra, Folder, Placement, Tombstone, VaultData};
use super::sync_secret::SyncSecret;
use super::sync_state::{PasswordChange, ProviderConfig, SyncState};
use crate::otp::Params;
use crate::secret::Secret;

const PAYLOAD_VERSION: i64 = CURRENT_VERSION;
/// The sync file's payload holds only shared data, which version 3 did not change, so it stays
/// at 2 and devices on version 2 can still read what a version 3 device writes.
const SHARED_PAYLOAD_VERSION: i64 = 2;
const ACCOUNT_TYPE: &str = "account";
const FOLDER_TYPE: &str = "folder";
const PAD_BLOCK: usize = 1024;
const PAD_MARKER: u8 = 0x80;

const PAYLOAD_KEYS: [&str; 7] = [
    "v",
    "created_at",
    "updated_at",
    "items",
    "tombstones",
    SYNC_KEY,
    PLACEMENTS_KEY,
];
const SYNC_KEY: &str = "syncs";
const PLACEMENTS_KEY: &str = "placements";
const ENTRY_KEYS: [&str; 13] = [
    "type",
    "parent",
    "id",
    "otp_type",
    "issuer",
    "account",
    "secret",
    "params",
    "icon",
    "tags",
    "notes",
    "created_at",
    "updated_at",
];

const FOLDER_KEYS: [&str; 8] = [
    "type",
    "id",
    "name",
    "color",
    "icon",
    "parent",
    "created_at",
    "updated_at",
];

fn invalid(message: impl Into<String>) -> VaultError {
    VaultError::InvalidPayload(message.into())
}

/// Serialises to deterministic CBOR (map keys in ascending order).
pub(super) fn encode(data: &VaultData) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    reject_colliding_extras(data)?;
    let mut fields = shared_fields(data);
    fields.insert("v".to_owned(), int(PAYLOAD_VERSION));
    if !data.syncs.is_empty() {
        fields.insert(
            SYNC_KEY.to_owned(),
            Value::Array(data.syncs.iter().map(sync_value).collect()),
        );
    }
    if !data.placements.is_empty() {
        fields.insert(
            PLACEMENTS_KEY.to_owned(),
            Value::Array(
                data.placements
                    .iter()
                    .map(|(id, placement)| placement_value(*id, *placement))
                    .collect(),
            ),
        );
    }
    let tree = WipedOnDrop(map_value(fields, &data.extra));
    to_cbor(&tree.0)
}

#[cfg(test)]
pub(super) fn decode(bytes: &[u8]) -> Result<VaultData, VaultError> {
    decode_versioned(bytes).map(|(data, _)| data)
}

/// The vault and the format version it was written in, which is older than the current one
/// when the vault was migrated on the way.
pub(super) fn decode_versioned(bytes: &[u8]) -> Result<(VaultData, i64), VaultError> {
    let mut fields = Fields::parse(from_cbor(bytes)?, "payload")?;
    let version = fields.int("v")?;
    migrate::upgrade(version, &mut fields.0)?;
    let syncs = fields
        .0
        .remove(SYNC_KEY)
        .map(decode_syncs)
        .transpose()?
        .unwrap_or_default();
    let placements = fields
        .0
        .remove(PLACEMENTS_KEY)
        .map(decode_placements)
        .transpose()?
        .unwrap_or_default();
    let data = VaultData {
        syncs,
        placements,
        ..decode_vault_fields(fields)?
    };
    Ok((data, version))
}

/// The fields every copy of a vault shares; `sync` is left empty.
fn decode_vault_fields(mut fields: Fields) -> Result<VaultData, VaultError> {
    let created_at = fields.int("created_at")?;
    let updated_at = fields.int("updated_at")?;
    let (entries, folders, unknown_items) = decode_items(fields.array("items")?)?;
    let tombstones = fields
        .array("tombstones")?
        .into_iter()
        .map(decode_tombstone)
        .collect::<Result<_, _>>()?;
    Ok(VaultData {
        created_at,
        updated_at,
        entries,
        folders,
        unknown_items,
        tombstones,
        syncs: Vec::new(),
        placements: BTreeMap::new(),
        extra: fields.into_extra(),
    })
}

/// The payload of a sync file: the vault's shared data under a revision number.
pub(super) fn encode_shared(
    data: &VaultData,
    revision: u64,
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    reject_colliding_extras(data)?;
    let vault = map_value(shared_fields(data), &data.extra);
    let tree = WipedOnDrop(map_value(
        BTreeMap::from([
            ("v".to_owned(), int(SHARED_PAYLOAD_VERSION)),
            ("revision".to_owned(), Value::Integer(revision.into())),
            ("vault".to_owned(), vault),
        ]),
        &Extra::new(),
    ));
    to_cbor(&tree.0)
}

pub(super) fn decode_shared(bytes: &[u8]) -> Result<(u64, VaultData), VaultError> {
    let mut fields = Fields::parse(from_cbor(bytes)?, "payload")?;
    let version = fields.int("v")?;
    if !(1..=SHARED_PAYLOAD_VERSION).contains(&version) {
        return Err(VaultError::UnsupportedPayloadVersion(version));
    }
    let revision = u64::try_from(fields.int("revision")?)
        .ok()
        .filter(|revision| *revision > 0)
        .ok_or_else(|| invalid("`revision` must be 1 or more"))?;
    let mut vault = Fields::parse(fields.take("vault")?, "vault")?;
    migrate::upgrade(version, &mut vault.0)?;
    if vault.0.contains_key(SYNC_KEY) || vault.0.contains_key(PLACEMENTS_KEY) {
        return Err(invalid(
            "a sync file must not hold a device's sync settings",
        ));
    }
    // A field this version cannot keep would be lost on the next write.
    if !fields.into_extra().is_empty() {
        return Err(invalid("unknown field beside the vault"));
    }
    Ok((revision, decode_vault_fields(vault)?))
}

fn to_cbor(value: &Value) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let mut bytes = Zeroizing::new(Vec::new());
    ciborium::into_writer(value, &mut *bytes).map_err(|_| invalid("encoding failed"))?;
    Ok(bytes)
}

fn from_cbor(bytes: &[u8]) -> Result<Value, VaultError> {
    let mut reader = bytes;
    let value = ciborium::from_reader(&mut reader).map_err(|_| invalid("not valid CBOR"))?;
    if !reader.is_empty() {
        return Err(invalid("trailing data after the payload"));
    }
    Ok(value)
}

/// Appends `0x80` and zeros up to the next multiple of 1024 bytes.
pub(super) fn pad(payload: &[u8]) -> Zeroizing<Vec<u8>> {
    let mut padded = Zeroizing::new(Vec::with_capacity(payload.len() + PAD_BLOCK));
    padded.extend_from_slice(payload);
    padded.push(PAD_MARKER);
    let padded_length = padded.len().next_multiple_of(PAD_BLOCK);
    padded.resize(padded_length, 0);
    padded
}

pub(super) fn unpad(padded: &[u8]) -> Result<&[u8], VaultError> {
    let marker = padded
        .iter()
        .rposition(|byte| *byte != 0)
        .filter(|index| padded[*index] == PAD_MARKER)
        .ok_or_else(|| invalid("bad padding"))?;
    Ok(&padded[..marker])
}

// ---- encoding ----

/// Wipes secret bytes in the intermediate tree, however encoding ends.
struct WipedOnDrop(Value);

impl Drop for WipedOnDrop {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

fn wipe(value: &mut Value) {
    match value {
        Value::Bytes(bytes) => bytes.zeroize(),
        Value::Array(items) => items.iter_mut().for_each(wipe),
        Value::Map(pairs) => pairs.iter_mut().for_each(|(key, val)| {
            wipe(key);
            wipe(val);
        }),
        Value::Tag(_, inner) => wipe(inner),
        _ => {}
    }
}

fn reject_colliding_extras(data: &VaultData) -> Result<(), VaultError> {
    let collides = |extra: &Extra, known: &[&str]| known.iter().any(|key| extra.contains_key(*key));
    if collides(&data.extra, &PAYLOAD_KEYS)
        || data
            .entries
            .iter()
            .any(|entry| collides(&entry.extra, &ENTRY_KEYS))
        || data
            .folders
            .iter()
            .any(|folder| collides(&folder.extra, &FOLDER_KEYS))
    {
        return Err(invalid("an unknown field collides with a known field"));
    }
    Ok(())
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn int(value: i64) -> Value {
    Value::Integer(Integer::from(value))
}

fn map_value(mut fields: BTreeMap<String, Value>, extra: &Extra) -> Value {
    fields.extend(
        extra
            .iter()
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    Value::Map(
        fields
            .into_iter()
            .map(|(key, value)| (Value::Text(key), value))
            .collect(),
    )
}

fn shared_fields(data: &VaultData) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("created_at".to_owned(), int(data.created_at)),
        ("updated_at".to_owned(), int(data.updated_at)),
        ("items".to_owned(), Value::Array(item_values(data))),
        (
            "tombstones".to_owned(),
            Value::Array(data.tombstones.iter().map(tombstone_value).collect()),
        ),
    ])
}

/// Folders first, then accounts in display order, then records of types this version does not
/// know, which are written back exactly as they were read.
fn item_values(data: &VaultData) -> Vec<Value> {
    data.folders
        .iter()
        .map(folder_value)
        .chain(data.entries.iter().map(entry_value))
        .chain(data.unknown_items.iter().cloned())
        .collect()
}

fn folder_value(folder: &Folder) -> Value {
    let mut fields = BTreeMap::from([
        ("type".to_owned(), text(FOLDER_TYPE)),
        ("id".to_owned(), Value::Bytes(folder.id.as_bytes().to_vec())),
        ("name".to_owned(), text(&folder.name)),
        ("color".to_owned(), text(&folder.color)),
        ("icon".to_owned(), text(&folder.icon)),
        ("created_at".to_owned(), int(folder.created_at)),
        ("updated_at".to_owned(), int(folder.updated_at)),
    ]);
    if let Some(parent) = folder.parent {
        fields.insert(
            "parent".to_owned(),
            Value::Bytes(parent.as_bytes().to_vec()),
        );
    }
    map_value(fields, &folder.extra)
}

fn placement_value(id: EntryId, placement: Placement) -> Value {
    let mut fields = BTreeMap::from([("id".to_owned(), Value::Bytes(id.as_bytes().to_vec()))]);
    if let Placement::Target(target) = placement {
        fields.insert("target".to_owned(), Value::Bytes(target.to_vec()));
    }
    map_value(fields, &Extra::new())
}

fn sync_value(sync: &SyncState) -> Value {
    let mut fields = BTreeMap::from([
        ("name".to_owned(), text(&sync.name)),
        ("sync_id".to_owned(), Value::Bytes(sync.sync_id.to_vec())),
        (
            "master_key".to_owned(),
            Value::Bytes(sync.master_key.to_vec()),
        ),
        (
            "sync_secret".to_owned(),
            Value::Bytes(sync.sync_secret.as_bytes().to_vec()),
        ),
        ("provider".to_owned(), provider_value(&sync.provider)),
        (
            "highest_revision".to_owned(),
            Value::Integer(sync.highest_revision.into()),
        ),
    ]);
    if let Some(change) = &sync.password_change {
        fields.insert("password_change".to_owned(), password_change_value(change));
    }
    map_value(fields, &Extra::new())
}

fn password_change_value(change: &PasswordChange) -> Value {
    let old_locks = change
        .old_locks
        .iter()
        .map(|lock| Value::Bytes(lock.to_vec()))
        .collect();
    map_value(
        BTreeMap::from([
            (
                "new_lock".to_owned(),
                Value::Bytes(change.new_lock.to_vec()),
            ),
            ("old_locks".to_owned(), Value::Array(old_locks)),
        ]),
        &Extra::new(),
    )
}

fn provider_value(provider: &ProviderConfig) -> Value {
    let settings = provider
        .settings()
        .map(|(name, value)| (name.to_owned(), text(value)))
        .collect();
    map_value(
        BTreeMap::from([
            ("kind".to_owned(), text(provider.kind())),
            ("settings".to_owned(), map_value(settings, &Extra::new())),
        ]),
        &Extra::new(),
    )
}

fn entry_value(entry: &Entry) -> Value {
    let mut fields = BTreeMap::from([
        ("type".to_owned(), text(ACCOUNT_TYPE)),
        ("id".to_owned(), Value::Bytes(entry.id.as_bytes().to_vec())),
        ("otp_type".to_owned(), text(&entry.otp_type)),
        ("issuer".to_owned(), text(&entry.issuer)),
        ("account".to_owned(), text(&entry.account)),
        (
            "secret".to_owned(),
            Value::Bytes(entry.secret.as_bytes().to_vec()),
        ),
        ("params".to_owned(), params_value(&entry.params)),
        (
            "tags".to_owned(),
            Value::Array(entry.tags.iter().map(|tag| text(tag)).collect()),
        ),
        ("notes".to_owned(), text(&entry.notes)),
        ("created_at".to_owned(), int(entry.created_at)),
        ("updated_at".to_owned(), int(entry.updated_at)),
    ]);
    if let Some(icon) = &entry.icon {
        fields.insert("icon".to_owned(), text(icon));
    }
    if let Some(folder) = entry.folder {
        fields.insert(
            "parent".to_owned(),
            Value::Bytes(folder.as_bytes().to_vec()),
        );
    }
    map_value(fields, &entry.extra)
}

fn params_value(params: &Params) -> Value {
    Value::Map(
        params
            .iter()
            .map(|(name, value)| (text(name), text(value)))
            .collect(),
    )
}

fn tombstone_value(tombstone: &Tombstone) -> Value {
    map_value(
        BTreeMap::from([
            (
                "id".to_owned(),
                Value::Bytes(tombstone.id.as_bytes().to_vec()),
            ),
            ("deleted_at".to_owned(), int(tombstone.deleted_at)),
        ]),
        &Extra::new(),
    )
}

// ---- decoding ----

struct Fields(BTreeMap<String, Value>);

impl Fields {
    fn parse(value: Value, what: &str) -> Result<Self, VaultError> {
        let Value::Map(pairs) = value else {
            return Err(invalid(format!("{what} must be a map")));
        };
        let mut fields = BTreeMap::new();
        for (key, value) in pairs {
            let Value::Text(key) = key else {
                return Err(invalid(format!("{what} has a non-text key")));
            };
            if fields.insert(key.clone(), value).is_some() {
                return Err(invalid(format!("{what} repeats the key `{key}`")));
            }
        }
        Ok(Self(fields))
    }

    fn take(&mut self, key: &str) -> Result<Value, VaultError> {
        self.0
            .remove(key)
            .ok_or_else(|| invalid(format!("missing field `{key}`")))
    }

    fn text(&mut self, key: &str) -> Result<String, VaultError> {
        match self.take(key)? {
            Value::Text(text) => Ok(text),
            _ => Err(wrong_type(key, "text")),
        }
    }

    fn optional_text(&mut self, key: &str) -> Result<Option<String>, VaultError> {
        match self.0.remove(key) {
            None => Ok(None),
            Some(Value::Text(text)) => Ok(Some(text)),
            Some(_) => Err(wrong_type(key, "text")),
        }
    }

    fn bytes(&mut self, key: &str) -> Result<Vec<u8>, VaultError> {
        match self.take(key)? {
            Value::Bytes(bytes) => Ok(bytes),
            _ => Err(wrong_type(key, "bytes")),
        }
    }

    fn fixed_bytes<const N: usize>(&mut self, key: &str) -> Result<[u8; N], VaultError> {
        let bytes = Zeroizing::new(self.bytes(key)?);
        <[u8; N]>::try_from(bytes.as_slice())
            .map_err(|_| invalid(format!("`{key}` must be {N} bytes")))
    }

    fn id(&mut self, key: &str) -> Result<EntryId, VaultError> {
        let bytes = self.bytes(key)?;
        <[u8; 16]>::try_from(bytes.as_slice())
            .map(EntryId::from_bytes)
            .map_err(|_| invalid(format!("`{key}` must be 16 bytes")))
    }

    fn optional_id(&mut self, key: &str) -> Result<Option<EntryId>, VaultError> {
        if self.0.contains_key(key) {
            self.id(key).map(Some)
        } else {
            Ok(None)
        }
    }

    fn int(&mut self, key: &str) -> Result<i64, VaultError> {
        match self.take(key)? {
            Value::Integer(integer) => {
                i64::try_from(integer).map_err(|_| invalid(format!("`{key}` is out of range")))
            }
            _ => Err(wrong_type(key, "an integer")),
        }
    }

    fn array(&mut self, key: &str) -> Result<Vec<Value>, VaultError> {
        match self.take(key)? {
            Value::Array(items) => Ok(items),
            _ => Err(wrong_type(key, "an array")),
        }
    }

    fn into_extra(self) -> Extra {
        self.0
    }
}

fn wrong_type(key: &str, expected: &str) -> VaultError {
    invalid(format!("`{key}` must be {expected}"))
}

fn decode_placements(value: Value) -> Result<BTreeMap<EntryId, Placement>, VaultError> {
    let Value::Array(items) = value else {
        return Err(wrong_type(PLACEMENTS_KEY, "a list"));
    };
    items.into_iter().map(decode_placement).collect()
}

fn decode_placement(value: Value) -> Result<(EntryId, Placement), VaultError> {
    let mut fields = Fields::parse(value, "placement")?;
    let id = fields.id("id")?;
    let placement = if fields.0.contains_key("target") {
        Placement::Target(fields.fixed_bytes("target")?)
    } else {
        Placement::Local
    };
    if !fields.into_extra().is_empty() {
        return Err(invalid("unknown placement field"));
    }
    Ok((id, placement))
}

fn decode_syncs(value: Value) -> Result<Vec<SyncState>, VaultError> {
    let Value::Array(targets) = value else {
        return Err(wrong_type(SYNC_KEY, "a list"));
    };
    targets.into_iter().map(decode_sync).collect()
}

fn decode_sync(value: Value) -> Result<SyncState, VaultError> {
    let mut fields = Fields::parse(value, "sync")?;
    let state = SyncState {
        name: fields.text("name")?,
        sync_id: fields.fixed_bytes("sync_id")?,
        master_key: Zeroizing::new(fields.fixed_bytes("master_key")?),
        sync_secret: SyncSecret::from_bytes(fields.fixed_bytes("sync_secret")?),
        provider: decode_provider(fields.take("provider")?)?,
        highest_revision: u64::try_from(fields.int("highest_revision")?)
            .map_err(|_| invalid("`highest_revision` is out of range"))?,
        password_change: fields
            .0
            .remove("password_change")
            .map(decode_password_change)
            .transpose()?,
    };
    if !fields.into_extra().is_empty() {
        return Err(invalid("unknown sync setting"));
    }
    Ok(state)
}

fn decode_password_change(value: Value) -> Result<PasswordChange, VaultError> {
    let mut fields = Fields::parse(value, "password change")?;
    let change = PasswordChange {
        new_lock: fields.fixed_bytes("new_lock")?,
        old_locks: fields
            .array("old_locks")?
            .into_iter()
            .map(|lock| match lock {
                Value::Bytes(bytes) => bytes
                    .try_into()
                    .map_err(|_| invalid("an old lock must be 32 bytes")),
                _ => Err(wrong_type("old_locks", "a list of bytes")),
            })
            .collect::<Result<_, _>>()?,
    };
    if !fields.into_extra().is_empty() {
        return Err(invalid("unknown password change field"));
    }
    Ok(change)
}

fn decode_provider(value: Value) -> Result<ProviderConfig, VaultError> {
    let mut fields = Fields::parse(value, "sync provider")?;
    let kind = fields.text("kind")?;
    let mut settings = Fields::parse(fields.take("settings")?, "sync provider settings")?;
    let names: Vec<String> = settings.0.keys().cloned().collect();
    let values = names
        .iter()
        .map(|name| settings.text(name).map(Zeroizing::new))
        .collect::<Result<Vec<_>, _>>()?;
    if !fields.into_extra().is_empty() {
        return Err(invalid("unknown sync provider field"));
    }
    Ok(ProviderConfig::new(
        kind,
        names
            .iter()
            .map(String::as_str)
            .zip(values.iter().map(|value| value.as_str())),
    ))
}

fn decode_entry(value: Value) -> Result<Entry, VaultError> {
    let mut fields = Fields::parse(value, "entry")?;
    fields.take("type")?;
    Ok(Entry {
        id: fields.id("id")?,
        otp_type: fields.text("otp_type")?,
        issuer: fields.text("issuer")?,
        account: fields.text("account")?,
        secret: Secret::new(fields.bytes("secret")?),
        params: decode_params(fields.take("params")?)?,
        icon: fields.optional_text("icon")?,
        tags: decode_tags(fields.array("tags")?)?,
        notes: fields.text("notes")?,
        folder: fields.optional_id("parent")?,
        created_at: fields.int("created_at")?,
        updated_at: fields.int("updated_at")?,
        extra: fields.into_extra(),
    })
}

type Items = (Vec<Entry>, Vec<Folder>, Vec<Value>);

/// Sorts the typed records. A type this version does not know is kept whole.
fn decode_items(items: Vec<Value>) -> Result<Items, VaultError> {
    let (mut entries, mut folders, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
    for item in items {
        match item_type(&item)?.as_str() {
            ACCOUNT_TYPE => entries.push(decode_entry(item)?),
            FOLDER_TYPE => folders.push(decode_folder(item)?),
            _ => unknown.push(item),
        }
    }
    Ok((entries, folders, unknown))
}

fn item_type(item: &Value) -> Result<String, VaultError> {
    let Value::Map(pairs) = item else {
        return Err(invalid("an item must be a map"));
    };
    pairs
        .iter()
        .find_map(|(key, value)| match (key, value) {
            (Value::Text(name), Value::Text(kind)) if name == "type" => Some(kind.clone()),
            _ => None,
        })
        .ok_or_else(|| invalid("an item has no `type`"))
}

fn decode_folder(value: Value) -> Result<Folder, VaultError> {
    let mut fields = Fields::parse(value, "folder")?;
    fields.take("type")?;
    Ok(Folder {
        id: fields.id("id")?,
        name: fields.text("name")?,
        color: fields.text("color")?,
        icon: fields.text("icon")?,
        parent: fields.optional_id("parent")?,
        created_at: fields.int("created_at")?,
        updated_at: fields.int("updated_at")?,
        extra: fields.into_extra(),
    })
}

fn decode_tombstone(value: Value) -> Result<Tombstone, VaultError> {
    let mut fields = Fields::parse(value, "tombstone")?;
    Ok(Tombstone {
        id: fields.id("id")?,
        deleted_at: fields.int("deleted_at")?,
    })
}

fn decode_params(value: Value) -> Result<Params, VaultError> {
    let Value::Map(pairs) = value else {
        return Err(wrong_type("params", "a map"));
    };
    pairs
        .into_iter()
        .try_fold(Params::new(), |params, pair| match pair {
            (Value::Text(name), Value::Text(value)) => Ok(params.with(&name, &value)),
            _ => Err(invalid("`params` must map text to text")),
        })
}

fn decode_tags(items: Vec<Value>) -> Result<Vec<String>, VaultError> {
    items
        .into_iter()
        .map(|item| match item {
            Value::Text(tag) => Ok(tag),
            _ => Err(invalid("`tags` must contain only text")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{id, sample_vault};
    use super::*;
    use crate::vault::sync_state::PasswordChange;
    use crate::vault::test_support::sync_state;

    fn encoded(value: &Value) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(value, &mut bytes).unwrap();
        bytes
    }

    fn base_payload() -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("v".into(), int(2)),
            ("created_at".into(), int(1)),
            ("updated_at".into(), int(2)),
            ("items".into(), Value::Array(Vec::new())),
            ("tombstones".into(), Value::Array(Vec::new())),
        ])
    }

    /// A version-1 payload as the first app wrote it: accounts under `entries`, untyped.
    fn v1_payload(entries: Vec<Value>) -> BTreeMap<String, Value> {
        let mut fields = base_payload();
        fields.insert("v".into(), int(1));
        fields.remove("items");
        fields.insert("entries".into(), Value::Array(entries));
        fields
    }

    fn v1_entry(account: &str) -> Value {
        Value::Map(vec![
            (text("id"), Value::Bytes(vec![7; 16])),
            (text("otp_type"), text("totp")),
            (text("issuer"), text("Example")),
            (text("account"), text(account)),
            (text("secret"), Value::Bytes(vec![1, 2, 3])),
            (text("params"), Value::Map(Vec::new())),
            (text("tags"), Value::Array(Vec::new())),
            (text("notes"), text("")),
            (text("created_at"), int(5)),
            (text("updated_at"), int(6)),
        ])
    }

    fn payload_bytes(fields: BTreeMap<String, Value>) -> Vec<u8> {
        encoded(&map_value(fields, &Extra::new()))
    }

    #[test]
    fn round_trips_entries_tombstones_and_unknown_fields() {
        let original = sample_vault();
        let decoded = decode(&encode(&original).unwrap()).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn encoding_is_deterministic() {
        let data = sample_vault();
        assert_eq!(*encode(&data).unwrap(), *encode(&data).unwrap());
    }

    #[test]
    fn empty_vault_round_trips() {
        let data = VaultData::empty(42);
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);
    }

    #[test]
    fn unknown_field_names_that_shadow_known_ones_are_refused() {
        let mut data = sample_vault();
        data.entries[0].extra.insert("secret".into(), Value::Null);
        assert!(matches!(encode(&data), Err(VaultError::InvalidPayload(_))));
    }

    #[test]
    fn newer_payload_versions_are_refused() {
        let mut fields = base_payload();
        fields.insert("v".into(), int(4));
        assert_eq!(
            decode(&payload_bytes(fields)),
            Err(VaultError::UnsupportedPayloadVersion(4))
        );
    }

    #[test]
    fn missing_and_mistyped_fields_are_refused() {
        let mut missing = base_payload();
        missing.remove("items");
        assert!(
            matches!(decode(&payload_bytes(missing)), Err(VaultError::InvalidPayload(m)) if m.contains("items"))
        );

        let mut mistyped = base_payload();
        mistyped.insert("created_at".into(), text("yesterday"));
        assert!(matches!(
            decode(&payload_bytes(mistyped)),
            Err(VaultError::InvalidPayload(_))
        ));
    }

    #[test]
    fn entry_ids_must_be_sixteen_bytes() {
        let mut data = sample_vault();
        data.entries.truncate(1);
        let mut tree = map_value(shared_fields(&data), &data.extra);
        let Value::Map(pairs) = &mut tree else {
            unreachable!()
        };
        pairs.push((text("v"), int(2)));
        let Value::Map(pairs) = &mut tree else {
            unreachable!()
        };
        let entries = pairs.iter_mut().find(|(k, _)| *k == text("items")).unwrap();
        let Value::Array(items) = &mut entries.1 else {
            unreachable!()
        };
        let Value::Map(entry) = items
            .iter_mut()
            .find(|item| matches!(item, Value::Map(fields) if fields.contains(&(text("type"), text("account")))))
            .unwrap()
        else {
            unreachable!()
        };
        entry.iter_mut().find(|(k, _)| *k == text("id")).unwrap().1 = Value::Bytes(vec![1, 2, 3]);
        assert!(
            matches!(decode(&encoded(&tree)), Err(VaultError::InvalidPayload(m)) if m.contains("16 bytes"))
        );
    }

    #[test]
    fn a_version_1_payload_opens_as_the_same_accounts_without_folders() {
        let data = decode(&payload_bytes(v1_payload(vec![
            v1_entry("a"),
            v1_entry("b"),
        ])))
        .unwrap();

        let accounts: Vec<_> = data
            .entries
            .iter()
            .map(|entry| entry.account.as_str())
            .collect();
        assert_eq!(accounts, ["a", "b"]);
        assert_eq!(data.folders, vec![]);
        assert!(data.entries.iter().all(|entry| entry.folder.is_none()));
        assert_eq!(data.unknown_items, vec![]);
    }

    #[test]
    fn a_version_1_payload_is_written_back_as_the_current_version() {
        let data = decode(&payload_bytes(v1_payload(vec![v1_entry("a")]))).unwrap();

        let Value::Map(pairs) = from_cbor(&encode(&data).unwrap()).unwrap() else {
            panic!("not a map");
        };
        assert!(pairs.contains(&(text("v"), int(CURRENT_VERSION))));
        assert!(!pairs.iter().any(|(key, _)| *key == text("entries")));
    }

    #[test]
    fn a_version_1_sync_payload_is_migrated_inside_its_vault() {
        let mut vault = v1_payload(vec![v1_entry("a")]);
        vault.remove("v");
        let shared = BTreeMap::from([
            ("v".to_owned(), int(1)),
            ("revision".to_owned(), int(3)),
            ("vault".to_owned(), map_value(vault, &Extra::new())),
        ]);

        let (revision, data) = decode_shared(&payload_bytes(shared)).unwrap();

        assert_eq!(revision, 3);
        assert_eq!(data.entries.len(), 1);
    }

    #[test]
    fn a_newer_sync_payload_is_refused() {
        let shared = BTreeMap::from([
            ("v".to_owned(), int(3)),
            ("revision".to_owned(), int(1)),
            (
                "vault".to_owned(),
                map_value(BTreeMap::new(), &Extra::new()),
            ),
        ]);
        assert_eq!(
            decode_shared(&payload_bytes(shared)).unwrap_err(),
            VaultError::UnsupportedPayloadVersion(3)
        );
    }

    #[test]
    fn an_item_without_a_type_is_refused() {
        let mut fields = base_payload();
        fields.insert("items".into(), Value::Array(vec![Value::Map(Vec::new())]));
        assert!(matches!(
            decode(&payload_bytes(fields)),
            Err(VaultError::InvalidPayload(m)) if m.contains("type")
        ));
    }

    #[test]
    fn a_record_of_an_unknown_type_is_kept_exactly() {
        let odd = Value::Map(vec![
            (text("type"), text("passkey")),
            (text("blob"), Value::Bytes(vec![1, 2, 3])),
        ]);
        let mut fields = base_payload();
        fields.insert("items".into(), Value::Array(vec![odd.clone()]));

        let data = decode(&payload_bytes(fields)).unwrap();

        assert_eq!(data.unknown_items, vec![odd.clone()]);
        assert_eq!(
            decode(&encode(&data).unwrap()).unwrap().unknown_items,
            vec![odd]
        );
    }

    #[test]
    fn folders_and_the_folder_of_an_account_survive_a_round_trip() {
        let data = sample_vault();
        let back = decode(&encode(&data).unwrap()).unwrap();
        assert_eq!(back.folders, data.folders);
        assert_eq!(back.entries[0].folder, Some(id(4)));
        assert_eq!(back.entries[1].folder, None);
    }

    #[test]
    fn duplicate_keys_are_refused() {
        let duplicated = Value::Map(vec![(text("v"), int(1)), (text("v"), int(1))]);
        assert!(
            matches!(decode(&encoded(&duplicated)), Err(VaultError::InvalidPayload(m)) if m.contains("repeats"))
        );
    }

    #[test]
    fn garbage_and_trailing_bytes_are_refused() {
        assert!(decode(&[0xff, 0xff]).is_err());
        let mut bytes = payload_bytes(base_payload());
        bytes.push(0);
        assert!(
            matches!(decode(&bytes), Err(VaultError::InvalidPayload(m)) if m.contains("trailing"))
        );
    }

    #[test]
    fn padding_reaches_a_multiple_of_the_block_size_and_is_reversible() {
        for length in [0, 1, 1022, 1023, 1024, 1025, 5000] {
            let payload = vec![0x42; length];
            let padded = pad(&payload);
            assert_eq!(padded.len() % PAD_BLOCK, 0, "length {length}");
            assert!(padded.len() > length);
            assert_eq!(
                unpad(&padded).unwrap(),
                payload.as_slice(),
                "length {length}"
            );
        }
    }

    #[test]
    fn padding_hides_small_changes_in_size() {
        assert_eq!(pad(&[1; 10]).len(), pad(&[1; 900]).len());
    }

    #[test]
    fn malformed_padding_is_refused() {
        assert!(unpad(&[]).is_err());
        assert!(unpad(&[0, 0, 0]).is_err());
        assert!(unpad(&[1, 2, 3, 0, 0]).is_err());
    }

    #[test]
    fn ids_in_tombstones_survive() {
        let data = decode(&encode(&sample_vault()).unwrap()).unwrap();
        assert_eq!(data.tombstones[0].id, id(3));
    }

    #[test]
    fn sync_settings_survive_the_local_payload() {
        let mut data = sample_vault();
        data.syncs = vec![sync_state("C:/cloud/vault.mfasync")];
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);
    }

    #[test]
    fn where_records_are_placed_survives_the_local_payload_and_stays_out_of_sync_files() {
        use super::super::model::Placement;
        let mut data = sample_vault();
        data.placements.insert(id(1), Placement::Local);
        data.placements
            .insert(id(10), Placement::Target([0x61; 16]));
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);

        let shared = decode_shared(&encode_shared(&data, 1).unwrap()).unwrap().1;
        assert!(shared.placements.is_empty());
    }

    #[test]
    fn a_sync_file_that_holds_placements_is_refused() {
        let mut vault = vec![
            (text("created_at"), int(0)),
            (text("updated_at"), int(0)),
            (text("items"), Value::Array(vec![])),
            (text("tombstones"), Value::Array(vec![])),
            (text(PLACEMENTS_KEY), Value::Array(vec![])),
        ];
        vault.sort_by_key(|(key, _)| format!("{key:?}"));
        let file = Value::Map(vec![
            (text("v"), int(SHARED_PAYLOAD_VERSION)),
            (text("revision"), int(1)),
            (text("vault"), Value::Map(vault)),
        ]);
        let mut bytes = Vec::new();
        ciborium::into_writer(&file, &mut bytes).unwrap();
        assert!(decode_shared(&bytes).is_err());
    }

    #[test]
    fn several_sync_targets_with_their_names_survive_the_local_payload() {
        let mut data = sample_vault();
        let mut work = sync_state("//work/share/vault.mfasync");
        work.name = "Work".to_owned();
        work.sync_id = [0x61; 16];
        let mut private = sync_state("C:/cloud/vault.mfasync");
        private.name = "Private".to_owned();
        data.syncs = vec![work, private];

        let decoded = decode(&encode(&data).unwrap()).unwrap();

        assert_eq!(decoded, data);
        let names: Vec<_> = decoded
            .syncs
            .iter()
            .map(|sync| sync.name.as_str())
            .collect();
        assert_eq!(names, ["Work", "Private"]);
    }

    #[test]
    fn a_version_2_payload_with_its_one_sync_setting_becomes_one_named_target() {
        let mut data = sample_vault();
        data.syncs = vec![sync_state("C:/cloud/vault.mfasync")];
        let Value::Map(mut v3) = from_cbor(&encode(&data).unwrap()).unwrap() else {
            panic!("not a map");
        };
        let old_style = |pairs: &mut Vec<(Value, Value)>| {
            for (key, value) in pairs.iter_mut() {
                if *key == text("v") {
                    *value = int(2);
                }
            }
            let position = pairs
                .iter()
                .position(|(key, _)| *key == text("syncs"))
                .unwrap();
            let (_, targets) = pairs.remove(position);
            let Value::Array(mut targets) = targets else {
                panic!("not a list")
            };
            let Value::Map(mut one) = targets.remove(0) else {
                panic!("not a map")
            };
            one.retain(|(key, _)| *key != text("name"));
            pairs.push((text("sync"), Value::Map(one)));
        };
        old_style(&mut v3);

        let bytes = encoded(&Value::Map(v3));
        let (decoded, version) = decode_versioned(&bytes).unwrap();

        assert_eq!(version, 2);
        assert_eq!(decoded, data);
        assert_eq!(
            decoded.syncs.first().unwrap().name,
            crate::vault::sync_state::DEFAULT_SYNC_NAME
        );
    }

    #[test]
    fn a_sync_file_never_carries_a_list_of_sync_targets_either() {
        let mut data = sample_vault();
        data.syncs = vec![sync_state("elsewhere")];
        let Value::Map(mut shared) = from_cbor(&encode_shared(&data, 1).unwrap()).unwrap() else {
            panic!("not a map");
        };
        for (key, value) in &mut shared {
            if *key == text("vault") {
                let Value::Map(vault) = value else {
                    panic!("not a map")
                };
                vault.push((text(SYNC_KEY), Value::Array(vec![])));
            }
        }
        assert!(matches!(
            decode_shared(&encoded(&Value::Map(shared))),
            Err(VaultError::InvalidPayload(_))
        ));
    }

    #[test]
    fn provider_settings_other_than_text_or_with_extra_fields_are_refused() {
        let with_provider = |provider: Value| {
            let mut data = sample_vault();
            data.syncs = vec![sync_state("somewhere")];
            let Value::Map(mut sync) = sync_value(data.syncs.first().unwrap()) else {
                unreachable!("sync settings are a map")
            };
            for (key, value) in &mut sync {
                if *key == text("provider") {
                    *value = provider.clone();
                }
            }
            let mut fields = base_payload();
            fields.insert(SYNC_KEY.to_owned(), Value::Array(vec![Value::Map(sync)]));
            decode(&payload_bytes(fields))
        };
        let provider = |settings: Value, extra: Option<&str>| {
            let mut fields = BTreeMap::from([
                ("kind".to_owned(), text("file")),
                ("settings".to_owned(), settings),
            ]);
            if let Some(key) = extra {
                fields.insert(key.to_owned(), int(1));
            }
            map_value(fields, &Extra::new())
        };
        let settings = |value: Value| Value::Map(vec![(text("path"), value)]);

        assert!(with_provider(provider(settings(text("here")), None)).is_ok());
        assert!(with_provider(provider(settings(int(1)), None)).is_err());
        assert!(with_provider(provider(settings(text("here")), Some("more"))).is_err());
        assert!(with_provider(text("here")).is_err());
    }

    #[test]
    fn a_watched_password_change_survives_the_local_payload() {
        let mut data = sample_vault();
        let mut sync = sync_state("somewhere");
        sync.password_change = Some(PasswordChange {
            new_lock: [1; 32],
            old_locks: vec![[2; 32], [3; 32]],
        });
        data.syncs = vec![sync];
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);
    }

    #[test]
    fn the_shared_payload_never_holds_the_sync_settings() {
        let mut data = sample_vault();
        data.syncs = vec![sync_state("a-very-recognisable-location")];
        let shared = encode_shared(&data, 1).unwrap();
        for private in [
            b"a-very-recognisable-location".as_slice(),
            &[0x51; 16],
            &[0x52; 32],
            &[0x53; 16],
        ] {
            assert!(!shared.windows(private.len()).any(|part| part == private));
        }
        assert_eq!(decode_shared(&shared).unwrap(), (1, sample_vault()));
    }

    #[test]
    fn a_shared_payload_carrying_sync_settings_is_refused() {
        let mut fields = shared_fields(&sample_vault());
        fields.insert(
            SYNC_KEY.to_owned(),
            Value::Array(vec![sync_value(&sync_state("planted"))]),
        );
        let tree = map_value(
            BTreeMap::from([
                ("v".to_owned(), int(1)),
                ("revision".to_owned(), int(1)),
                ("vault".to_owned(), map_value(fields, &Extra::new())),
            ]),
            &Extra::new(),
        );
        let result = decode_shared(&to_cbor(&tree).unwrap());
        assert!(matches!(result, Err(VaultError::InvalidPayload(_))));
    }

    #[test]
    fn a_shared_payload_needs_a_positive_revision_and_nothing_unknown_beside_the_vault() {
        let build = |revision: i64, extra: Option<&str>| {
            let mut fields = BTreeMap::from([
                ("v".to_owned(), int(1)),
                ("revision".to_owned(), int(revision)),
                (
                    "vault".to_owned(),
                    map_value(shared_fields(&sample_vault()), &Extra::new()),
                ),
            ]);
            if let Some(key) = extra {
                fields.insert(key.to_owned(), int(1));
            }
            decode_shared(&to_cbor(&map_value(fields, &Extra::new())).unwrap())
        };
        assert!(build(1, None).is_ok());
        assert!(build(0, None).is_err());
        assert!(build(-1, None).is_err());
        assert!(build(1, Some("later")).is_err());
    }
}
