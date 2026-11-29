# ADR-0131: `crates/spellkave-dsl` is the single DSL definition

**Status:** Proposed
**Date:** 2026-09-12
**Author:** Marcel Hild (decision), pi session (record)
**GitHub Issue:** none — tracked as bead `sk-jay0.7.105.7` (parent epic `sk-jay0.7.105`; the backlog lives in beads, `.beads/PRIME.md`)
**Amends:** ADR-0047 (edge A: `dsl_reference()` is the operator-doc source)
**Moved from:** sk-server ADR-0131 on 2026-11-29

> No live `architecture.md` for this decision. Evaluator contracts live in
> [`openspec/specs/world-rule-evaluation/spec.md`](https://github.com/b4arena/spellkave/blob/caabec3c9a6160c10a7f394be9159638fe951144/openspec/specs/world-rule-evaluation/spec.md).
> Operator-doc generation remains ADR-0047 edge A.
>
> **Amended by [ADR-0147](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0147-author-rule-bench.md)**: D-2's public tooling
> surface additionally admits traced evaluation for offline tooling.

---

## Context

Spellkave's interaction language has one implementation that the wasm kernel
will keep: `crates/spellkave-dsl`. Docs and editors still treat authored
expressions as opaque strings. Highlighting, hover, diagnostics, and pretty
layout therefore look like they need "a grammar".

The constraint that forbids a second grammar is already in force for operator
prose (ADR-0047 edge A: `dsl_reference()` generates `dsl-grammar.md`). The
same constraint applies to tokens, parse trees, and editor diagnostics: a
hand-authored TextMate, Prism, Monarch, Shiki, or tree-sitter grammar would
be a copy of the language that can accept or colour text the kernel would
reject.

A second constraint is the kernel host. Modules run as SpacetimeDB wasm: no
C runtime, no `std::time`, evaluation must stay deterministic. Tree-sitter's
generated parser is the wrong source of truth for that host even when it is
the right file format for GitHub Linguist or Neovim.

Tooling that must *show* or diagnose source cannot stop at `compile_*`:
those entry points discard the token stream and the tree. Tokenize and
parse have to be additive public API on the same crate — not a second
language.

## Decision

### D-1: The crate is the language

`crates/spellkave-dsl` SHALL be the single definition of the interaction
DSL. Every consumer that highlights, diagnoses, pretty-prints, or documents
DSL text SHALL call that crate (native, or through
`crates/spellkave-validate-wasm` for Node at docs-build time). A second
grammar file SHALL NOT be authored as a parallel definition.

### D-2: The public surface is tokenize plus parse; implementation stays private

The crate SHALL expose:

- `tokenize`: kind plus byte range, covering the input exhaustively so
  concatenating slices reproduces the source. Parser `lex()` MAY keep
  skipping trivia; `tokenize()` fills gaps rather than changing parse
  behaviour.
- `parse`: a spanned tree for the same expression families `compile_*`
  already accepts, with no evaluation.

`compile_*` behaviour SHALL NOT change. Token kinds SHALL follow the
existing lexer. Dice literals (`d20`, `2d6`) remain a parse recognition
(`try_parse_dice`), not a new token kind. Recursive-descent internals stay
private so a later generated parser (pest, lalrpop, or similar) can replace
them without changing wasm, website, or LSP callers.

### D-3: Website tokens are produced at build time; the browser does not parse DSL

The documentation projector (Node) SHALL call the wasm export of `tokenize`
and SHALL ship the token stream (and identifier-to-route positions) in the
page JSON. The website SHALL colour and link from that stream. It SHALL NOT
add a highlighting library whose grammar is a second definition of the
language.

### D-4: Tree-sitter is declined as source of truth

A tree-sitter grammar SHALL NOT be the definition of this language, SHALL
NOT replace the kernel parser, and SHALL NOT be hand-authored in this
epic. A *generated* tree-sitter view, gated by a corpus differential against
`crates/spellkave-dsl` over the SRD fixture expressions, is out of scope
until a named consumer exists (GitHub Linguist, Neovim, Zed, or Helix) and
has its own bead.

### D-5: pest/lalrpop is an internal swap, not a day-one rewrite

Replacing the hand-written parser with a Rust-native grammar file is
allowed only behind D-2's public API, and only as a later bead. It is not
a prerequisite for website highlighting or the language server.

## Rationale

The kernel cannot leave Rust/wasm. Any "one grammar file for the whole
stack" that is not this crate therefore becomes either a copy (highlighter,
hand-written tree-sitter) or a host-incompatible runtime (tree-sitter as
SoT). ADR-0047 already won the copy argument for operator docs; diagnostics
that disagree with `compile_*` would be a worse copy — they would lie to
authors.

