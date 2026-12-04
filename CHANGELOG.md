# Changelog

## Unreleased

- Manifest validation reports MF-VAL-405 for unknown `frontier.` capability
  IDs. The server recognizes 17 fixed IDs and `frontier.bind.<role_id>`.
- MF-VAL-406 rejects either retired session grid edge key, including an empty
  value. Move `grid_edge_affordance_template_id` and
  `grid_edge_affordance_bindings_json` to the referenced combat grid blueprint
  as `edge_affordance_template_id` and `edge_affordance_bindings_json`.
- MF-VAL-225 requires an authored modifier target definition for legacy IDs
  such as `ResolutionCheck` and `Damage`.

## 0.2.0

- Removed the Rust modules `spellkave_schema::refusal` and
  `spellkave_schema::action_economy_window`. The Spellkave server now owns
  the stable reducer refusal codes, turn-boundary tokens, and action-economy
  window helpers. Rust consumers of those modules must migrate before
  upgrading to this version.
- The `@spellkave/validate-wasm` and `@spellkave/authoring-wasm` JavaScript
  APIs are unchanged. Both npm packages take their version from the release
  tag.
