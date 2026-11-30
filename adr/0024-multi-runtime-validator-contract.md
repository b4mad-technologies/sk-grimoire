# ADR-0024: Multi-Runtime Validator Contract

**Status:** Active
**Date:** 2026-05-03
**Author:** @durandom
**GitHub Issue:** TBD
**Moved from:** sk-server ADR-0024 on 2026-11-29

## Context

Manifest validation is consumed in three runtimes: native CLI, SpacetimeDB wasm,
and browser wasm. A single-source validator is necessary but insufficient unless
runtime parity and CI enforcement are explicit.

## Decision

### D-1: One source, three targets

`spellkave-validate` MUST compile and execute consistently for:

1. Native runtime (CLI usage)
2. `wasm32-unknown-unknown` SpacetimeDB runtime
3. Browser wasm runtime through `spellkave-validate-wasm`

### D-2: Deterministic diagnostics across runtimes

For identical manifest bytes and schema snapshot, diagnostics MUST be
byte-identical across all three runtimes after canonical sorting and
serialization rules defined by the manifest validation spec.

### D-3: CI parity gate is mandatory

CI MUST enforce multi-runtime compilation and parity checks using a dedicated
validator gate script. A parity failure is a release blocker for manifest work.

## Consequences

- Runtime drift is caught before merge.
- Browser, CLI, and reducer admission decisions remain aligned.
- Contributors must preserve deterministic ordering/serialization discipline.

## Postscript 2026-05-13 — Active flip

All three decisions are empirically held:

- **D-1 (three-runtime build):** `crates/spellkave-validate/` is a pure library
  with no platform gates; `crates/spellkave-validate-wasm/` declares
  `crate-type = ["cdylib", "rlib"]` for browser wasm.
  `scripts/ci/check-validator-multiruntime.sh` compiles native,
  `wasm32-unknown-unknown`, and the browser wasm wrapper in sequence.
- **D-2 (byte-identical diagnostics):**
  `crates/spellkave-validate-wasm/tests/multiruntime_drift.rs` asserts
  `browser_diags == native_json` over canonical serialization
  (`diagnostics_to_canonical_json` in `spellkave-validate-wasm/src/lib.rs`).
- **D-3 (CI parity gate):** `.github/workflows/rust.yml` defines the
  `validator_multiruntime` job which runs `just check-validator-multiruntime`;
  the script is `set -euo pipefail`, so any drift fails the build.

Flipping to `Active` per [GitHub #110](https://github.com/durandom/spellkave/issues/110).