Exposing tokenize and parse, rather than rewriting the parser first, is the
future-safe seam: callers bind to the crate, internals can move. Dice as a
token kind would be a second recognition path next to `try_parse_dice` and
would drift. Trivia as gap-fill keeps `lex()` byte-identical for the
evaluator.

Build-time tokenization gives the reader exact fidelity at zero browser
parse cost and reuses the existing validate-wasm drift gate.

## Consequences

### Positive

- Website, LSP, and kernel cannot disagree on what is legal DSL without a
  crate change.
- A later parser rewrite does not churn wasm exports or editor protocol.
- ADR-0047 edge A stays the operator-doc path; this ADR does not replace it.

### Negative

- The hand-written recursive-descent parser remains until a later swap.
- Ecosystems that insist on a grammar *file* (Linguist, Neovim) get nothing
  until a generated-view bead exists.
- `tokenize`/`parse` become a shipped surface and need the same care as
  other public crate API.

### Known Gaps

- **G-1:** Generated tree-sitter view — only when a named consumer is
  beaded; differential over `packages/spellkave-srd-cc/fixtures` is the
  gate.
- **G-2:** Internal pest/lalrpop replacement behind D-2 — not this epic.
- **G-3:** This ADR does not land tokenize, wasm, website, or LSP; those
  are `sk-jay0.7.105.*` children on the same change.

## Alternatives Considered

### Alternative A: Tree-sitter as the source of truth

One `.js` grammar would feed GitHub, Neovim, Zed, Helix, and — if bound —
Rust. Rejected: the kernel host cannot take a C tree-sitter runtime, so the
wasm parser would remain a second definition until a full replacement that
this epic is not. Hand-authoring the grammar now is the copy ADR-0047
forbids.

### Alternative B: pest or lalrpop rewrite before any tooling

A Rust-native grammar file generating the kernel parser would be a single
definition the wasm host can run. Rejected as day-one work: it rewrites a
tested evaluator (fixture corpus, `dsl_reference()` example gates) before
the public tokenize/parse seam exists to differential-test against, and it
delays reader/author tooling. Allowed later as G-2.

### Alternative C: Hand-authored highlighter grammar (TextMate / Prism / Monarch / Shiki)

Cheap website colour. Rejected: a second definition, no `compile_*`
fidelity, forbidden by D-1 and by `sk-jay0.7.105.4` (no highlighting
dependency on `apps/website`).

### Alternative D: Status quo — opaque strings

No crate API change. Rejected: the docs site cannot break or link
expressions, and authors get no diagnostics until a generator run. The
language stays unimplemented as a language.

## References

- Bead `sk-jay0.7.105` and child `sk-jay0.7.105.7`
- [ADR-0047](https://github.com/b4mad-technologies/sk-sdk/blob/main/adr/0047-authoring-corpus-single-source-and-drift-guards.md) — one
  source per edge; `dsl_reference()` → `dsl-grammar.md`
- [ADR-0118](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0118-slot-compatibility-predicate-is-a-closed-mini-grammar.md)
  — a *different* closed grammar, deliberately not `spellkave-dsl`
- [ADR-0147](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0147-author-rule-bench.md) — Author rule bench
- [`openspec/specs/world-rule-evaluation/spec.md`](https://github.com/b4arena/spellkave/blob/caabec3c9a6160c10a7f394be9159638fe951144/openspec/specs/world-rule-evaluation/spec.md)
- `crates/spellkave-dsl/src/lib.rs` — `lex`, `try_parse_dice`, `compile_*`,
  `dsl_reference`
- `crates/spellkave-validate-wasm` — existing JS bridge; `just build-validate-wasm`

## Postscript — 2026-09-29 — Amending D-2: traced evaluation joins the public surface (ADR-0147)

[ADR-0147](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0147-author-rule-bench.md) amends D-2 to admit traced evaluation as
an opt-in public entry point of `crates/spellkave-dsl` alongside `tokenize` and
`parse`. D-1's single-definition maxim is preserved. D-3 is website-scoped and
unchanged. The server module never calls traced evaluation.
