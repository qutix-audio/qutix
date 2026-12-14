#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Checks that the documentation exists in both Spanish and English:
# - every file under docs/es/ has a counterpart with the same path under docs/en/, and vice versa;
# - README and CONTRIBUTING exist in both languages;
# - every document links to its other-language version.

set -euo pipefail
cd "$(dirname "$0")/.."

status=0
fail() {
    echo "error: $*" >&2
    status=1
}

list_docs() {
    (cd "docs/$1" && find . -type f -name '*.md' | sort)
}

while read -r doc; do
    [ -n "$doc" ] && fail "docs/es/${doc#./} has no English version at docs/en/${doc#./}"
done < <(comm -23 <(list_docs es) <(list_docs en))

while read -r doc; do
    [ -n "$doc" ] && fail "docs/en/${doc#./} has no Spanish version at docs/es/${doc#./}"
done < <(comm -13 <(list_docs es) <(list_docs en))

for base in README CONTRIBUTING; do
    [ -f "$base.md" ] || fail "$base.md (English) is missing"
    [ -f "$base.es.md" ] || fail "$base.es.md (Spanish) is missing"
done

while read -r file; do
    grep -q '\[Español\](' "$file" || fail "$file has no link to its Spanish version"
done < <(find docs/en -type f -name '*.md'; echo README.md; echo CONTRIBUTING.md)

while read -r file; do
    grep -q '\[English\](' "$file" || fail "$file has no link to its English version"
done < <(find docs/es -type f -name '*.md'; echo README.es.md; echo CONTRIBUTING.es.md)

if [ "$status" -eq 0 ]; then
    echo "Documentation is complete in Spanish and English."
fi
exit "$status"
