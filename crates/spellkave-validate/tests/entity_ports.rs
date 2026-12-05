use std::collections::BTreeSet;

use spellkave_format::{parse_manifest, render_manifest};
use spellkave_schema::Manifest;
use spellkave_validate::{
    validate_manifest, validate_manifest_with_world, EntityPortVocabulary, LiveVocabulary,
    MF_VAL_ENTITY_PORT_DEFINITION, MF_VAL_MACHINE_PORT_DESTINATION,
};

const FIXTURE: &str = include_str!("fixtures/named_machine_output.toml");

fn manifest() -> Manifest {
    parse_manifest(FIXTURE).unwrap().manifest
}

#[test]
fn selects_a_named_output_of_the_target_entity_definition() {
    let m = manifest();
    assert_eq!(
        parse_manifest(&render_manifest(&m).unwrap())
            .unwrap()
            .manifest,
        m
    );
    let diagnostics = validate_manifest(&m);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    for source in [
        FIXTURE.replace("slot_id = \"chute\" }", "slot_id = \"feed\" }"),
        FIXTURE.replace("slot_id = \"chute\" }", "slot_id = \"missing\" }"),
        FIXTURE.replace(", slot_id = \"chute\"", ""),
        FIXTURE.replace(
            "machine_port_key:kiln_lab/machine",
            "machine_port_key:missing",
        ),
    ] {
        let invalid = parse_manifest(&source).unwrap().manifest;
        assert!(validate_manifest(&invalid)
            .iter()
            .any(|d| d.code == MF_VAL_MACHINE_PORT_DESTINATION));
    }

    let mut m = m;
    m.entity_port_definitions[2].entity_def_id = "kiln_lab/slab".into();
    assert!(validate_manifest(&m)
        .iter()
        .any(|d| d.code == MF_VAL_MACHINE_PORT_DESTINATION));
}

#[test]
fn port_definition_identity_and_direction_are_validated() {
    assert!(
        parse_manifest(&FIXTURE.replacen("direction = \"in\"", "direction = \"sideways\"", 1))
            .is_err()
    );

    let mut m = manifest();
    let mut duplicate = m.entity_port_definitions[2].clone();
    duplicate.direction = spellkave_schema::EntityPortDirection::In;
    m.entity_port_definitions.push(duplicate);
    assert!(validate_manifest(&m)
        .iter()
        .any(|d| d.code == MF_VAL_ENTITY_PORT_DEFINITION && d.message.contains("duplicate")));
}

#[test]
fn offline_deferral_ends_when_admission_supplies_the_port_catalog() {
    let world = manifest();
    let mut applying = world.clone();
    applying.bundles[0].depends_on.push("port_pack".into());
    applying.entity_port_definitions.clear();
    assert!(validate_manifest(&applying).is_empty());

    let mut live = LiveVocabulary::from_manifest(&world);
    live.bundles.insert("port_pack".into());
    live.entity_ports = Some(EntityPortVocabulary::default());
    let validate = |applying: &Manifest, live: &LiveVocabulary| {
        validate_manifest_with_world(applying, &BTreeSet::new(), Some(live))
    };
    assert!(validate(&applying, &live)
        .iter()
        .any(|d| d.code == MF_VAL_MACHINE_PORT_DESTINATION));
    live.entity_ports.as_mut().unwrap().ports = world.entity_port_definitions;
    assert!(validate(&applying, &live).is_empty());
}
