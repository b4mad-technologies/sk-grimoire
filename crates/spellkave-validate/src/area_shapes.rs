use crate::reference_scope::{resolve_scoped_ref, BundleScope, RefResolution};
use crate::{Diagnostic, Severity};
use serde_json::Value;
use spellkave_schema::Manifest;
use std::collections::{BTreeMap, BTreeSet};

pub const MF_VAL_AREA_SHAPE_PARAMS: &str = "MF-VAL-361";

pub const MF_VAL_GRID_CELL_SHAPE: &str = "MF-VAL-399";

pub fn validate_area_shape_params(manifest: &Manifest, diags: &mut Vec<Diagnostic>) {
    if !manifest.combat_grid_blueprints.is_empty() {
        let scope = BundleScope::build_explicit(manifest);
        let present: BTreeSet<_> = manifest
            .bundles
            .iter()
            .map(|b| b.bundle_id.as_str())
            .collect();
        let owners: BTreeMap<_, _> = manifest
            .area_shape_definitions
            .iter()
            .map(|r| (r.shape_id.as_str(), r.bundle_id.as_str()))
            .collect();
        let cubes: BTreeSet<_> = manifest
            .area_shape_definitions
            .iter()
            .filter(|r| r.geometry == "Cube")
            .map(|r| r.shape_id.as_str())
            .collect();
        for grid in &manifest.combat_grid_blueprints {
            let id = grid.cell_shape_id.as_str();
            let valid = !id.trim().is_empty()
                && match resolve_scoped_ref(&grid.bundle_id, id, &owners, &scope, &present) {
                    RefResolution::Trusted => true,
                    RefResolution::InScope => cubes.contains(id),
                    _ => false,
                };
            if !valid {
                diags.push(crate::fatal(
                    MF_VAL_GRID_CELL_SHAPE,
                    &format!(
                        "combat_grid_blueprints[{}].cell_shape_id",
                        grid.blueprint_id
                    ),
                    format!(
                        "cell_shape_id '{id}' must name an in-scope area shape with Cube geometry"
                    ),
                ));
            }
        }
    }
    let geometry = |shape: &str| {
        manifest
            .area_shape_definitions
            .iter()
            .find(|row| row.shape_id == shape)
            .map(|row| row.geometry.clone())
            .unwrap_or_default()
    };
    for bundle in &manifest.bundles {
        validate_params(
            &geometry(&bundle.default_extent_shape_id),
            &bundle.default_extent_params_json,
            "bundles.default_extent_params_json",
            diags,
        );
    }
    for node in &manifest.place_nodes {
        validate_params(
            &geometry(&node.extent_shape_id),
            &node.extent_params_json,
            "place_nodes.extent_params_json",
            diags,
        );
    }
    for row in &manifest.consequence_frame_writes {
        walk_frame_write(
            &row.frame_write,
            "consequence_frame_writes.frame_write",
            &geometry,
            diags,
        );
    }
}

fn walk_frame_write(
    value: &Value,
    path: &str,
    geometry: &dyn Fn(&str) -> String,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(fields) = value.get("ForEachActorInRadius").and_then(Value::as_object) else {
        return;
    };
    if let (Some(shape), Some(params)) = (
        fields.get("shape_id").and_then(Value::as_str),
        fields.get("shape_params_json").and_then(Value::as_str),
    ) {
        validate_params(&geometry(shape), params, path, diags);
    }
    if let Some(body) = fields.get("body").and_then(Value::as_array) {
        for op in body {
            walk_frame_write(op, path, geometry, diags);
        }
    }
}

/// Checks the parameters of a shape by the `geometry` of its authored row
/// (empty when the manifest does not author the shape), never by its id.
fn validate_params(geometry: &str, source: &str, path: &str, diags: &mut Vec<Diagnostic>) {
    if geometry.is_empty() {
        return;
    }
    let parsed: Value = match serde_json::from_str(source) {
        Ok(Value::Object(map)) => Value::Object(map),
        _ => return push(path, "area shape params must be a JSON object", diags),
    };
    let (required, overrides): (&str, &[&str]) = match geometry {
        "Cube" => ("extent_m", &["extent_x_m", "extent_y_m", "extent_z_m"]),
        "Sphere" => ("radius_m", &["radius_x_m", "radius_y_m", "radius_z_m"]),
        _ => return,
    };
    for key in std::iter::once(required).chain(overrides.iter().copied()) {
        let Some(value) = parsed.get(key) else {
            if key == required {
                push(
                    path,
                    &format!("area shape params require numeric '{key}'"),
                    diags,
                );
            }
            continue;
        };
        let Some(number) = value.as_f64() else {
            push(
                path,
                &format!("area shape param '{key}' must be numeric"),
                diags,
            );
            continue;
        };
        if !number.is_finite() || !(number as f32).is_finite() || number <= 0.0 {
            push(
                path,
                &format!("area shape param '{key}' must be finite and greater than zero"),
                diags,
            );
        }
    }
}

