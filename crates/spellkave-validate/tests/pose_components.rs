use std::collections::BTreeSet;

use serde_json::json;
use spellkave_schema::Manifest;
use spellkave_validate::{
    validate_manifest, validate_manifest_with_world, LiveVocabulary, Severity,
    MF_VAL_PLACE_ELEVATION_COMPONENT, MF_VAL_POSE_COMPONENT_BUNDLE, MF_VAL_POSE_COMPONENT_DUP,
    MF_VAL_POSE_COMPONENT_ID, MF_VAL_POSE_COMPONENT_OWNER,
};

fn manifest(bundles: &[&str], rows: &[(&str, &str)]) -> Manifest {
    let bundles: Vec<_> = bundles
        .iter()
        .map(|id| serde_json::json!({"bundle_id": id, "display_name": id, "author": "test", "version": "1"}))
        .collect();
    let rows: Vec<_> = rows
        .iter()
        .map(|(id, bundle)| serde_json::json!({"component_id": id, "bundle_id": bundle, "unit": "m"}))
        .collect();
    serde_json::from_value(serde_json::json!({
        "schema_version": "1.0.0",
        "bundles": bundles,
        "pose_component_definitions": rows
    }))
    .unwrap()
}

#[test]
fn offline_pose_components_require_nonempty_unique_keys_and_known_bundles() {
    let findings = |rows: &[(&str, &str)]| -> Vec<String> {
        validate_manifest(&manifest(&["land", "sea"], rows))
            .into_iter()
            .filter(|d| d.path.starts_with("pose_component_definitions"))
            .map(|d| {
                assert_eq!(d.severity, Severity::Fatal);
                d.code
            })
            .collect()
    };
    assert!(findings(&[("elevation", "land")]).is_empty());
    assert_eq!(findings(&[("  ", "land")]), [MF_VAL_POSE_COMPONENT_ID]);
    assert_eq!(
        findings(&[("elevation", "land"), ("elevation", "sea")]),
        [MF_VAL_POSE_COMPONENT_DUP]
    );
    for bundle in ["", " ", "unknown"] {
        assert_eq!(
            findings(&[("elevation", bundle)]),
            [MF_VAL_POSE_COMPONENT_BUNDLE]
        );
    }
}

#[test]
fn headerless_pose_changes_require_a_registered_owner_and_refuse_takeovers() {
    let world = manifest(&["land", "sea"], &[("elevation", "land")]);
    let live = LiveVocabulary::from_manifest(&world);
    let diagnostics = |bundle, live: &LiveVocabulary| {
        validate_manifest_with_world(
            &manifest(&[], &[("elevation", bundle)]),
            &BTreeSet::new(),
            Some(live),
        )
    };
    assert!(diagnostics("land", &live).is_empty());
    let takeover = diagnostics("sea", &live);
    assert_eq!(takeover.len(), 1);
    assert_eq!(takeover[0].code, MF_VAL_POSE_COMPONENT_OWNER);
    assert!(takeover[0].message.contains("'land'"));

    // After planning a clear, the old owner index still guards the natural key.
    let mut live = live;
    live.bundles.remove("land");
    assert_eq!(diagnostics("sea", &live), takeover);
    let missing = diagnostics("land", &live);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].code, MF_VAL_POSE_COMPONENT_BUNDLE);
}

const HEIGHT: &str = "survey/height";

fn graph(id: &str, component: &str) -> spellkave_schema::PlaceGraphRow {
    serde_json::from_value(json!({
        "place_graph_id": id, "bundle_id": "land", "substrate_id": "indoor",
        "display_name": id, "elevation_component_id": component
    }))
    .unwrap()
}

fn node() -> spellkave_schema::PlaceNodeRow {
    serde_json::from_value(json!({
        "node_id": "land/hill/top", "bundle_id": "land", "place_graph_id": "land/hill",
        "local_id": "top", "substrate_id": "indoor", "display_name": "Top",
        "pose_elevation_present": true
    }))
    .unwrap()
}

fn edge(graph_id: &str, to: &str) -> spellkave_schema::PlaceEdgeRow {
    serde_json::from_value(json!({
        "edge_key": "land/path", "bundle_id": "land", "place_graph_id": graph_id,
        "from_node_id": "land/hill/top", "to_node_id": to,
        "pose_dt_elevation_present": true
    }))
    .unwrap()
}

fn elevation_findings(manifest: &Manifest, live: Option<&LiveVocabulary>) -> Vec<String> {
    validate_manifest_with_world(manifest, &BTreeSet::new(), live)
        .into_iter()
        .filter(|d| d.code == MF_VAL_PLACE_ELEVATION_COMPONENT)
        .map(|d| {
            assert_eq!(d.severity, Severity::Fatal);
            assert!(
                d.path.starts_with("place_graphs[")
                    || d.path.starts_with("place_edges[")
                    || d.path.starts_with("combat_grid_blueprints[")
            );
            d.message
        })
        .collect()
}

