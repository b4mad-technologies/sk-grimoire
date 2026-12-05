//! Admission checks that can be decided from supplied bundle rows.
use std::collections::{BTreeMap, BTreeSet};

use crate::reference_scope::{resolve_scoped_ref, BundleScope, RefResolution};
use crate::{fatal, Diagnostic, LiveVocabulary, MF_VAL_FK_CLOSURE};
use spellkave_schema::Manifest;

/// A place node has neither an explicit extent nor an owning-bundle default.
pub const MF_VAL_PLACE_NODE_EXTENT_REQUIRED: &str = "MF-VAL-400";

pub(super) fn validate(
    manifest: &Manifest,
    applying: &Manifest,
    live: Option<&LiveVocabulary>,
    diags: &mut Vec<Diagnostic>,
) {
    if applying.place_nodes.is_empty() {
        return;
    }
    let scope = match live {
        Some(live) => BundleScope::build_with_live(manifest, &live.dm.bundle_dependencies),
        None => BundleScope::build(manifest),
    };
    // A bare live bundle id supplies neither its default nor its vocabulary.
    // Incoming headers and substrate definitions take precedence over live facts.
    let defaults: BTreeMap<_, _> = live
        .into_iter()
        .flat_map(|l| &l.bundle_default_extent_shapes)
        .map(|(id, shape)| (id.as_str(), shape.as_str()))
        .chain(
            manifest
                .bundles
                .iter()
                .map(|b| (b.bundle_id.as_str(), b.default_extent_shape_id.as_str())),
        )
        .collect();
    let present: BTreeSet<_> = defaults.keys().copied().collect();
    let substrates: BTreeMap<_, _> = live
        .into_iter()
        .flat_map(|l| &l.substrate_owners)
        .map(|(id, owner)| (id.as_str(), owner.as_str()))
        .chain(
            manifest
                .substrate_definitions
                .iter()
                .map(|s| (s.substrate_id.as_str(), s.bundle_id.as_str())),
        )
        .collect();

    for node in &applying.place_nodes {
        if node.substrate_id.trim().is_empty()
            || matches!(
                resolve_scoped_ref(
                    &node.bundle_id,
                    &node.substrate_id,
                    &substrates,
                    &scope,
                    &present
                ),
                RefResolution::UndeclaredButVisible | RefResolution::OutOfScope { .. }
            )
        {
            diags.push(fatal(
                MF_VAL_FK_CLOSURE,
                &format!("place_nodes[{}].substrate_id", node.node_id),
                format!(
                    "node '{}' requires registered substrate '{}'",
                    node.node_id, node.substrate_id
                ),
            ));
        }
        if node.extent_shape_id.trim().is_empty()
            && defaults
                .get(node.bundle_id.as_str())
                .is_some_and(|shape| shape.trim().is_empty())
        {
            diags.push(fatal(
                MF_VAL_PLACE_NODE_EXTENT_REQUIRED,
                &format!("place_nodes[{}].extent_shape_id", node.node_id),
                format!(
                    "node '{}' requires an extent or a default extent in bundle '{}'",
                    node.node_id, node.bundle_id
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_manifest_with_world;
    use serde_json::json;

    #[test]
    fn place_nodes_use_scoped_substrates_and_only_their_owners_default() {
        let bundle = |id, deps| json!({"bundle_id":id,"depends_on":deps,"version":"1","author":"test","display_name":id});
        let mut m: Manifest = serde_json::from_value(json!({
            "schema_version": "1.0.0",
            "bundles": [bundle("town", vec!["region"]), bundle("region", vec!["terrain"]), bundle("terrain", vec![]), bundle("core", vec![])],
            "place_nodes": [{"node_id":"g/n","local_id":"n","bundle_id":"town","place_graph_id":"g","substrate_id":"rock","display_name":"N"}],
            "substrate_definitions": [{"substrate_id":"rock","bundle_id":"terrain","coordinate_kind_id":"xyz"}]
        })).unwrap();
        let failures = |m: &Manifest, live: Option<&LiveVocabulary>| {
            validate_manifest_with_world(m, &BTreeSet::new(), live)
                .into_iter()
                .filter(|d| {
                    d.severity == crate::Severity::Fatal && d.path.starts_with("place_nodes[")
                })
                .map(|d| (d.code, d.path))
                .collect::<Vec<_>>()
        };
        let missing_extent = || {
            (
                MF_VAL_PLACE_NODE_EXTENT_REQUIRED.to_owned(),
                "place_nodes[g/n].extent_shape_id".to_owned(),
            )
        };
        let unknown_substrate = || {
            (
                MF_VAL_FK_CLOSURE.to_owned(),
                "place_nodes[g/n].substrate_id".to_owned(),
            )
        };
        m.bundles[2].default_extent_shape_id = "tile".into();
        assert_eq!(failures(&m, None), [missing_extent()]);
        m.place_nodes[0].extent_shape_id = "tile".into();
        assert!(failures(&m, None).is_empty());
        m.place_nodes[0].extent_shape_id.clear();
        m.bundles[0].default_extent_shape_id = "tile".into();
        assert!(failures(&m, None).is_empty());
        m.bundles[1].depends_on.clear();
        assert_eq!(failures(&m, None), [unknown_substrate()]);
        m.bundles[3].depends_on.push("terrain".into());
        assert_eq!(failures(&m, None), [unknown_substrate()]);
        let live = LiveVocabulary::from_manifest(&m);
        assert_eq!(failures(&m, Some(&live)), [unknown_substrate()]);
        m.bundles[1].depends_on.push("core".into());
        assert!(failures(&m, Some(&live)).is_empty());
        assert!(failures(&m, None).is_empty());
        m.place_nodes[0].substrate_id = "typo".into();
        assert_eq!(failures(&m, None), [unknown_substrate()]);
        m.place_nodes[0].substrate_id = "rock".into();
        let live = LiveVocabulary::from_manifest(&m);
        m.substrate_definitions.clear();
        m.bundles.clear();
        assert!(failures(&m, Some(&live)).is_empty());
        m.place_nodes[0].substrate_id = "typo".into();
        assert_eq!(failures(&m, Some(&live)), [unknown_substrate()]);
        assert!(failures(&m, None).is_empty());
    }
}
