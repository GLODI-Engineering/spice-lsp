#!/usr/bin/env bash
# The gate. What AGENTS.md, README.md and CONTRIBUTING.md tell you to run before pushing, and what
# CI's "Rust (fmt, clippy, test, doc)" job runs -- the same file, so the documented gate and the
# green check cannot be two things with one name (gsim-core#170, rule 6; spice-lsp#19).
#
# Every cargo invocation names its scope (rule 5). `cargo fmt --all` hands rustfmt every crate
# reachable through a path dependency, not only this workspace's members, and the documents used
# to give it without `--check`, so it rewrote whatever it reached. Naming the packages keeps the
# check to this repository. `check-gate-scope.sh` rejects the unscoped forms, and fails if the
# `-p` list here stops matching the workspace's members.
#
# What does not run here, and why:
#   - check-skill-copies.sh (`shared-files-match-gsim-core` in ci.yml): it fetches gsim-core's
#     files over the network;
#   - the pre-commit hooks (file hygiene, the gotchas index, the commit-message check): they run
#     on commit, through `pre-commit`, which CI does not install.
set -euo pipefail

cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$*"; }

step "rustfmt"
cargo fmt -p general-spice-core -- --check

step "clippy"
cargo clippy --workspace --all-targets -- -D warnings

step "test"
cargo test --workspace

# Denied, not printed: `#![warn(missing_docs)]` is crate-wide, and a warning nobody reads is not a
# gate.
step "doc"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

step "repository checks"
./scripts/check-licences.sh
./scripts/test-check-licences.sh
./scripts/check-anchored-statements.sh
./scripts/check-advertised-gates-tracked.sh
./scripts/check-gate-scope.sh
./scripts/check-documented-gate-is-ci.sh
./scripts/check-docs-point-at-the-catalogue.sh

printf '\nAll gates passed.\n'