#[test]
fn inline_nodes_and_edges_require_a_selector_even_when_their_values_are_zero() {
    let mut m = manifest(&["land"], &[(HEIGHT, "land")]);
    m.place_graphs.push(graph("land/hill", ""));
    assert!(elevation_findings(&m, None).is_empty());
    m.place_graphs[0].elevation_component_id = " ".into();
    assert_eq!(
        elevation_findings(&m, None),
        ["elevation_component_id must contain a non-whitespace character"]
    );
    m.place_graphs[0].elevation_component_id.clear();

    m.place_nodes.push(node());
    assert_eq!(elevation_findings(&m, None).len(), 1);
    m.place_nodes.clear();
    m.place_edges.push(edge("land/hill", "land/hill/base"));
    assert_eq!(elevation_findings(&m, None).len(), 1);

    m.place_graphs[0].elevation_component_id = HEIGHT.into();
    assert!(elevation_findings(&m, None).is_empty());
    m.place_graphs[0].elevation_component_id = " ".into();
    assert_eq!(elevation_findings(&m, None).len(), 1);
    m.place_graphs[0].elevation_component_id = "typo".into();
    assert_eq!(
        elevation_findings(&m, None),
        ["unknown pose component 'typo'"]
    );
}

#[test]
fn graph_selectors_resolve_through_transitive_live_dependencies() {
    let mut world = manifest(&["bridge", "survey", "other"], &[(HEIGHT, "survey")]);
    world.bundles[0].depends_on.push("survey".into());
    let mut live = LiveVocabulary::from_manifest(&world);
    let mut m = manifest(&["land"], &[]);
    m.bundles[0].depends_on.push("bridge".into());
    m.place_graphs.push(graph("land/hill", HEIGHT));
    m.place_nodes.push(node());
    assert!(elevation_findings(&m, Some(&live)).is_empty());

    live.pose_component_owners
        .insert(HEIGHT.into(), "other".into());
    let findings = elevation_findings(&m, Some(&live));
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0].contains("outside bundle 'land'"),
        "{findings:?}"
    );
    let mut unrelated = manifest(&["land", "other"], &[(HEIGHT, "other")]);
    unrelated.place_graphs = m.place_graphs.clone();
    assert_eq!(elevation_findings(&unrelated, None), findings);

    live.pose_component_owners
        .insert(HEIGHT.into(), "survey".into());
    live.surviving_pose_component_ids = Some(BTreeSet::new());
    assert_eq!(
        elevation_findings(&m, Some(&live)),
        ["unknown pose component 'survey/height'"]
    );
}

#[test]
fn live_graphs_supply_selectors_for_headerless_deltas() {
    let mut world = manifest(&["land"], &[(HEIGHT, "land"), ("land/depth", "land")]);
    world.place_graphs.push(graph("land/hill", HEIGHT));
    world.place_graphs.push(graph("land/valley", HEIGHT));
    let mut delta = manifest(&[], &[]);
    delta.place_nodes.push(node());
    delta.place_edges.push(edge("", "land/valley/base"));
    assert!(elevation_findings(&delta, Some(&LiveVocabulary::from_manifest(&world))).is_empty());

    delta.place_graphs.push(graph("land/valley", "land/depth"));
    let findings = elevation_findings(&delta, Some(&LiveVocabulary::from_manifest(&world)));
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0].contains("requires matching selectors"),
        "{findings:?}"
    );
}

#[test]
fn grid_blueprints_require_an_in_scope_component_for_generated_elevations() {
    let mut m = manifest(&["land"], &[]);
    let mut blueprint: spellkave_schema::CombatGridBlueprintRow = serde_json::from_value(json!({
        "blueprint_id": "land/grid", "bundle_id": "land", "width": 2, "height": 2,
        "cell_shape_id": "land/tile", "edge_affordance_template_id": "land/move"
    }))
    .unwrap();
    m.combat_grid_blueprints.push(blueprint.clone());
    assert_eq!(
        elevation_findings(&m, None),
        ["grid cell elevations require an elevation_component_id"]
    );

    blueprint.elevation_component_id = HEIGHT.into();
    m.combat_grid_blueprints[0] = blueprint;
    let live = LiveVocabulary::from_manifest(&manifest(&["survey"], &[(HEIGHT, "survey")]));
    let findings = elevation_findings(&m, Some(&live));
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0].contains("outside bundle 'land'"),
        "{findings:?}"
    );
    m.bundles[0].depends_on.push("survey".into());
    assert!(elevation_findings(&m, Some(&live)).is_empty());
    assert_eq!(
        elevation_findings(&m, Some(&LiveVocabulary::default())),
        ["unknown pose component 'survey/height'"]
    );
}
