//! Checks that the inline core bootstrap agrees with the frozen mechanics fixtures.
//!
//! Rows authored twice (kernel genesis and the human-legible copy under
//! `packages/spellkave-mechanics/fixtures/core/base/`) are a same-value upsert
//! no-op only while both copies stay field-identical.

use std::path::PathBuf;

use spellkave_format::parse_manifest;
use spellkave_schema::{Manifest, PoseComponentDefinitionRow, CORE_BOOTSTRAP_MANIFEST};

fn core_base(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/spellkave-mechanics/fixtures/core/base")
        .join(file);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read core fixture {}: {err}", path.display()))
}

fn genesis() -> Manifest {
    parse_manifest(CORE_BOOTSTRAP_MANIFEST)
        .expect("genesis bootstrap manifest parses")
        .manifest
}

/// A bundle fragment has no schema header of its own; wrap it the way the
/// bundle loader does.
fn wrapped_fragment(file: &str) -> Manifest {
    let wrapped = format!(
        "#:schema https://spellkave.dev/schema/world-manifest-1.0.0.json\nschema_version = \"1.0.0\"\n\n{}",
        core_base(file)
    );
    parse_manifest(&wrapped)
        .unwrap_or_else(|err| panic!("core fixture {file} parses: {err:?}"))
        .manifest
}

#[test]
fn genesis_condition_vocabulary_rows_match_the_core_fixture_copies() {
    let genesis = genesis();
    let fixture = wrapped_fragment("conditions.toml");
    let stacking = |m: &Manifest| {
        m.stacking_discipline_definitions
            .iter()
            .find(|row| row.discipline_id == "core/stacking/single")
            .cloned()
            .expect("core/stacking/single present")
    };
    assert_eq!(stacking(&genesis), stacking(&fixture));
    let policy = |m: &Manifest| {
        m.condition_remove_policy_definitions
            .iter()
            .find(|row| row.policy_id == "core/remove_policy/independent_lifetime")
            .cloned()
            .expect("core/remove_policy/independent_lifetime present")
    };
    assert_eq!(policy(&genesis), policy(&fixture));
}

#[test]
fn claim_lock_is_authored_in_the_fixture() {
    let fixture = wrapped_fragment("conditions.toml");
    let claim_locks: Vec<_> = fixture
        .condition_definitions
        .iter()
        .filter(|row| row.claim_lock)
        .map(|row| row.condition_definition_id.as_str())
        .collect();
    assert_eq!(claim_locks, ["core/condition/controlled"]);
}

#[test]
fn core_fixture_authors_the_elevation_pose_component() {
    let fixture = wrapped_fragment("spatial.toml");
    let elevation = PoseComponentDefinitionRow {
        component_id: "elevation".into(),
        bundle_id: "core".into(),
        unit: "level_index".into(),
        description: "Elevation expressed as a level index".into(),
    };
    assert!(fixture.pose_component_definitions.contains(&elevation));
    assert!(!genesis().pose_component_definitions.contains(&elevation));
}
