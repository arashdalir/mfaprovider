//! Bringing an older payload up to the current format (ADR-0030, ADR-0034,
//! docs/specs/vault-format-v2.md and vault-format-v3.md).
//!
//! Every format version has a step that turns the version before it into it, so a file of any
//! older version is upgraded by running the steps from its version to the current one. A step
//! works on the decoded map, so no old model has to be kept, and is tested with a sample of
//! that version that is committed and never changed.

use std::collections::BTreeMap;

use ciborium::Value;

use super::error::VaultError;
use super::sync_state::DEFAULT_SYNC_NAME;

pub(super) const CURRENT_VERSION: i64 = 3;

type Vault = BTreeMap<String, Value>;
type Step = fn(&mut Vault) -> Result<(), VaultError>;

/// `STEPS[n]` turns version `n + 1` into version `n + 2`.
const STEPS: [Step; 2] = [v1_to_v2, v2_to_v3];

/// Upgrades the vault part of a payload, written as `version`, to the current version.
///
/// # Errors
/// [`VaultError::UnsupportedPayloadVersion`] for a version this app does not know: a newer
/// one is never touched, and there is no version 0.
pub(super) fn upgrade(version: i64, vault: &mut Vault) -> Result<(), VaultError> {
    if !(1..=CURRENT_VERSION).contains(&version) {
        return Err(VaultError::UnsupportedPayloadVersion(version));
    }
    let first = usize::try_from(version - 1).unwrap_or(0);
    STEPS[first..].iter().try_for_each(|step| step(vault))
}

/// Accounts moved from `entries` into the typed list `items`, in the same order.
fn v1_to_v2(vault: &mut Vault) -> Result<(), VaultError> {
    let Some(entries) = vault.remove("entries") else {
        return Ok(());
    };
    let items = match entries {
        Value::Array(entries) => Value::Array(
            entries
                .into_iter()
                .map(typed_account)
                .collect::<Result<_, _>>()?,
        ),
        other => other,
    };
    vault.insert("items".to_owned(), items);
    Ok(())
}

/// The device's one `sync` setting becomes the only entry of the `syncs` list (ADR-0034), named
/// until the user chooses a name. A vault without sync has nothing to move.
fn v2_to_v3(vault: &mut Vault) -> Result<(), VaultError> {
    let Some(sync) = vault.remove("sync") else {
        return Ok(());
    };
    let named = match sync {
        Value::Map(mut fields) => {
            if fields
                .iter()
                .any(|(key, _)| matches!(key, Value::Text(name) if name == "name"))
            {
                return Err(VaultError::InvalidPayload(
                    "a sync setting already has a field named `name`".into(),
                ));
            }
            fields.push((
                Value::Text("name".into()),
                Value::Text(DEFAULT_SYNC_NAME.into()),
            ));
            Value::Map(fields)
        }
        other => other,
    };
    vault.insert("syncs".to_owned(), Value::Array(vec![named]));
    Ok(())
}

fn typed_account(entry: Value) -> Result<Value, VaultError> {
    let Value::Map(mut fields) = entry else {
        return Ok(entry);
    };
    if fields
        .iter()
        .any(|(key, _)| matches!(key, Value::Text(name) if name == "type"))
    {
        return Err(VaultError::InvalidPayload(
            "an account already has a field named `type`".into(),
        ));
    }
    fields.push((Value::Text("type".into()), Value::Text("account".into())));
    Ok(Value::Map(fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Value {
        Value::Text(value.to_owned())
    }

    fn entry(name: &str) -> Value {
        Value::Map(vec![(text("issuer"), text(name))])
    }

    fn vault_v1(entries: Vec<Value>) -> Vault {
        BTreeMap::from([("entries".to_owned(), Value::Array(entries))])
    }

    #[test]
    fn version_1_accounts_become_typed_items_in_the_same_order() {
        let mut vault = vault_v1(vec![entry("A"), entry("B")]);

        upgrade(1, &mut vault).unwrap();

        assert!(!vault.contains_key("entries"));
        let Some(Value::Array(items)) = vault.get("items") else {
            panic!("no items");
        };
        let types: Vec<_> = items
            .iter()
            .map(|item| match item {
                Value::Map(fields) => fields
                    .iter()
                    .find(|(key, _)| *key == text("type"))
                    .map(|(_, value)| value.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(types, vec![Some(text("account")); 2]);
        assert_eq!(
            items[0],
            Value::Map(vec![
                (text("issuer"), text("A")),
                (text("type"), text("account")),
            ])
        );
    }

    #[test]
    fn the_current_version_is_left_alone() {
        let mut vault = BTreeMap::from([("items".to_owned(), Value::Array(vec![entry("A")]))]);
        let before = vault.clone();
        upgrade(CURRENT_VERSION, &mut vault).unwrap();
        assert_eq!(vault, before);
    }

    #[test]
    fn a_newer_version_is_refused_and_untouched() {
        let mut vault = vault_v1(vec![entry("A")]);
        let before = vault.clone();
        assert!(matches!(
            upgrade(CURRENT_VERSION + 1, &mut vault),
            Err(VaultError::UnsupportedPayloadVersion(version)) if version == CURRENT_VERSION + 1
        ));
        assert_eq!(vault, before);
    }

    #[test]
    fn there_is_no_version_zero() {
        assert!(matches!(
            upgrade(0, &mut Vault::new()),
            Err(VaultError::UnsupportedPayloadVersion(0))
        ));
    }

    fn vault_v2_with_sync() -> Vault {
        BTreeMap::from([
            ("items".to_owned(), Value::Array(vec![entry("A")])),
            (
                "sync".to_owned(),
                Value::Map(vec![(text("sync_id"), text("x"))]),
            ),
        ])
    }

    #[test]
    fn the_one_sync_setting_of_version_2_becomes_a_named_list_of_one() {
        let mut vault = vault_v2_with_sync();

        upgrade(2, &mut vault).unwrap();

        assert!(!vault.contains_key("sync"));
        assert_eq!(
            vault.get("syncs"),
            Some(&Value::Array(vec![Value::Map(vec![
                (text("sync_id"), text("x")),
                (text("name"), text(DEFAULT_SYNC_NAME)),
            ])]))
        );
        assert_eq!(vault.get("items"), Some(&Value::Array(vec![entry("A")])));
    }

    #[test]
    fn a_version_2_vault_without_sync_gets_no_targets() {
        let mut vault = BTreeMap::from([("items".to_owned(), Value::Array(vec![]))]);
        upgrade(2, &mut vault).unwrap();
        assert!(!vault.contains_key("syncs"));
    }

    #[test]
    fn a_version_1_vault_runs_every_step_in_turn() {
        let mut vault = vault_v1(vec![entry("A")]);
        vault.insert("sync".to_owned(), Value::Map(vec![]));

        upgrade(1, &mut vault).unwrap();

        assert!(vault.contains_key("items") && vault.contains_key("syncs"));
        assert!(!vault.contains_key("entries") && !vault.contains_key("sync"));
    }

    #[test]
    fn a_sync_setting_that_already_has_a_name_is_not_guessed_at() {
        let mut vault = BTreeMap::from([(
            "sync".to_owned(),
            Value::Map(vec![(text("name"), text("mine"))]),
        )]);
        assert!(upgrade(2, &mut vault).is_err());
    }

    #[test]
    fn an_account_that_already_has_a_type_field_is_not_guessed_at() {
        let odd = Value::Map(vec![(text("type"), text("x"))]);
        assert!(upgrade(1, &mut vault_v1(vec![odd])).is_err());
    }
}
