# Decision records

Architecture decisions about the subject of this repository. Source
comments cite them as `ADR-nnnn`.

The records were written in the Spellkave monorepo and kept in sk-server
after the repository split. They moved here on 2026-11-29, because each
decision belongs to the repository whose code it governs. A record keeps
its number and its file name. The numbers are shared by all Spellkave
repositories, so a number missing from this list is a record of another
repository; most are in sk-server, which is private.

A record states why a decision was made and what was true on its date. It
is not updated when the code changes. Paths in a record name the monorepo
layout of its date. A link to sk-server or to the frozen monorepo needs
access to that repository.

| ADR | Title | Status |
| --- | --- | --- |
| [0024](0024-multi-runtime-validator-contract.md) | Multi-Runtime Validator Contract | Active |
| [0087](0087-authoring-ops-rust-crate-strangler-migration.md) | Authoring Ops Move to Rust via Incremental Strangler — `spellkave-authoring` Crate | Active |
| [0131](0131-dsl-crate-is-the-language-definition.md) | `crates/spellkave-dsl` is the single DSL definition | Proposed |
| [0175](0175-dsl-terms-for-kernel-computed-facts.md) | DSL terms for kernel-computed facts | Proposed |
