//! Reserved authority words enforced by the server (ADR-0174 D-3.2).
use crate::refs::privileged_namespace::PRIVILEGED_CAPABILITY_PREFIX;
use crate::{fatal, Diagnostic};
use spellkave_schema::Manifest;

/// Fixed ids in the closed namespace, excluding the role-parameterized bind family.
pub const FIXED_FRONTIER_CAPABILITIES: &[&str] = &[
    "frontier.apply_manifest",
    "frontier.spawn_entity_definition",
    "frontier.pace_time",
    "frontier.read_hidden",
    "frontier.read_internal",
    "frontier.prune",
    "frontier.escalate",
    "frontier.impersonate",
    "frontier.drive",
    "frontier.break_seal",
    "frontier.despawn",
    "frontier.set_state",
    "frontier.transfer",
    "frontier.afflict",
    "frontier.inscribe",
    "frontier.deliver_private_hint",
    "frontier.open_session",
];

/// A capability-bearing column names a reserved word unknown to the kernel.
pub const MF_VAL_UNKNOWN_FRONTIER_CAPABILITY: &str = "MF-VAL-405";

/// Whether the server recognizes this reserved id, including a nonempty binding role.
pub fn is_known_frontier_capability(id: &str) -> bool {
    FIXED_FRONTIER_CAPABILITIES.contains(&id)
        || id
            .strip_prefix("frontier.bind.")
            .is_some_and(|role| !role.is_empty())
}

pub(crate) fn validate(manifest: &Manifest, diags: &mut Vec<Diagnostic>) {
    let mut check = |path: &str, index: usize, column: &str, id: &str| {
        if id.starts_with(PRIVILEGED_CAPABILITY_PREFIX) && !is_known_frontier_capability(id) {
            diags.push(fatal(
                MF_VAL_UNKNOWN_FRONTIER_CAPABILITY,
                &format!("{path}[{index}].{column}"),
                format!("Unknown reserved capability '{id}'. Use a fixed frontier capability or frontier.bind.<role_id>."),
            ));
        }
    };

    // Each column supplies one id, a list, or (for equipment and location grants) CSV.
    macro_rules! column {
        ($table:ident, $field:ident, |$value:ident| $ids:expr) => {
            for (index, row) in manifest.$table.iter().enumerate() {
                let $value = &row.$field;
                for id in $ids {
                    check(stringify!($table), index, stringify!($field), id);
                }
            }
        };
    }
    column!(capability_definitions, capability_id, |id| [id]);
    column!(capability_definition_tag, capability_id, |id| [id]);
    column!(actor_capabilities, capability_id, |id| [id]);
    column!(affordance_templates, capability_id, |id| [id]);
    column!(action_definitions, required_capability, |id| [id]);
    column!(tag_capability_grant, capability_id, |id| [id]);
    column!(entity_definition_initial_capability, capability_id, |id| [
        id
    ]);
    column!(condition_capability_extent_grants, capability_id, |id| [id]);
    column!(role_definitions, capability_ids, |ids| ids);
    column!(role_aggregations, capability_ids, |ids| ids);
    column!(
        condition_definitions,
        grants_capability_while_active,
        |ids| ids
    );
    column!(
        condition_definitions,
        suppresses_capability_while_active,
        |ids| ids
    );
    column!(
        entity_definitions,
        grants_capability_while_equipped,
        |csv| csv.split(',').map(str::trim)
    );
    column!(
        entity_definitions,
        grants_capability_while_present_in_location,
        |csv| csv.split(',').map(str::trim)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{validate_manifest, Severity};

    #[test]
    fn checks_capability_columns_and_preserves_open_ids_and_labels() {
        let manifest = serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "role_definitions": [{"role_id":"role", "bundle_id":"core", "display_name":"frontier.label",
                "description":"", "capability_ids":["frontier.inscribe", "custom/act", "frontier.bind.dm", "frontier.bind."]}],
            "capability_definitions": [{"capability_id":"frontier.unknown", "bundle_id":"core", "display_name":"unknown",
                "description":"", "actor_kind":"entity", "default_visibility":"Public"}],
            "entity_definitions": [{"entity_def_id":"item", "display_name":"item", "bundle_id":"core",
                "grants_capability_while_equipped":"custom/act, frontier.future"}]
        })).unwrap();
        let diagnostics = validate_manifest(&manifest);
        let mut paths: Vec<_> = diagnostics
            .iter()
            .filter(|d| d.code == MF_VAL_UNKNOWN_FRONTIER_CAPABILITY)
            .map(|d| {
                assert_eq!(d.severity, Severity::Fatal);
                d.path.as_str()
            })
            .collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            [
                "capability_definitions[0].capability_id",
                "entity_definitions[0].grants_capability_while_equipped",
                "role_definitions[0].capability_ids",
            ]
        );
    }
}
