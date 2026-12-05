use std::collections::{BTreeMap, BTreeSet};

use spellkave_schema::Manifest;

use crate::{fatal, reference_scope::BundleScope, Diagnostic, LiveVocabulary};

/// A pose component natural key must contain a non-whitespace character.
pub const MF_VAL_POSE_COMPONENT_ID: &str = "MF-VAL-409";
/// A pose component natural key occurs more than once in the submission.
pub const MF_VAL_POSE_COMPONENT_DUP: &str = "MF-VAL-410";
/// A pose component requires a declared or registered bundle.
pub const MF_VAL_POSE_COMPONENT_BUNDLE: &str = "MF-VAL-411";
/// A pose component is already registered to another bundle.
pub const MF_VAL_POSE_COMPONENT_OWNER: &str = "MF-VAL-412";
/// A graph or combat grid blueprint must select an in-scope elevation component.
pub const MF_VAL_PLACE_ELEVATION_COMPONENT: &str = "MF-VAL-415";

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

/// Validate the pose selectors on place graphs and combat grid blueprints.
///
/// The doctor can pass installed graphs, nodes and edges as manifest rows and
/// supply the installed dependency and component catalog through `live`.
pub fn validate_place_elevation(
    manifest: &Manifest,
    live: Option<&LiveVocabulary>,
    diags: &mut Vec<Diagnostic>,
) {
    let graphs: BTreeMap<_, _> = manifest
        .place_graphs
        .iter()
        .map(|r| (r.place_graph_id.as_str(), r))
        .collect();
    let graph_selector = |id: &str| {
        if let Some(graph) = graphs.get(id) {
            return Some((
                graph.bundle_id.as_str(),
                graph.elevation_component_id.as_str(),
            ));
        }
        let live = live?;
        let owner = live.place_graphs.get(id)?;
        let component = live
            .place_graph_elevation_components
            .get(id)
            .map_or("", String::as_str);
        Some((owner.as_str(), component))
    };

    let mut required: BTreeSet<_> = manifest
        .place_nodes
        .iter()
        .filter(|r| r.pose_elevation_present)
        .map(|r| r.place_graph_id.as_str())
        .collect();
    for edge in manifest
        .place_edges
        .iter()
        .filter(|r| r.pose_dt_elevation_present)
    {
        if !edge.place_graph_id.is_empty() {
            required.insert(edge.place_graph_id.as_str());
            continue;
        }

        // Node IDs are <graph_id>/<local_id>, and only graph IDs may contain '/'.
        let from = edge.from_node_id.rsplit_once('/').map_or("", |(id, _)| id);
        let to = edge.to_node_id.rsplit_once('/').map_or("", |(id, _)| id);
        required.extend([from, to]);
        let path = format!("place_edges[{}].pose_dt_elevation", edge.edge_key);
        match (graph_selector(from), graph_selector(to)) {
            (Some((_, a)), Some((_, b))) if !a.trim().is_empty() && !b.trim().is_empty() && a != b
                => diags.push(fatal(
                    MF_VAL_PLACE_ELEVATION_COMPONENT,
                    &path,
                    format!("cross-graph elevation delta requires matching selectors, got '{a}' and '{b}'"),
                )),
            (Some(_), Some(_)) => {}
            _ => diags.push(fatal(
                MF_VAL_PLACE_ELEVATION_COMPONENT,
                &path,
                "cross-graph elevation delta requires both endpoint graphs".into(),
            )),
        }
    }
    // Validate explicit selectors even before authors add any inline values.
    let selected = manifest.place_graphs.iter().filter_map(|r| {
        let id = r.place_graph_id.as_str();
        (!r.elevation_component_id.is_empty() && !required.contains(id)).then_some(id)
    });
    let graph_refs = required.iter().copied().chain(selected).filter_map(|id| {
        let (bundle, component) = graph_selector(id)?;
        let blank_message = if required.contains(id) {
            "inline elevation requires an elevation_component_id"
        } else {
            "elevation_component_id must contain a non-whitespace character"
        };
        Some((
            format!("place_graphs[{id}].elevation_component_id"),
            bundle,
            component,
            blank_message,
        ))
    });
    let grid_refs = manifest.combat_grid_blueprints.iter().map(|r| {
        (
            format!(
                "combat_grid_blueprints[{}].elevation_component_id",
                r.blueprint_id
            ),
            r.bundle_id.as_str(),
            r.elevation_component_id.as_str(),
            "grid cell elevations require an elevation_component_id",
        )
    });
    let mut references = graph_refs.chain(grid_refs).peekable();
    if references.peek().is_none() {
        return;
    }

    let empty_dependencies = BTreeMap::new();
    let scope = BundleScope::build_with_live(
        manifest,
        live.map_or(&empty_dependencies, |l| &l.dm.bundle_dependencies),
    );
    let present: BTreeSet<_> = manifest
        .bundles
        .iter()
        .map(|r| r.bundle_id.as_str())
        .collect();
    let mut components: BTreeMap<_, _> = live
        .into_iter()
        .flat_map(|l| {
            l.pose_component_owners.iter().filter(|(id, _)| {
                l.surviving_pose_component_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(*id))
            })
        })
        .map(|(id, owner)| (id.as_str(), owner.as_str()))
        .collect();
    components.extend(
        manifest
            .pose_component_definitions
            .iter()
            .map(|r| (r.component_id.as_str(), r.bundle_id.as_str())),
    );

    for (path, bundle, component, blank_message) in references {
        let message = if component.trim().is_empty() {
            blank_message.into()
        } else {
            let closure = scope.closure_of(bundle);
            match components.get(component) {
                Some(&owner)
                    if owner == bundle || closure.is_some_and(|ids| ids.contains(owner)) =>
                {
                    continue;
                }
                Some(owner) => format!(
                    "pose component '{component}' is owned by '{owner}', outside bundle '{bundle}' and its dependencies"
                ),
                // Standalone fragments can refer to definitions from omitted dependencies.
                None if live.is_none()
                    && closure.is_none_or(|ids| ids.iter().any(|id| !present.contains(id.as_str()))) =>
                {
                    continue;
                }
                None => format!("unknown pose component '{component}'"),
            }
        };
        diags.push(fatal(MF_VAL_PLACE_ELEVATION_COMPONENT, &path, message));
    }
}
