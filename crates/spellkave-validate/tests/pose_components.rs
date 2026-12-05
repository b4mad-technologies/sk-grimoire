use std::collections::BTreeSet;

use spellkave_schema::Manifest;
use spellkave_validate::{
    validate_manifest, validate_manifest_with_world, LiveVocabulary, Severity,
    MF_VAL_POSE_COMPONENT_BUNDLE, MF_VAL_POSE_COMPONENT_DUP, MF_VAL_POSE_COMPONENT_ID,
    MF_VAL_POSE_COMPONENT_OWNER,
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
