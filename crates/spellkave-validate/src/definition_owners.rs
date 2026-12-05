use std::collections::BTreeSet;

use spellkave_schema::Manifest;

use crate::{fatal, Diagnostic, LiveVocabulary, MF_VAL_FK_CLOSURE};

/// A capability definition is already registered to another bundle.
pub const MF_VAL_CAPABILITY_DEFINITION_OWNER: &str = "MF-VAL-413";
/// An extent-kind definition is already registered to another bundle.
pub const MF_VAL_EXTENT_KIND_DEFINITION_OWNER: &str = "MF-VAL-414";

/// Check the submitted definitions against declared and surviving bundle headers
/// and the registered owners of their natural keys.
///
/// The live owner facts must include registrations from before bundle clears.
pub(crate) fn validate(
    applying: &Manifest,
    live: Option<&LiveVocabulary>,
    diags: &mut Vec<Diagnostic>,
) {
    if applying.capability_definitions.is_empty() && applying.extent_kind_definitions.is_empty() {
        return;
    }
    let declared: BTreeSet<_> = applying
        .bundles
        .iter()
        .map(|row| row.bundle_id.as_str())
        .collect();
    let definitions = applying
        .capability_definitions
        .iter()
        .map(|row| {
            (
                "capability_definitions",
                &row.capability_id,
                &row.bundle_id,
                live.and_then(|world| world.capabilities.get(&row.capability_id)),
                MF_VAL_CAPABILITY_DEFINITION_OWNER,
            )
        })
        .chain(applying.extent_kind_definitions.iter().map(|row| {
            (
                "extent_kind_definitions",
                &row.kind_id,
                &row.bundle_id,
                live.and_then(|world| world.extent_kind_owners.get(&row.kind_id)),
                MF_VAL_EXTENT_KIND_DEFINITION_OWNER,
            )
        }));
    for (table, id, bundle, registered_owner, owner_code) in definitions {
        if bundle.trim().is_empty()
            || !(declared.contains(bundle.as_str())
                || live.is_some_and(|world| world.bundles.contains(bundle)))
        {
            diags.push(fatal(
                MF_VAL_FK_CLOSURE,
                &format!("{table}.bundle_id"),
                format!("definition '{id}' requires a registered, nonempty bundle; got '{bundle}'"),
            ));
        }
        if let Some(owner) = registered_owner {
            if owner != bundle {
                diags.push(fatal(
                    owner_code,
                    &format!("{table}[{id}].bundle_id"),
                    format!("definition '{id}' belongs to bundle '{owner}'"),
                ));
            }
        }
    }
}
