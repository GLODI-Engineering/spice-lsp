# AGENTS.md — spice-lsp

Agent guidance for this repo. Skills in `.claude/skills/` read this file
first; read it yourself before touching code.

## Authority order

1. **Mechanical gates**: `scripts/gates.sh`, which CI runs. If a gate fails, fix the cause;
   never bypass.
2. **This file**: what cannot be mechanized.
3. **[`.agents/skills/`](.agents/skills/README.md)**: documentation, and every deletion or rename, follows [`write-documentation`](.agents/skills/write-documentation/SKILL.md); every gate, check and copied file follows [`write-a-gate`](.agents/skills/write-a-gate/SKILL.md). Both are copies of gsim-core's, checked by `check-skill-copies.sh`. Change them there first.
4. **`CONTRIBUTING.md`**: the same workflow, written for a human contributor.

## What this is

A dialect-agnostic SPICE netlist parser/analysis core (Rust), consumed two
ways:
1. **Primary target** — linked directly as a Cargo dependency. `general-mna`
   turns the parse result into modified-nodal-analysis matrices, and
   `general-simulator`'s `dae-runtime` and `general-simulator-cli` depend on
   this crate as well. Native function calls, no protocol.
2. **Secondary target** — later wrapped with `tower-lsp` as a standalone
   binary speaking real LSP over stdio, for editors that cannot link a Rust
   library. Same core, thin adapter.

The Tauri desktop application this section used to name as the primary target
no longer exists, and `general-simulator` has no `apps/desktop/src-tauri`.

See `docs/GRAMMAR.md` for the netlist grammar reference (ngspice/Xyce, common
vs. dialect-specific) — that document is the closest thing this project has
to a spec, and epics under `area: core` should point to its sections.

## Layout

```
servers/core/     package `general-spice-core` (library `general_spice_core`), the one crate
                  and the workspace's only member; there is no server binary yet
docs/GRAMMAR.md   netlist grammar reference — the closest thing to a spec
docs/progress.core.yaml  epic plan and build log for servers/core
docs/journal/     dated session records, see docs/journal/README.md
docs/gotchas/     institutional-memory bug records, see /record-gotcha
scripts/          gates.sh (the gate) and the repository checks it runs
.agents/skills/   shared skills copied from gsim-core (see Authority order)
.claude/skills/   the epic workflow's skills (see Skills below)
```

## Architecture invariant

Per `docs/GRAMMAR.md` §9.2 (adopted decision): model the grammar as a common
core plus per-dialect overlay tables (device letters, operators, built-in
functions) — never as two independent grammars, and never as one grammar
with dialect checks scattered through the logic. New device/statement/
operator support belongs in a dialect overlay table, not as an `if dialect
== ...` branch inside shared parsing logic.

## Commit cadence

Commit after every epic is implemented and all gates pass —
one commit per epic, not one commit at the end of a long session.
An epic is done when its `implementation.acceptance` items are met,
**all tests (including the epic's own `tests.acceptance` list) pass**,
and `./scripts/gates.sh` is green (see Gates below: it also denies doc
warnings and runs the repository checks). Never commit an epic that hasn't
been tested.

## Development cycle

The gates below say how code is written. This says how the work is recorded, which matters for
the same reason: someone reads it later, and what they can reconstruct is what was written down.

1. **A large instruction becomes a milestone**, named for the outcome rather than the task
   ("Rules and diagnostics", not "implement the rules spec").
2. **One issue per deliverable phase or decision**, each stating the problem rather than the
   patch. The instruction as a whole — its reasoning, what it leaves open — is an issue in that
   milestone too, and the rest reference it with `Part of #N`.
3. **A branch and a pull request per issue**, the description ending `Closes #N`, assigned to the
   milestone. Nothing lands on the default branch directly.
4. **The merge closes the issue.** Closing it by hand loses the link between the issue and the
   commit that answered it, which is the whole point of the exercise.
5. **Anything found but not done becomes its own issue**, not a sentence in a pull request body.
   A merged pull request's prose is invisible; an open issue is not. A deliberate omission with
   a reason is worth more than a half-finished corner of a change.
6. **Gates run before pushing**, never after. A red branch spends someone's CI and tells the
   reader the author did not look.

Finish a repository's open pull request before starting new work in it, so review has one thing
to hold at a time.

## Gates (run before every commit — see `/commit`)

Rust (`servers/core`, and any future `servers/*` Rust crate):
```bash
./scripts/gates.sh   # rustfmt --check, clippy, test, doc, and the repository checks
```

CI runs that same file, and `scripts/check-documented-gate-is-ci.sh` fails if a document or CI
spells the gate any other way (gsim-core#170, rule 6). A new `servers/*` crate is added to its
`cargo fmt -p` list, or `scripts/check-gate-scope.sh` fails.

There is no JavaScript or TypeScript in this repository, and no toolchain for it: the
`package.json`/`pnpm`/`biome` set-up was removed once it became clear it was linting a tree with
zero `.ts` files. An editor client, if one is ever written here, brings its own toolchain and its
own gates in the same change.

### The published diagnostic catalogue

`docs/contract/codes.json` lists every code this crate raises, with its severity, its stage and
the summary from the variant's own doc comment. It is **generated** -- by
`servers/core/tests/codes_json_is_generated_38.rs`, from the `Code` enum in
`servers/core/src/diagnostic.rs` -- and `./scripts/gates.sh` fails when the file and the enum
disagree. After adding, removing or respelling a code, or editing a variant's doc comment:

```bash
SPICE_LSP_REGENERATE_CODES=1 cargo test -p general-spice-core --test codes_json_is_generated_38
```

Then commit the regenerated file with the change. Do not edit it by hand (`write-a-gate` rule 1),
and do not restate a code or a message in a document: point at the catalogue, which cannot go
stale. Its `schema_version` follows `gsim-core`'s rule -- a code added leaves it unchanged, a code
removed or respelled bumps it.

Never use `--no-verify`. Fix the root cause of a failing hook or gate.

## Commit convention

Conventional commits, enforced by the `commit-msg` pre-commit hook:
`feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert(scope): ...`.
Scope should match the epic's `area:` field (e.g. `core`, `lexer`, `parser`).

## Two-agent-track convention (progress files)

Epics in `progress.*.yaml` split into an `implementation` track
(coder-agent, via `/implement-epic`) and a `tests` track (tester-agent, via
`/test-and-progress`). See `.claude/skills/write-progress/SKILL.md` for the
full format.

## Skills

- `/write-progress` — author or extend a `progress.*.yaml` epic plan
- `/implement-epic` — coder-agent: implement one epic
- `/test-and-progress` — tester-agent: write or run an epic's tests
- `/fix-blocked` — coder-agent: resolve a `blocked` epic
- `/record-gotcha` — capture an off-epic bug for future agents
- `/commit` — gate-checked commit workflow

These were adapted from the `general-simulator` project's skill set, trimmed
to what applies to a single Rust library crate. Each runs its gate through
`./scripts/gates.sh` rather than spelling cargo commands, and
`scripts/check-documented-gate-is-ci.sh` reads them to keep it that way.
