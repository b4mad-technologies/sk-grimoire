use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use spellkave_schema::{EntityPortDefinitionRow, EntityPortDirection, Manifest};

use crate::{fatal, reference_scope::BundleScope, Diagnostic, LiveVocabulary};

pub const MF_VAL_ENTITY_PORT_DEFINITION: &str = "MF-VAL-407";
pub const MF_VAL_MACHINE_PORT_DESTINATION: &str = "MF-VAL-408";

/// The surviving live rows at manifest admission. Incoming rows overlay these
/// facts. Supply an empty catalog for a fresh world.
#[derive(Clone, Default)]
pub struct EntityPortVocabulary {
    /// Authored entity key → (entity definition ID, owning bundle ID).
    pub entities: BTreeMap<String, (String, String)>,
    /// Runtime entity ID → (entity definition ID, owning bundle ID).
    pub runtime_entities: BTreeMap<u64, (String, String)>,
    pub ports: Vec<EntityPortDefinitionRow>,
    /// Consequence template ID → owning bundle ID.
    pub templates: BTreeMap<String, String>,
}

struct PortReferences<'a> {
    scope: BundleScope,
    present: BTreeSet<&'a str>,
    catalog: Option<&'a EntityPortVocabulary>,
    entities: BTreeMap<&'a str, (&'a str, &'a str)>,
    ports: BTreeMap<(&'a str, &'a str), &'a EntityPortDefinitionRow>,
}

impl PortReferences<'_> {
    fn can_defer(&self, owner: &str) -> bool {
        self.catalog.is_none()
            && self.scope.closure_of(owner).is_none_or(|reach| {
                reach
                    .iter()
                    .any(|bundle| !self.present.contains(bundle.as_str()))
            })
    }

    fn check_destination(&self, owner: &str, destination: &Value) -> Result<(), String> {
        let slot = destination
            .get("slot_id")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or("MachinePort requires a nonempty slot_id")?;
        let reference = destination
            .get("machine_port_ref")
            .and_then(Value::as_str)
            .ok_or("MachinePort requires a machine_port_ref")?;
        let entity = if let Some(key) = reference
            .strip_prefix("machine_port_key:")
            .filter(|k| !k.trim().is_empty())
        {
            self.entities.get(key).copied()
        } else if let Ok(id) = reference
            .strip_prefix("machine_port:")
            .unwrap_or(reference)
            .parse::<u64>()
        {
            let Some(catalog) = self.catalog else {
                // A runtime entity ID has no offline meaning.
                return Ok(());
            };
            catalog
                .runtime_entities
                .get(&id)
                .map(|(def, bundle)| (def.as_str(), bundle.as_str()))
        } else {
            return Err(format!("invalid machine_port_ref '{reference}'"));
        };
        let Some((definition, entity_bundle)) = entity else {
            return if self.can_defer(owner) {
                Ok(())
            } else {
                Err(format!(
                    "machine_port_ref '{reference}' must name an entity in scope of '{owner}'"
                ))
            };
        };
        if !self.scope.in_scope(owner, entity_bundle) {
            return Err(format!(
                "machine_port_ref '{reference}' names an entity outside the scope of '{owner}'"
            ));
        }
        match self.ports.get(&(definition, slot)) {
            Some(port) if port.direction == EntityPortDirection::Out
                && self.scope.in_scope(owner, &port.bundle_id) => Ok(()),
            None if !definition.trim().is_empty() && self.can_defer(owner) => Ok(()),
            _ => Err(format!("slot_id '{slot}' must name an in-scope out port on entity definition '{definition}'")),
        }
    }
}

