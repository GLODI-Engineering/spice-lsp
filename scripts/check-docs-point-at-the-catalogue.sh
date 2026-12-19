#!/usr/bin/env bash
# The documents point at the generated diagnostic catalogue and restate nothing from it
# (spice-lsp#39).
#
# The 2026-12-11 audit found the documents naming three of this crate's diagnostic types while
# several of its messages appeared in no document at all -- node 0 in a `.subckt` node list, an
# undefined parameter, an unterminated `.lib` section. Listing them by hand is what #24 warns
# against and `write-a-gate` rule 1 forbids, so the fix was structural rather than editorial:
# docs/contract/codes.json is generated from the enum (#38) and the documents link it.
#
# This check is what keeps that true. A document that spells a code, or repeats a code's summary
# sentence, has made a second copy of the catalogue -- and a copy is what goes stale.
#
# Read: README.md, CONTRIBUTING.md, AGENTS.md and docs/**.md, except
#   - docs/contract/**            the catalogue itself;
#   - docs/journal/**             a journal records what was done, codes and all, and is history
#                                 rather than reference -- rewriting it to satisfy a gate would be
#                                 falsifying it;
#   - docs/gotchas/_TEMPLATE.md   a template has no content to be wrong.
# Refused:
#   - any code's spelling from the catalogue, in a document in scope;
#   - any code's summary sentence, likewise;
#   - a README that does not name docs/contract/codes.json.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

hint() { printf '  hint: %s\n' "$1"; }

catalogue="docs/contract/codes.json"
if [ ! -f "$catalogue" ]; then
  echo "✗ $catalogue does not exist, and the documents are told to point at it"
  hint "generate it: SPICE_LSP_REGENERATE_CODES=1 cargo test -p general-spice-core --test codes_json_is_generated_38"
  exit 1
fi

# The codes and their summaries, one per line, tab-separated. python3 rather than a grep over the
# file's shape: the shape is this repository's own generator's, and a check that reads it by eye
# would pass on a file that is no longer JSON.
mapfile -t entries < <(python3 - "$catalogue" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as handle:
    codes = json.load(handle)["codes"]
for code, body in sorted(codes.items()):
    print(f"{code}\t{body['summary']}")
PY
)

if [ "${#entries[@]}" -eq 0 ]; then
  echo "✗ $catalogue declares no codes, so this check compared nothing"
  hint "a catalogue with no codes is a generator that failed, not a clean repository"
  exit 1
fi

# Tracked documents in scope, so an untracked scratch file cannot fail the build and a document
# that exists only in someone's working tree cannot pass it (rule 3).
mapfile -t documents < <(
  git ls-files 'README.md' 'CONTRIBUTING.md' 'AGENTS.md' 'docs/**/*.md' 'docs/*.md' \
    | grep -v '^docs/contract/' \
    | grep -v '^docs/journal/' \
    | grep -v '^docs/gotchas/_TEMPLATE\.md$' \
    | sort -u
)

if [ "${#documents[@]}" -eq 0 ]; then
  echo "✗ no tracked documents matched, so this check read nothing"
  hint "the paths in this script no longer describe the repository"
  exit 1
fi

fail=0
checked=0
for document in "${documents[@]}"; do
  [ -f "$document" ] || continue
  checked=$((checked + 1))
  for entry in "${entries[@]}"; do
    code="${entry%%$'\t'*}"
    summary="${entry#*$'\t'}"
    if grep -qF -- "$code" "$document"; then
      line=$(grep -nF -- "$code" "$document" | head -1 | cut -d: -f1)
      echo "✗ $document:$line spells the code '$code'"
      hint "point at $catalogue instead; it is generated and cannot go stale"
      fail=1
    fi
    if grep -qF -- "$summary" "$document"; then
      line=$(grep -nF -- "$summary" "$document" | head -1 | cut -d: -f1)
      echo "✗ $document:$line repeats '$code''s summary word for word"
      hint "point at $catalogue instead; it is generated and cannot go stale"
      fail=1
    fi
  done
done

if ! grep -qF -- "$catalogue" README.md; then
  echo "✗ README.md does not name $catalogue"
  hint "a reader asking what this crate reports has nowhere to be sent"
  fail=1
fi

if [ "$fail" -eq 0 ]; then
  echo "✓ $checked documents point at the catalogue and restate none of its ${#entries[@]} codes"
fi
exit "$fail"
