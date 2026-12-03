//! Kernel bootstrap vocabulary shared by admission, offline validation and explanation.
//! Kept as an inline literal: no repository-file dependency in deployed WASM.

pub const CORE_BOOTSTRAP_MANIFEST: &str = r#"#:schema https://spellkave.dev/schema/world-manifest-1.0.0.json
schema_version = "1.0.0"
[metadata]
profile = "core-bootstrap"

# Kernel remnant (sk-server ADR-0174): only the rows that world server code
# still names. The presence entity definition is created for role presence
# bodies; the controlled condition is the claim lock. Every other row of the
# former bootstrap (capability catalog, roles, perceive templates, equip and
# unequip verbs) is content and lives in the authored core fixture under
# packages/spellkave-mechanics/fixtures/core/base/.

[[entity_definitions]]
entity_def_id = "core/presence"
bundle_id = "core"
display_name = "Role presence"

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

[[condition_definitions]]
condition_definition_id = "core/condition/controlled"
bundle_id = "core"
description = "Steering claim-lock (Item 20): applied to a remotely-steered entity while an autonomy claim holds it; the world_tick autonomy dispatcher skips any entity carrying an active instance of this condition. Not a PLAYER-facing condition (sk-eky) — infrastructure for claim/autonomy only."
display_name = "Controlled"
gate_predicate_source = ""
grants_capability_while_active = []
suppresses_capability_while_active = []
hooks = []
implies = []
modifier_template_id = ""
observable = false
remove_time_policy = "core/remove_policy/independent_lifetime"
stacking_rule = "core/stacking/single"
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
