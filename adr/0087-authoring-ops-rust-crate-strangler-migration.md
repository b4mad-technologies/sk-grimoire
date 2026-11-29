# ADR: Authoring Ops Move to Rust via Incremental Strangler — `spellkave-authoring` Crate

**Status:** Active
**Date:** 2026-07-24
**Author:** Marcel Hild
**GitHub Issue:** #1968
**Amends:** ADR-0072, ADR-0085, ADR-0086
**Moved from:** sk-server ADR-0087 on 2026-11-29

> **Live architecture:** see
> [`openspec/specs/world-manifest-authoring/architecture.md`](https://github.com/b4arena/spellkave/blob/caabec3c9a6160c10a7f394be9159638fe951144/openspec/specs/world-manifest-authoring/architecture.md).
> This ADR records *why* the compose/patch migration takes the shape it does;
> what the authoring-ops surface *is* today (once implemented) lives in the
> architecture doc.

---

## Context

`sandbox/sk-sndbx-unified-authoring/PLAN.md` R7 ("Rust owns logic and ops;
TypeScript is syntactic sugar") was **agreed** (D2) at the start of the
unified-authoring effort: the IR is `spellkave_schema::Manifest`,
Rust-owned; TS packages are thin wasm bindings + host ergonomics, never a
second implementation of manifest semantics. Phases 1–5 (PR #1969) shipped
`r_apply_manifest_delta` (ADR-0085) and `r_export_manifest` (ADR-0086), closing
the write and read halves of live authoring server-side. **R7 itself was never
executed for the client-side authoring package** — `PLAN.md`'s own grounding
facts named the gap on day one: *"TS `world-author` violates R7 today:
`compose.ts` (~1000 lines of render/merge logic) and `patch.ts` reimplement
manifest operations in TS although `render_manifest` exists in Rust. Primary
migration candidate."* ADR-0086's own References section (D2b) staged the
inverse mapping the same way: (1) client spike, (2) server export reducer,
(3) "a shared crate as the end state" — this ADR is that stage 3 decision for
the **compose/patch** half of the authoring surface (a distinct migration from
ADR-0086's server-side export inverse, but the same "shared crate, one source
of truth" end-state PLAN.md named).

Two concrete drift incidents proved this is not a theoretical duplication
risk:

- **The `shapeParamsJson` byte-format bug.** `packages/spellkave-companion-agent/src/authoring-verbs.ts`'s
  `shapeParamsJson` hand-mirrors `compose.ts`'s `ActorBehavior.areaShapeParamsJson`
  default-formatting convention (`{"radius_m": 5.0}` — a space after the colon,
  `toFixed(1)` for a whole number) so a verb-authored AoE spell renders
  byte-identical TOML to the same spell authored via the `compose.ts` cluster
  builder. The bug went undetected for multiple verb-UX rounds because no
  `spellkave_define_behavior` caller had exercised the `aoe` shape against an
  already-committed, byte-diff-gated fixture until the srd-migration round
  reached `spell-actions.toml` — at which point the committed drift gate
  caught a **real** divergence (compact `JSON.stringify` vs. the literal
  spacing convention) between two independent TypeScript implementations of
  the same formatting rule.
- **The `ids()` namespace hand-mirror.** `compose.ts`'s `ids()` derived
  capability/action/outcome/affordance ids under a hardcoded `srd/` namespace,
  with only a `capabilityId` override hook for the id as a whole. Because
  `define_behavior` needed a bundle-generic namespace, its first implementation
  **hand-mirrored** `compose.ts`'s "aoe" wiring rather than reusing it — two
  copies of the same row-shape logic coexisted across several verb-UX rounds
  until a later round added an `idNamespace` override to `compose.ts` and
  deleted the hand-mirror.

Both incidents are instances of the same root cause: **the row-generation and
field-shape logic that Rust already owns as typed struct definitions
(`spellkave-schema`) is independently re-derived by hand in TypeScript**, and
every re-derivation is a fresh chance for the two copies to diverge.
`patch.ts`'s own comments make the shadow-copy relationship explicit — several
ops cite exact `crates/spellkave-schema/src/lib.rs` line numbers as their proof
of correctness (e.g. "`RollTableEntryRow` has NO `bundle_id` field
(`crates/spellkave-schema/src/lib.rs:1209`)... emitting one fails
`deny_unknown_fields`"), i.e. a human/agent manually re-verifies a fact the
Rust compiler already enforces natively for any code that lives in the same
crate as the struct.

The migration also inherits the **existing empty-diff drift-gate
infrastructure** built during phases 1–5 as a byproduct of the
fixtures-become-generated-artifacts work (#1968 backlog): `check-core-fixture-drift.sh`,
`check-srd-fixture-drift.sh`, `check-phandelver-fixture-drift.sh`,
`check-doc-examples-drift.sh`, and `check-importer-drift.sh` all prove
"generator output == committed TOML, byte-for-byte" across the full corpus of
existing `compose.ts` callers (every SRD spell/monster-action behavior, every
doc example, every Foundry import). `check-validate-wasm-drift.sh` separately
proves "vendored wasm build output == fresh wasm build output" by comparing
**runtime exports**, not bytes (wasm-pack output is not byte-reproducible
across toolchain versions) — the exact comparison shape a TS-vs-Rust
authoring-ops parity check needs, since a Rust port is not expected to produce
byte-identical *source*, only byte-identical *TOML output*.

Separately, `world-explorer`'s legacy author-arm (`packages/world-explorer/src/author-agent.ts`,
`author-dm.ts`'s `DmMutationPort`) is a second, older authoring surface —
predating the unified AUTHOR verb layer (`authoring-verbs.ts`) and the
`r_apply_manifest_delta` upsert path (ADR-0085). It registers its own
`spellkave_write_manifest_toml` tool (a same-named but separately-implemented
constant, decoupled from the retired companion-agent export per #1968 backlog
item 7's own finding) and a granular-reducer `DmMutationPort` that carries only
per-row local checks, not the full validator (an accepted ADR-0025
partial-bypass, design D1b, at the time it was built). #1968's backlog
explicitly parks its retirement as "Phase 6 / R7 territory" (item 9).

## Decision

### D-1: A new Rust crate, `spellkave-authoring`, owns row-generation and patch-op logic; TS is a thin wasm-bound wrapper

`crates/spellkave-authoring` becomes the single implementation of:

- **Cluster/compose row-generation** — the `ActorBehavior` shape machine
  (`compose.ts`'s `clusterRows`, all 8 shapes: `single-target`, `aoe`, `zone`,
  `scheduled-zone`, `env-state`, `summon`, `outcome-graph`, `clock`, plus the
  `attacks`/`resourceCost`/`bindToDefinition`/`defInstance` cross-cutting
  modifiers) and the merge/render helpers (`mergeRowTables`,
  `renderFragmentFromRows`, `stripManifestHeaders`).
- **Patch ops** — every `patchManifest` operation (`add-entity`, `add-actor`,
  … all 13), including their upsert-by-natural-key semantics and the
  optional/stringifiable/u64-ish field-coercion rules.
- **The row-kind natural-key table** — `row-kinds.ts`'s
  `ROW_KIND_NATURAL_KEY`, promoted to a Rust `const` co-located with (and
  checked against) the `spellkave-schema` struct definitions it already
  mirrors by hand.
- **Target-aware validation augmentation** — `authoring-verbs.ts`'s
  `augmentForValidation`/`dropTargetDeferredDiagnostics` merge-by-natural-key
  logic, which independently re-derives the server's own
  `augment_for_validation` (`server/src/manifest/mod.rs`) shape.

TypeScript packages (`@spellkave/world-author`, `@spellkave/companion-agent`)
keep: tool/param schemas (typebox definitions), CLI arg parsing, the
`AuthorTarget` driver abstraction (live/local connection resolution), and
orchestration (which ops to call, in what order, mapping validator
diagnostics back to tool params) — the "host ergonomics" R7 always reserved
for TS (Q6). No manifest *semantics* — what rows a shape produces, what a
natural key is, how a target's rows merge into a validation view — lives in
TypeScript once this migration completes.

### D-2: Incremental strangler migration, one shape/op-group per slice, gated by the existing drift infrastructure — not a big-bang port

Each slice: (1) port one behavior shape (or one natural op-group of patch ops)
to `spellkave-authoring`, (2) expose it through a wasm export mirroring the
existing `spellkave-validate-wasm` shape, (3) swap the corresponding TS
function body to call the wasm export and delete the hand-written TS logic it
replaces, (4) prove parity by re-running the **existing** empty-diff drift
gates (`check-core-fixture-drift.sh`, `check-srd-fixture-drift.sh`,
`check-phandelver-fixture-drift.sh`, `check-doc-examples-drift.sh`,
`check-importer-drift.sh`) plus a new `check-authoring-wasm-drift.sh` modeled
on `check-validate-wasm-drift.sh`'s output-comparison shape. TS function
signatures and call sites stay stable throughout the migration — callers
(`authoring-verbs.ts`, every `scripts/*/verb-fixture.ts` driver) never observe
a difference mid-migration; the only visible change is which language
computed the output.

This makes the **already-existing** drift-gate corpus (every SRD spell,
every monster action, every doc example, every phandelver fragment migrated
onto the verb layer over the preceding rounds) double as the migration's own
regression suite, at effectively zero new test-authoring cost: these fixtures
already exercise every shape and most patch ops, and the gates already run in
CI. The `shapeParamsJson` incident is direct evidence this class of gate
catches exactly the divergence this migration eliminates by construction —
extending the same mechanism to "TS output == Rust-wasm output" for the
identical fixture corpus is the natural generalization, not new
infrastructure.

**Frozen-oracle invariant (binding, canon-warden condition):** the fixture
drift gates are a TS-vs-Rust parity oracle ONLY while the committed fixture
TOML stays frozen as old-TS-authored bytes. A slice MUST NOT regenerate and
commit fixture bytes in the same slice that routes a code path through wasm —
otherwise the gate compares wasm output to itself and the parity proof is
vacuous. Fixture regeneration, when ever needed, happens in a separate slice
AFTER the parity slice has proven byte-equality against the frozen oracle.

### D-3: wasm API shape mirrors `spellkave-validate-wasm`'s existing precedent

- **u64-carrying fields cross the wasm/JS wire as decimal-digit strings**,
  never native JS numbers past `Number.MAX_SAFE_INTEGER` — the exact
  `stringify_u64_fields`/`u64_flexible` discipline `spellkave-validate-wasm`
  and `spellkave-schema::wire_u64` already ship (#1968 backlog item 2). A new
  crate reuses `spellkave_schema::wire_u64` directly rather than reinventing
  the convention.
- **`serde_json`'s `preserve_order` feature stays OFF.** `spellkave-validate-wasm`'s
  own doc comment names the reason: turning it on flips `Value::Object`'s
  iteration from insertion order to alphabetical `BTreeMap` order, and Cargo
  feature unification would carry that into every crate sharing the
  workspace's `serde_json` version — including `spellkave-format::render_manifest`'s
  `to_value(manifest)` hop, silently reordering every committed TOML row.
  `spellkave-authoring` depends on the same workspace `serde_json`; it MUST
  NOT enable `preserve_order` for the same reason, and any JSON text
  post-processing it needs (mirroring `stringify_u64_fields`'s "rewrite text,
  never walk `Value`" approach) follows the same discipline.
- **Dual node/web wasm-pack targets, vendored** — `crates/spellkave-authoring/pkg{,-web}/`
  committed as build artifacts (so `just ci-js` stays offline), built via
  `wasm-pack build --target nodejs` / `--target web`, exactly mirroring
  `crates/spellkave-validate-wasm/pkg{,-web}/`.
- **The drift gate compares runtime exports, not bytes** — `check-authoring-wasm-drift.sh`
  builds a fresh package and diffs specific function outputs over a small
  fixture set, the same shape `check-validate-wasm-drift.sh` already uses,
  because wasm-pack output is not byte-reproducible across toolchain/wasm-opt
  versions.

### D-4: `world-explorer`'s legacy author-arm retires once the unified verb layer's parity is proven, as a separate but related slice sequence

1. Confirm the unified AUTHOR verb subset (`authoring-verbs.ts`, 18 tools) +
   `r_apply_manifest_delta` covers every use case
   `author-agent.ts`/`author-dm.ts` serve today (free-form scratch-bundle
   authoring via `spellkave_write_manifest_toml`; granular live mutation via
   `DmMutationPort`'s `createEntity`/`createAffordanceTemplate`/`updateNicheDefinition`).
2. Migrate `world-explorer`'s wanderer/author Tier-3-manual loop to call the
   unified verb layer instead of its own tools.
3. Delete `WRITE_MANIFEST_TOOL`, `buildAuthorTools`, `DmMutationPort`,
   `buildMutationTools`, and `connectDmMutations` once live parity is proven
   (these paths are LOCAL-ONLY/live-provider and never run in CI — the gate is
   a live Tier-3 manual proof, not a suite).
4. Delete `author-agent.ts`/`author-dm.ts` once nothing imports them.

This sequence runs independently of D-1/D-2 (it retires a *consumer* of the
old authoring surface, not the surface itself) and MAY interleave with the
compose/patch strangler slices.

### D-5: Residual literal `docs/modding/**` path references in crates are corrected in the same effort

`crates/spellkave-validate/src/refs.rs` (2 references) and
`crates/spellkave-dsl/src/lib.rs` (1 reference) still cite `docs/modding/*.md`
paths as doc-comment pointers, stale since R1 physically moved that prose to
`packages/spellkave-world-author/docs/**`. Corrected to the new location as a
small, independent cleanup slice — no functional effect, doc-comment accuracy
only.

## Rationale

**Strangler (D-2) over big-bang (Alternative A):** `compose.ts` is 1272 lines
covering 8 independently-shaped behaviors plus several cross-cutting
modifiers (`attacks`, `resourceCost`, `bindToDefinition`); `patch.ts` is 720
lines across 13 ops. A single PR porting all of it is exactly the kind of
large, hard-to-bisect batch the effort's own working method (isolated
worktrees, one-agent-one-scope, pathspec-scoped commits, canon-warden gates
*before* substrate lands) was built to avoid — and a regression discovered
post-port has no small unit to revert. Slicing by shape/op-group keeps every
slice independently reviewable, revertible, and provable against the existing
drift corpus without waiting for the whole migration to land.

**Reusing the drift gates (D-2) over building a new parity harness:** the
gates already exist, already run in CI, already cover the full existing
fixture corpus (every migrated SRD/phandelver/doc-example script), and have
already caught a real cross-implementation divergence
(`shapeParamsJson`). Building a bespoke "compose.ts vs spellkave-authoring"
comparison harness would duplicate infrastructure that is sitting there,
proven, and already wired into the CI umbrella (`just ci-js`) — the smaller,
honest move is extending it, not replacing it.

**IR-only ownership (Alternative C) rejected:** it would leave the shape
*dispatch* logic (which frame_write topology a shape produces) in TypeScript
— exactly the class of logic both incidents this ADR cites came from. A
batch "give me rows for this shape" API still requires the CALLER to know the
shape semantics to construct the input correctly, which does not close the
duplication gap; it only moves where the duplicate lives.

**wasm API shape (D-3) reuses `spellkave-validate-wasm`'s precedent instead of
inventing a new convention:** the u64-digit-string fix and the
`preserve_order` avoidance are both already-paid-for lessons (#1968 backlog
item 2, and the row-reordering footgun named in that crate's own doc
comments) — reusing them is strictly cheaper and safer than an independent
crate rediscovering the same traps.

## Consequences

### Positive

- Closes the concrete duplication risk both cited incidents demonstrate:
  once complete, a shape/op's row-generation logic exists in exactly one
  place, and a Rust compile error — not a byte-diff gate catching it after
  the fact — is the first line of defense against the next `shapeParamsJson`-
  or `ids()`-class bug.
- `row-kinds.ts`'s hand-copied natural-key table becomes a generated/derived
  artifact instead of a manually-maintained shadow of `spellkave-schema`.
- The existing drift-gate investment (five fixture-drift gates + the
  `validate-wasm-drift` comparison pattern) pays for itself a second time as
  the migration's regression suite, at near-zero new test-authoring cost.
- `world-explorer`'s author-arm retirement removes a second, partially-gated
  (ADR-0025 partial-bypass) authoring surface, leaving exactly one
  (`authoring-verbs.ts` + `r_apply_manifest_delta`) — fewer places a future
  author-tool change must be made twice.

### Negative

- Two implementations of the same logic coexist for the duration of the
  migration (one shape/op-group at a time) — a real, bounded window where
  drift is still possible. Mitigated by keeping each slice's window short and
  gated by the parity harness on every commit within it, never merged
  mid-slice with the old TS path silently still authoritative.
- A new wasm crate + dual-target vendoring adds a second vendored-package
  drift gate (`check-authoring-wasm-drift.sh`) to the CI umbrella, alongside
  the existing `check-validate-wasm-drift.sh` — more moving parts in the
  rust-lane wasm build step, though the pattern is proven.
- `spellkave-authoring`'s exact crate boundary relative to `spellkave-format`/
  `spellkave-validate` (a new crate vs. new modules in an existing one) is
  left to the implementer's first slice to settle against the real code,
  rather than fixed here (Known Gap G-1).

### Known Gaps

- **G-1:** Whether `spellkave-authoring` is a genuinely new crate or new
  modules added to `spellkave-format` is an implementation-time call, not
  fixed by this ADR — the deciding factor (shared dependency surface,
  wasm-bindgen entry point count) is only fully visible once the first slice
  (row-kinds table + the smallest patch-op group) is underway.
- **G-2:** The exact task-slice boundaries for the 8 compose shapes (ship
  smallest-first vs. highest-drift-risk-first) is an implementer sequencing
  choice within D-2's per-shape granularity, not fixed here.

## Alternatives Considered

### Alternative A: Big-bang port

Port all of `compose.ts` + `patch.ts` to `spellkave-authoring` in one PR,
wasm-bind it, delete the TS implementations wholesale. **Rejected**: 1272 +
720 lines of dense, shape-specific domain logic in one review is exactly the
blast radius the effort's established one-agent-one-scope working method
exists to avoid; a regression has no small unit to bisect or revert, and the
canon-warden gate would have to review an enormous diff in one pass instead
of the per-slice review the strangler approach allows.

### Alternative B: Build a new bespoke TS-vs-Rust parity test harness

Instead of reusing the fixture-drift gates, write a purpose-built comparison
suite that calls both `compose.ts` and the new crate's wasm export for a
curated set of synthetic inputs and diffs the results. **Rejected as
redundant**: the existing drift-gate corpus already IS this comparison for
every real, committed fixture in the repo (not synthetic inputs), already
runs in CI, and has already proven it catches this exact class of bug.
Building a parallel harness would cost real engineering time to prove
something the existing infrastructure already proves for free.

### Alternative C: IR-only ownership (Rust owns row-generation via a batch API; TS keeps the cluster DSL / shape dispatch)

Rust exposes a generic "build these rows from this typed shape input" batch
call; TypeScript keeps deciding which shape to build and how to assemble the
input. **Rejected**: the shape-dispatch logic is exactly where the cited
drift incidents originated (which frame_write topology, which id-derivation
rule per shape) — leaving it in TS does not close the duplication gap this
ADR exists to close, it only relocates it one layer up.

## References

- `sandbox/sk-sndbx-unified-authoring/PLAN.md` — R7 (agreed D2), the grounding
  fact naming `compose.ts`/`patch.ts` as "primary migration candidate";
  D2b's staged end-state ("a shared crate... one source of truth").
- GitHub issue #1968 — "Phase 6 / R7 migration" backlog item; backlog item 9
  ("world-explorer author-arm retirement"); the `shapeParamsJson` byte-format
  bug and the `ids()` namespace hand-mirror finding, both recorded in-thread.
- `packages/spellkave-world-author/src/compose.ts`,
  `packages/spellkave-world-author/src/patch.ts`,
  `packages/spellkave-world-author/src/row-kinds.ts` — the TS implementations
  this ADR migrates.
- `packages/spellkave-companion-agent/src/authoring-verbs.ts` — `shapeParamsJson`
  (the cited bug), `augmentForValidation`/`dropTargetDeferredDiagnostics` (the
  target-aware validation logic this ADR also migrates).
- `packages/world-explorer/src/author-agent.ts`, `author-dm.ts` — the legacy
  author-arm D-4 retires.
- **ADR-0085** — live-authoring upsert apply (`r_apply_manifest_delta`); the
  write half this ADR's migration does not touch.
- **ADR-0086** — snapshot export + dual DSL storage; D2b's staged end-state
  this ADR's D-1 formalizes for the compose/patch half (a distinct half from
  ADR-0086's server-side export inverse).
- `crates/spellkave-validate-wasm/src/lib.rs` — the u64-digit-string
  (`stringify_u64_fields`) and `preserve_order`-avoidance precedents D-3
  reuses; `crates/spellkave-schema/src/wire_u64.rs` — the `u64_flexible`
  deserializer this ADR's crate depends on directly.
- `scripts/ci/check-validate-wasm-drift.sh` — the output-comparison drift-gate
  shape `check-authoring-wasm-drift.sh` (D-2/D-3) mirrors.
- `scripts/ci/check-core-fixture-drift.sh`, `check-srd-fixture-drift.sh`,
  `check-phandelver-fixture-drift.sh`, `check-doc-examples-drift.sh`,
  `check-importer-drift.sh` — the existing empty-diff gates D-2 repurposes as
  the migration's parity harness.