pub(super) fn validate(
    manifest: &Manifest,
    applying: &Manifest,
    live: Option<&LiveVocabulary>,
    diags: &mut Vec<Diagnostic>,
) {
    if applying.entity_port_definitions.is_empty() && applying.consequence_frame_writes.is_empty() {
        return;
    }
    let catalog = live.and_then(|world| world.entity_ports.as_ref());
    let refs = PortReferences {
        scope: match live {
            Some(live) => BundleScope::build_with_live(manifest, &live.dm.bundle_dependencies),
            None => BundleScope::build(manifest),
        },
        present: manifest
            .bundles
            .iter()
            .map(|b| b.bundle_id.as_str())
            .collect(),
        catalog,
        entities: catalog
            .into_iter()
            .flat_map(|c| &c.entities)
            .map(|(key, (def, bundle))| (key.as_str(), (def.as_str(), bundle.as_str())))
            .chain(manifest.entities.iter().map(|r| {
                (
                    r.entity_key.as_str(),
                    (r.entity_def_id.as_str(), r.bundle_id.as_str()),
                )
            }))
            .collect(),
        ports: catalog
            .into_iter()
            .flat_map(|c| &c.ports)
            .chain(&manifest.entity_port_definitions)
            .map(|r| ((r.entity_def_id.as_str(), r.slot_id.as_str()), r))
            .collect(),
    };
    let definitions: BTreeMap<_, _> = live
        .into_iter()
        .flat_map(|world| &world.dm.items)
        .map(|(def, bundle)| (def.as_str(), bundle.as_str()))
        .chain(
            manifest
                .entity_definitions
                .iter()
                .map(|r| (r.entity_def_id.as_str(), r.bundle_id.as_str())),
        )
        .collect();
    let mut keys = BTreeSet::new();
    for row in &applying.entity_port_definitions {
        let path = format!(
            "entity_port_definitions[{}, {}]",
            row.entity_def_id, row.slot_id
        );
        let owner = row.bundle_id.as_str();
        let key = (row.entity_def_id.as_str(), row.slot_id.as_str());
        if row.slot_id.trim().is_empty() || row.entity_def_id.trim().is_empty() {
            diags.push(fatal(
                MF_VAL_ENTITY_PORT_DEFINITION,
                &path,
                "entity_def_id and slot_id must be nonempty".into(),
            ));
        }
        if !keys.insert(key) {
            diags.push(fatal(
                MF_VAL_ENTITY_PORT_DEFINITION,
                &path,
                "duplicate (entity_def_id, slot_id)".into(),
            ));
        }
        if !refs.present.contains(owner) && !live.is_some_and(|world| world.bundles.contains(owner))
        {
            diags.push(fatal(
                MF_VAL_ENTITY_PORT_DEFINITION,
                &path,
                format!("unknown owning bundle '{owner}'"),
            ));
        }
        let visible = match definitions.get(key.0) {
            Some(bundle) => refs.scope.in_scope(owner, bundle),
            None => refs.can_defer(owner),
        };
        if !visible {
            diags.push(fatal(
                MF_VAL_ENTITY_PORT_DEFINITION,
                &path,
                format!(
                    "entity_def_id '{}' must name an entity definition in scope of '{owner}'",
                    key.0
                ),
            ));
        }
    }

    let templates: BTreeMap<_, _> = catalog
        .into_iter()
        .flat_map(|c| &c.templates)
        .map(|(id, bundle)| (id.as_str(), bundle.as_str()))
        .chain(
            manifest
                .consequence_templates
                .iter()
                .map(|r| (r.template_id.as_str(), r.bundle_id.as_str())),
        )
        .collect();
    for row in &applying.consequence_frame_writes {
        let owner = templates
            .get(row.template_id.as_str())
            .copied()
            .unwrap_or("");
        let path = format!(
            "consequence_frame_writes[{}, {}].frame_write",
            row.template_id, row.ordinal
        );
        visit_destinations(&row.frame_write, &path, &mut |destination, path| {
            if let Err(message) = refs.check_destination(owner, destination) {
                diags.push(fatal(MF_VAL_MACHINE_PORT_DESTINATION, path, message));
            }
        });
    }
}

fn visit_destinations(value: &Value, path: &str, check: &mut impl FnMut(&Value, &str)) {
    if let Some(port) = value.pointer("/InsertItem/destination/MachinePort") {
        check(port, &format!("{path}.InsertItem.destination.MachinePort"));
    }
    if let Some(body) = value
        .pointer("/ForEachActorInRadius/body")
        .and_then(Value::as_array)
    {
        for (index, op) in body.iter().enumerate() {
            visit_destinations(
                op,
                &format!("{path}.ForEachActorInRadius.body[{index}]"),
                check,
            );
        }
    }
}
