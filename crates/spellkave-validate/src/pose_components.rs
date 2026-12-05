use std::collections::BTreeSet;

use spellkave_schema::Manifest;

use crate::{fatal, Diagnostic, LiveVocabulary};

/// A pose component natural key must contain a non-whitespace character.
pub const MF_VAL_POSE_COMPONENT_ID: &str = "MF-VAL-409";
/// A pose component natural key occurs more than once in the submission.
pub const MF_VAL_POSE_COMPONENT_DUP: &str = "MF-VAL-410";
/// A pose component requires a declared or registered bundle.
pub const MF_VAL_POSE_COMPONENT_BUNDLE: &str = "MF-VAL-411";
/// A pose component is already registered to another bundle.
pub const MF_VAL_POSE_COMPONENT_OWNER: &str = "MF-VAL-412";

pub(crate) fn validate(
    manifest: &Manifest,
    applying: &Manifest,
    live: Option<&LiveVocabulary>,
    diags: &mut Vec<Diagnostic>,
) {
    if applying.pose_component_definitions.is_empty() {
        return;
    }
    let bundles: BTreeSet<_> = manifest
        .bundles
        .iter()
        .map(|b| b.bundle_id.as_str())
        .collect();
    let mut seen = BTreeSet::new();
    for row in &applying.pose_component_definitions {
        let id = row.component_id.as_str();
        let bundle = row.bundle_id.as_str();
        let path = format!("pose_component_definitions[{id}]");
        if id.trim().is_empty() {
            diags.push(fatal(
                MF_VAL_POSE_COMPONENT_ID,
                &format!("{path}.component_id"),
                "empty pose component_id".into(),
            ));
        } else if !seen.insert(id) {
            diags.push(fatal(
                MF_VAL_POSE_COMPONENT_DUP,
                &format!("{path}.component_id"),
                format!("duplicate pose component_id '{id}'"),
            ));
        }
        if bundle.trim().is_empty()
            || !(bundles.contains(bundle) || live.is_some_and(|l| l.bundles.contains(bundle)))
        {
            diags.push(fatal(
                MF_VAL_POSE_COMPONENT_BUNDLE,
                &format!("{path}.bundle_id"),
                format!(
                    "pose component '{id}' requires a registered, nonempty bundle; got '{bundle}'"
                ),
            ));
        }
        if let Some(owner) = live.and_then(|l| l.pose_component_owners.get(id)) {
            if owner != bundle {
                diags.push(fatal(
                    MF_VAL_POSE_COMPONENT_OWNER,
                    &format!("{path}.bundle_id"),
                    format!("pose component '{id}' belongs to bundle '{owner}'"),
                ));
            }
        }
    }
}
