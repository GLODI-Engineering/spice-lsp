#!/usr/bin/env bash
# Watches check-licences.sh fail (gsim-core#170, "For every new check", step 1; spice-lsp#13).
#
# Each case copies the tracked files into a throwaway directory, breaks one thing there, runs the
# copy's check-licences.sh and expects it to exit non-zero with a message naming what broke. The
# repository itself is never touched. The cases are the ways a crate has shipped, or could ship,
# without its licence:
#   - the member's own LICENSE is deleted (cargo never looks above a crate directory);
#   - the member's LICENSE is there but `exclude` keeps it out of the packaged file list, which
#     only `cargo package --list` can see;
#   - a second member is added to the workspace without a LICENSE, as servers/lsp will be, which
#     fails only because the members come from `cargo metadata` and not from a hand-kept list.
# The unbroken copy must pass, so a check that fails on everything cannot pass this test either.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

hint() { printf '  hint: %s\n' "$1"; }

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

fresh_copy() {
  local dest="$scratch/$1"
  mkdir -p "$dest"
  git ls-files -z | tar --null -T - -cf - | tar -xf - -C "$dest"
  printf '%s' "$dest"
}

fail=0
ran=0

# expect <case> <dir> <0|1> <text the output must contain, for a failing case>
expect() {
  local case="$1" dir="$2" want="$3" text="${4:-}" out status=0
  ran=$((ran + 1))
  out=$(CARGO_TARGET_DIR="$scratch/target" "$dir/scripts/check-licences.sh" 2>&1) || status=$?
  if [ "$want" = 0 ] && [ "$status" -eq 0 ]; then
    echo "  ✓ $case: passes"
  elif [ "$want" = 1 ] && [ "$status" -ne 0 ] && printf '%s' "$out" | grep -qF -- "$text"; then
    echo "  ✓ $case: fails, saying \"$text\""
  else
    echo "  ✗ $case: exit $status, expected $([ "$want" = 0 ] && echo 0 || echo "non-zero naming \"$text\""). Its output:"
    printf '%s\n' "$out" | sed 's/^/      /'
    fail=1
  fi
}

echo "check-licences.sh, broken on purpose:"

d=$(fresh_copy unbroken)
expect "unbroken copy" "$d" 0

d=$(fresh_copy no-licence-file)
rm "$d/servers/core/LICENSE"
expect "servers/core/LICENSE deleted" "$d" 1 \
  "general-spice-core has no LICENSE"

d=$(fresh_copy excluded)
sed -i 's|^exclude = \[|exclude = ["LICENSE", |' "$d/servers/core/Cargo.toml"
grep -q '"LICENSE"' "$d/servers/core/Cargo.toml" || {
  echo "  ✗ could not add LICENSE to servers/core's exclude list; the manifest changed shape"
  fail=1
}
expect "LICENSE excluded from the package" "$d" 1 \
  "cargo package --list for general-spice-core does not include LICENSE"

d=$(fresh_copy new-member)
mkdir -p "$d/servers/lsp/src"
cat >"$d/servers/lsp/Cargo.toml" <<'TOML'
[package]
name = "self-test-new-member"
version = "0.0.0"
edition.workspace = true
license.workspace = true
description = "A member added by test-check-licences.sh, with no LICENSE of its own."
TOML
echo '//! Self-test member.' >"$d/servers/lsp/src/lib.rs"
sed -i 's|^members = \["servers/core"\]|members = ["servers/core", "servers/lsp"]|' "$d/Cargo.toml"
grep -q 'servers/lsp' "$d/Cargo.toml" || {
  echo "  ✗ could not add servers/lsp to the workspace members; the root Cargo.toml changed shape"
  fail=1
}
expect "new member without a LICENSE" "$d" 1 \
  "self-test-new-member has no LICENSE"

if [ "$ran" -eq 0 ]; then
  echo "✗ no case ran"
  fail=1
fi
if [ "$fail" -ne 0 ]; then
  hint "check-licences.sh stopped catching a crate that ships without its licence; fix the check, not this test"
  exit 1
fi
echo "check-licences.sh caught every break ($ran cases)."
