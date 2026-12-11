#!/usr/bin/env bash
# Every crate declares the workspace's licence, and its packaged file list ships the text
# (gsim-core#170, rule 4; spice-lsp#19). Modelled on gsim-core's check of the same name.
#
# Cargo never looks above a crate directory, so a LICENSE at the repository root reaches GitHub
# and never a published tarball; fourteen of seventeen crates in this project shipped with no
# licence that way until someone checked. general-spice-core is `publish = true`. So this checks
# the things that must agree: what the workspace declares, what LICENSE says, what each member's
# own LICENSE says, and what `cargo package --list` would actually put in the tarball. The members
# come from `cargo metadata`, never a list kept here, so a crate added later is checked the day it
# is added (spice-lsp#13). `test-check-licences.sh` breaks each of these in a throwaway copy and
# watches this script fail.
set -euo pipefail

cd "$(dirname "$0")/.."

readonly EXPECTED="AGPL-3.0-or-later"
readonly HEADER="GNU AFFERO GENERAL PUBLIC LICENSE"

fail=0
note() { printf '  %s\n' "$1"; fail=1; }
hint() { printf '  hint: %s\n' "$1"; }

echo "Licences:"

declared=$(sed -n 's/^license *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
if [ "$declared" = "$EXPECTED" ]; then
  echo "  ✓ workspace declares $EXPECTED"
else
  note "✗ workspace declares '${declared:-nothing}', expected '$EXPECTED'"
fi

if head -2 LICENSE | grep -q "$HEADER"; then
  echo "  ✓ LICENSE is the $HEADER text"
else
  note "✗ LICENSE does not begin with the $HEADER text"
fi

# One line per member: "<name>\t<manifest dir>\t<publishable>".
members=$(cargo metadata --no-deps --format-version 1 --offline | python3 -c '
import json, os, sys
for p in json.load(sys.stdin)["packages"]:
    publish = p.get("publish") is None or bool(p.get("publish"))
    print(p["name"], os.path.dirname(p["manifest_path"]), int(publish), p.get("license") or "", sep="\t")
')
[ -n "$members" ] || note "✗ cargo metadata listed no workspace member"

while IFS=$'\t' read -r name dir publish own; do
  [ -n "$name" ] || continue
  if [ "$own" != "$EXPECTED" ]; then
    note "✗ $name declares '${own:-nothing}', expected '$EXPECTED'"
  fi
  if [ ! -f "$dir/LICENSE" ] || ! head -2 "$dir/LICENSE" | grep -q "$HEADER"; then
    note "✗ $name has no LICENSE with the $HEADER text in its own directory, so its tarball carries none"
    continue
  fi
  if ! cmp -s LICENSE "$dir/LICENSE"; then
    note "✗ $name's LICENSE differs from the root LICENSE"
    continue
  fi
  if [ "$publish" = 1 ]; then
    # --allow-dirty so the check reads a working tree with uncommitted changes, as before a commit.
    # Cargo's own error is printed, not discarded: a manifest cargo cannot read is a different
    # failure from a list without LICENSE, and the message should say which one happened.
    if ! listed=$(cargo package --list --allow-dirty --offline -p "$name" 2>&1); then
      note "✗ cargo package --list failed for $name:"
      printf '%s\n' "$listed" | sed 's/^/      /'
    elif printf '%s\n' "$listed" | grep -qx 'LICENSE'; then
      echo "  ✓ $name packages LICENSE, the same text as the root"
    else
      note "✗ cargo package --list for $name does not include LICENSE"
    fi
  else
    echo "  ✓ $name carries the same LICENSE (publish = false, so no tarball to check)"
  fi
done <<<"$members"

if [ "$fail" -ne 0 ]; then
  hint "each crate keeps a copy of the root LICENSE in its own directory, and inherits license.workspace; fix those, never this check"
  exit 1
fi
echo "All licences agree."
