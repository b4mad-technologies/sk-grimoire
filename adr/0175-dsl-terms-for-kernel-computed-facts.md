# ADR-0175: DSL terms for kernel-computed facts

**Status:** Active
**Date:** 2026-12-03
**Author:** Marcel Hild (decision, 2026-12-03, as ADR-0174 D-3.1), Claude (record)
**GitHub Issue:** none — tracked as bead `sk-jay0.7.405.14.102.5` (parent `sk-jay0.7.405.14.102`)
**Implements:** [ADR-0174](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0174-world-server-ships-no-content.md) D-3.1 (sk-server)

---

## Context

Some values that a predicate or an outcome reads are not authored state.
The kernel computes them: the world tick, the quantity argument of a
dispatch, the distance from actor to target, and a few more. Until this
record, the kernel pushed each of them into the evaluation context as an
ordinary integer field with a reserved id such as
`core/dispatch_arg_quantity`, and authors read it with
`actor.stat('core/dispatch_arg_quantity')`. Only `world.tick` had a term
of its own, and the parser turned it into the field id `core/tick`.

This has three costs:

- The server keeps the fact names as string constants, so it ships
  content ids ([ADR-0174](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0174-world-server-ships-no-content.md) wants zero).
- An authored `object_state` row with the same id could shadow a kernel
  value. The server avoided this only by the order in which it pushed
  facts.
- The validator kept its own list of reserved ids, which had already
  drifted (`core/is_exposed` was listed but the kernel never computes it).

The owner decided on 2026-12-03 (ADR-0174 D-3.1) that each such value is
read through a DSL term of its own, as `world.tick` already is, and that
between the DSL and the kernel these facts are a closed type, not string
ids.

## Decision

### D-1: The kernel facts are a closed type

`spellkave_dsl::KernelFact` is a closed enum. Each variant is one term,
read on one subject:

| Term | Subject | Value |
| --- | --- | --- |
| `world.tick` | world | the current world tick |
| `actor.dispatch_arg_quantity` | actor | the `quantity` argument of the dispatching action |
| `actor.resolution_roll_modifier` | actor | composed roll modifier of the resolution: `1` advantage, `-1` disadvantage, `0` neither |
| `target.distance_to_actor_mm` | target | straight-line distance from actor to target, in millimetres |
| `actor.distance_to_departed_mm` | actor | distance from a reacting actor to the node a mover leaves, in millimetres |
| `actor.distance_to_destination_mm` | actor | distance from a reacting actor to the node a mover enters, in millimetres |
| `target.entity_id` | target | entity id of the condition holder a hook runs for |
| `target.session_id` | target | session of the condition holder a hook runs for |

The term names are the old ids without the `core/` prefix, so a migration
is a mechanical rewrite. Adding a term is a K-5 event (ADR-0011 Appendix A)
and needs a record here.

### D-2: A term parses to its own operator

`<subject>.<term>` parses to `Op::ReadKernelFact(ReadKernelFact { fact })`
with type `Int`. The variant is the last one of `Op`, so stored trees keep
their variant order. A term on another subject (`actor.entity_id`) is
refused with `MF-DSL-KERNEL-FACT-SUBJECT`. A field read on a binding
subject (`bindings.<name>.entity_id`) is not a term and keeps its meaning.

### D-3: The context carries the facts by type

`EvaluationContext::kernel_facts` holds `KernelFactValue { fact, value }`
entries. The caller sets them with `EvaluationContext::set_kernel_fact`,
which replaces an earlier value. `Op::ReadKernelFact` reads only this list;
an authored integer field can never answer it, so the shadowing problem is
gone by construction.

A fact the caller did not set is missing, not zero (ADR-0035 D-4): the read
fails with `EvaluationError::UnknownField`, with the fact's subject and its
term as the field id. Callers that map this error keep their behaviour.

### D-4: The old spelling is refused

`<subject>.stat('core/<term>')` and `<subject>.effective('core/<term>')`
for a term of D-1 do not parse. The diagnostic `MF-DSL-KERNEL-FACT-SPELLING`
names the term that replaces the spelling. The owner wants no string ids,
and a refusal finds every authored use at validation time, where a silent
fallback would turn a read into a missing field at run time.

