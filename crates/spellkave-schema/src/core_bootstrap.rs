//! Kernel bootstrap vocabulary shared by admission, offline validation and explanation.
//! Kept as an inline literal: no repository-file dependency in deployed WASM.

pub const CORE_BOOTSTRAP_MANIFEST: &str = r#"#:schema https://spellkave.dev/schema/world-manifest-1.0.0.json
schema_version = "1.0.0"
[metadata]
profile = "core-bootstrap"

# Kernel remnant (sk-server ADR-0174): only the rows that world server code
# still names. Conditions, roles, capabilities, and action templates are
# authored content. The core fixture lives under
# packages/spellkave-mechanics/fixtures/core/base/.

[[condition_remove_policy_definitions]]
policy_id = "core/remove_policy/independent_lifetime"
bundle_id = "core"
display_name = "Independent lifetime"
remove_predicate_source = "0 == 1"

[[stacking_discipline_definitions]]
discipline_id = "core/stacking/single"
bundle_id = "core"
display_name = "Single active row"
stack_count_outcome_source = "stack_count"
expires_at_tick_outcome_source = "-1"

"#;

pub struct CoreExtentKindSeed {
    pub kind_id: &'static str,
    pub resolution_shape: &'static str,
    pub description: &'static str,
}

pub const CORE_EXTENT_KINDS: &[CoreExtentKindSeed] = &[
    CoreExtentKindSeed {
        kind_id: "bundle",
        resolution_shape: "Bundle",
        description: "authored entity membership only; excludes graphs, players and runtime spawns",
    },
    CoreExtentKindSeed {
        kind_id: "place_graph",
        resolution_shape: "PlaceGraph",
        description: "place_graph_definition extent, including child combat grids",
    },
    // Membership tag equals the raw extent_ref: any entity carrying that exact
    // tag IS a member. Choose party refs from a namespace nothing else uses
    // (e.g. srd.party.*). sk-ntz.7 retired the member_of:<party> prefix.
    CoreExtentKindSeed {
        kind_id: "party",
        resolution_shape: "Party",
        description: "party membership-tag extent (extent_ref is the entity tag) plus current encounter union; any entity carrying that exact tag is a member — choose party refs from a namespace nothing else uses (e.g. srd.party.*)",
    },
];
