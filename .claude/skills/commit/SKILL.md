---
name: commit
description: Gate-checked commit workflow — runs scripts/gates.sh (the same file CI runs) before staging any files, then creates a conventional-commit message from the diff.
---

# `/commit` — Lint, test, then commit

Use this skill whenever you are about to commit changes — whether you are
the coder-agent, tester-agent, or any other agent role. No agent may attempt
a `git commit` without completing every step below first.

> **Non-negotiable.** This gate applies to every agent, every task, every
> branch. "It's a small change" is not an exception. If a step fails, fix
> the root cause before proceeding. Never use `--no-verify` or skip steps.

---

## Step 1 — Run the gate

```bash
./scripts/gates.sh
```

This is the one gate (`AGENTS.md`, "Gates"): rustfmt in check mode, clippy with warnings denied,
the full test suite (unit, conformance and doctests), `cargo doc` with warnings denied, and the
repository checks. CI runs the same file. Do not spell its commands yourself: the gate names each
cargo scope on purpose, and the header of `scripts/gates.sh` says what the unscoped formatter
form did to files outside this repository. If rustfmt fails, apply the formatting with the scoped
command `CONTRIBUTING.md` gives, then run the gate again.

There is no other language in this repository, so there is no separate type-check step.

---

## Step 2 — While iterating

A narrower test run is fine while you work (see `/test-and-progress`, "How to run tests"), but only
the full gate counts before a commit.

All tests must be green (or legitimately marked as an expected-failure with
a concrete reason) before continuing. If a test was passing before your
change and is now failing, fix it — do not silence it.

**Tester-agent scaffold carve-out:** When you are the tester-agent
committing new test files (Mode A of `/test-and-progress`), the
implementation may not exist yet. A test that is expected to fail until the
implementation lands should be marked accordingly with a concrete reason
(`#[ignore = "<epic-id> not yet implemented"]`). What is not acceptable: a
test that *errors* (compile failure, panic outside the assertion under
test) or that passes by coincidence against stub code. Fix errors before
committing; let intentional expected-failures through.

---

## Step 3 — Review the diff

```bash
git diff --staged   # if already staged
git diff            # unstaged changes
git status
```

Check for:
- accidentally included files (`.env`, large binaries, generated artifacts
  that should be gitignored)
- debug `println!`/`dbg!`, stray `TODO` comments introduced by you
- leftover merge-conflict markers

---

## Step 4 — Commit

Conventional-commit format, enforced by the `commit-msg` pre-commit hook:

```
<type>(<scope>): <short imperative description>

<optional body: one or two sentences on WHY, not WHAT>

Co-Authored-By: Claude Sonnet 5 <noreply@anthropic.com>
```

`type` ∈ `feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert`.
`scope` should match the epic's `area:` field when working from a progress
file (e.g. `core`, `lexer`, `parser`, `symbols`).

Example:
```
feat(core): CORE-01 comment stripping and continuation joining

Implements the dialect-parameterized line-preprocessing pass from
docs/GRAMMAR.md §1 (ngspice $/// EOL comments vs Xyce ; only, both share the
+-prefix continuation rule).

Co-Authored-By: Claude Sonnet 5 <noreply@anthropic.com>
```