fn push(path: &str, message: &str, diags: &mut Vec<Diagnostic>) {
    diags.push(Diagnostic {
        code: MF_VAL_AREA_SHAPE_PARAMS.into(),
        severity: Severity::Fatal,
        message: message.into(),
        path: path.into(),
        span: None,
        hint: None,
        details: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_manifest() -> Manifest {
        serde_json::from_value(serde_json::json!({
            "schema_version": "1.0.0",
            "bundles": [
                {"bundle_id":"core","display_name":"Core","author":"test","version":"1"},
                {"bundle_id":"maps","display_name":"Maps","author":"test","version":"1"},
                {"bundle_id":"terrain","display_name":"Terrain","author":"test","version":"1","depends_on":["core"]}
            ],
            "combat_grid_blueprints": [{"blueprint_id":"grid","bundle_id":"maps","width":1,"height":1,"cell_shape_id":"tile","edge_affordance_template_id":"edge"}],
            "area_shape_definitions": [{"shape_id":"tile","bundle_id":"core","geometry":"Cube","parameter_schema_json":"{}"}]
        })).unwrap()
    }

    fn grid_diagnostic(manifest: &Manifest) -> Option<Diagnostic> {
        let mut diags = Vec::new();
        validate_area_shape_params(manifest, &mut diags);
        diags.into_iter().find(|d| d.code == MF_VAL_GRID_CELL_SHAPE)
    }

    #[test]
    fn core_grid_cells_require_a_direct_or_transitive_dependency() {
        let mut manifest = grid_manifest();
        assert_eq!(
            grid_diagnostic(&manifest).unwrap().path,
            "combat_grid_blueprints[grid].cell_shape_id"
        );
        manifest.bundles[1].depends_on = vec!["core".into()];
        assert!(grid_diagnostic(&manifest).is_none());
        manifest.bundles[1].depends_on = vec!["terrain".into()];
        assert!(grid_diagnostic(&manifest).is_none());
    }

    #[test]
    fn grid_accepts_a_same_bundle_cube_and_defers_resolution_for_headerless_deltas() {
        let mut manifest = grid_manifest();
        manifest.area_shape_definitions[0].bundle_id = "maps".into();
        assert!(grid_diagnostic(&manifest).is_none());
        manifest.area_shape_definitions[0].geometry = "Sphere".into();
        assert!(grid_diagnostic(&manifest).is_some());
        manifest.area_shape_definitions.clear();
        assert!(grid_diagnostic(&manifest).is_some());
        manifest.bundles.clear();
        assert!(grid_diagnostic(&manifest).is_none());
        manifest.combat_grid_blueprints[0].cell_shape_id.clear();
        assert!(grid_diagnostic(&manifest).is_some());
    }

    #[test]
    fn grid_defers_resolution_when_an_explicit_dependency_is_absent() {
        let mut manifest = grid_manifest();
        manifest.bundles.remove(0);
        manifest.area_shape_definitions.clear();
        assert!(grid_diagnostic(&manifest).is_some());
        manifest.bundles[0].depends_on = vec!["core".into()];
        assert!(grid_diagnostic(&manifest).is_none());
        manifest.bundles[0].depends_on = vec!["terrain".into()];
        assert!(grid_diagnostic(&manifest).is_none());
    }

    #[test]
    fn admits_independent_positive_overrides_and_rejects_bad_dimensions() {
        let mut diags = Vec::new();
        validate_params(
            "Cube",
            r#"{"extent_m":1,"extent_x_m":4,"extent_y_m":2}"#,
            "p",
            &mut diags,
        );
        assert!(diags.is_empty());
        validate_params(
            "Sphere",
            r#"{"radius_m":1,"radius_z_m":0}"#,
            "p",
            &mut diags,
        );
        assert_eq!(diags[0].code, MF_VAL_AREA_SHAPE_PARAMS);
    }
}