### D-5: Tools follow the type

- The validator no longer keeps a list of reserved field ids. A kernel fact
  never reaches the catalog check for `stat` reads.
- Locality, target-subject and actor-only checks classify a term by its
  fixed subject, as they classified the field read it replaces.
- Turn eligibility refuses a term: its context never computes one.
- The author rule bench takes kernel facts under the key `kernel`, keyed by
  term: `{ "kernel": { "world.tick": 100 } }`.

## Consequences

### Positive

- The server pushes typed values and keeps no fact name as a string.
- An authored field cannot shadow a kernel value.
- One list of kernel facts exists, in this crate; the validator cannot
  drift from it.

### Negative

- `WORLD_TICK_FIELD_ID` is removed from the public API. A consumer that
  named it must use `KernelFact::Tick`.
- Authored content that uses `stat('core/<term>')` stops validating and
  must be rewritten to the term. The rewrite is mechanical.
- Expression trees stored before this change keep the old field reads. A
  world must re-apply its bundles so the trees are parsed again.

### Known Gaps

- The retired spelling is recognised by the `core/` prefix plus a term
  name. That is the only place the prefix remains in this crate's
  language code; it can go when no content uses the old spelling.

## Alternatives Considered

### Alternative A: Rename the prefix

Keep string fact ids and move them to a reserved kernel prefix. Rejected
by the owner: it keeps fact names as strings in the server, and the
shadowing problem stays.

### Alternative B: One generic operator with a string name

`kernel('dispatch_arg_quantity')`. Rejected: the name stays a string the
parser does not check against a type, and it reads differently from
`world.tick`, which authors already know.

### Alternative C: Accept the old spelling as an alias

Parse `stat('core/<term>')` to the new operator. Rejected: it keeps the
string ids alive in content and hides where they are used.

## References

- [ADR-0174](https://github.com/b4mad-technologies/sk-server/blob/main/adr/0174-world-server-ships-no-content.md) D-3.1 (sk-server): the owner decision this record implements.
- [ADR-0131](0131-dsl-crate-is-the-language-definition.md): this crate is the language definition.
- ADR-0011 Appendix A (sk-server): a new DSL operator is a K-5 event.
- ADR-0035 D-4 (sk-server): a missing fact is not zero.
- ADR-0045 and ADR-0155 D-8 (sk-server): the records that introduced
  `core/resolution_roll_modifier` and `core/dispatch_arg_quantity`.

## Postscript — 2026-12-05 — Target placement

The server derives one placement for a classified target. The DSL exposes three
Bool predicates over that value. Every entity target is grounded by its
target kind, including self and entities selected by binding extent. For an
item target, `target.grounded` tests the item's own ground location.
`target.owned` includes the actor's carried and equipped items.
`target.contained` tests loose carriage directly inside a grounded non-body
container. The target kind and existing relations supply these facts. Authors decide which placement affords an action.

The K-5 addition is one leaf, `Op::ReadTargetPlacement(TargetPlacement)`,
appended after `ReadKernelFact`. Under ADR-0011 Appendix A §17.3,
`ReadKernelFact` returns only Int (D-2), while `ReadBool` and `HasNiche`
require the string IDs that ADR-0174 D-3.1 forbids. The operand and the
evaluation context share the closed Rust enum `TargetPlacement::{Grounded, Owned, Contained}`.
Evaluation compares the operand with the caller's classification. A missing
classification raises `UnknownField` under D-3. The author rule bench accepts,
for example, `{"target_placement":"contained"}`.

For each term, replace `target.has_niche('core/<term>')` and
`target.state('core/<term>')` with `target.<term>`. Replace the former actor
capability projection `actor.has_capability('core/owned')` with `target.owned`.
The parser reports `MF-DSL-KERNEL-FACT-SPELLING` and the replacement for
each retired spelling.
Reapply migrated manifests so stored predicates acquire the typed leaf.
A bundle that exposes placement to clients declares its own niche ID and
uses a placement predicate in the niche definition.
