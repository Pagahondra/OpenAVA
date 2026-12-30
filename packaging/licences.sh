#!/usr/bin/env bash
# Prints the licences of all crates in the program, fonts included. Needs jq.
set -euo pipefail
cd "$(dirname "$0")/.."

used=$(cargo tree --locked -p openava-gui -e normal --prefix none -f '{p}' | sed -E 's/^([^ ]+) v([^ ]+).*/\1 \2/' | sort -u)
cargo metadata --locked --format-version 1 |
    jq -r '.packages[] | select(.source) | [.name, .version, .license // "see below", .repository // "", .manifest_path] | join("|")' |
    tr -d '\r' | tr '\134' / | sort |
    while IFS='|' read -r name version licence repository manifest; do
        grep -qxF "$name $version" <<< "$used" || continue
        printf '%s\n%s %s\n%s\n%s\n\n' "$(printf '=%.0s' {1..80})" "$name" "$version" "$licence" "$repository"
        find "$(dirname "$manifest")" -maxdepth 3 -type f \
            \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'notice*' -o -iname 'copyright*' -o -path '*/fonts/*.txt' \) \
            ! -name '*.rs' | sort | while read -r file; do
            tr -d '\r' < "$file"
            echo
        done
    done
