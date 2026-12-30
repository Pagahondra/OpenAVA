#!/usr/bin/env bash
# Keeps private data out of the repository: client documents, databases, addresses, bank details.
#
#   scripts/check-private-data.sh staged              files about to be committed
#   scripts/check-private-data.sh commits <rev>...    every file version and message in these commits
#
# Every commit is checked, not just the result: a file that is added and deleted again stays in the history.
# Findings name the file and the rule, never the value, because CI logs are public.
#
# - Only known text file types pass. Anything else (PDF, GAEB, spreadsheets, images, fonts, databases) has to be
#   listed with its blob hash in .github/allowed-files.txt.
# - Names of clients and projects belong in a private list outside the repository, one per line:
#   ~/.config/openava/private-terms.txt (or $OPENAVA_PRIVATE_TERMS). CI does not have it, the local hooks do.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

max_bytes=307200
allowed_files=.github/allowed-files.txt
terms_file="${OPENAVA_PRIVATE_TERMS:-${XDG_CONFIG_HOME:-$HOME/.config}/openava/private-terms.txt}"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Separators count as the same character, so "Muster Bau" also finds muster_bau and Muster-Bau.
plain() { tr '_\t-' '   ' | tr -s ' '; }

terms="$work/terms"
if [ -f "$terms_file" ]; then
    sed -E 's/\r$//; s/^[[:space:]]+//; s/[[:space:]]+$//; /^#/d; /^$/d' "$terms_file" | plain > "$terms"
else
    : > "$terms"
fi

failed=0
report() {
    printf 'BLOCKED  %s\n         %s\n' "$1" "$2" >&2
    failed=1
}

# Never pipe into "grep -q": it stops at the first hit, which cuts off the program before it, and
# with pipefail that looks like "nothing found". Hence the files in between.
has_term() {
    [ -s "$terms" ] || return 1
    local status=0
    plain < "$1" > "$work/plain"
    grep -qaiF -f "$terms" "$work/plain" || status=$?
    [ "$status" -ne 1 ]
}

# Whether file $2 contains matches of pattern $3, apart from those that match $4.
# $1 is "exact", or "any-case" to ignore upper and lower case.
has_other() {
    local flags=E status=0
    [ "$1" = exact ] || flags=Ei
    grep "-ao$flags" -e "$3" "$2" > "$work/matches" || status=$?
    # 1 is "no match". Anything else is a failure, and then better block than let something through.
    [ "$status" -le 1 ] || return 0
    grep "-qv$flags" -e "$4" "$work/matches"
}

known_text_type() {
    case "${1##*/}" in
        *.rs | *.toml | *.md | *.sql | *.sh | *.yml | *.po | Cargo.lock) return 0 ;;
        .gitignore | .gitattributes | LICENSE-APACHE | LICENSE-MIT) return 0 ;;
    esac
    case "$1" in
        .githooks/* | .github/allowed-files.txt | .github/rulesets/*.json) return 0 ;;
    esac
    return 1
}

check_blob() { # mode blob path where
    local mode=$1 blob=$2 path=$3 label="$3 ($4)" file="$work/blob"

    printf '%s\n' "$path" > "$work/path"
    if has_term "$work/path"; then
        report "a file name in $4" "contains an entry of your private list"
        return
    fi
    if [ "$mode" = 120000 ] || [ "$mode" = 160000 ]; then
        report "$label" "symbolic links and submodules are not allowed"
        return
    fi
    if [ -f "$allowed_files" ] && grep -qxF -- "$blob  $path" "$allowed_files"; then
        return
    fi
    if ! known_text_type "$path"; then
        report "$label" "file type is not on the list of allowed types"
        return
    fi
    git cat-file blob "$blob" > "$file"
    if [ "$(wc -c < "$file")" -gt "$max_bytes" ]; then
        report "$label" "larger than $max_bytes bytes"
    fi
    if [ "$(tr -d '\000' < "$file" | wc -c)" -ne "$(wc -c < "$file")" ]; then
        report "$label" "binary content"
        return
    fi
    if has_other any-case "$file" '[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}' \
        '@(example\.(com|org|net)|users\.noreply\.github\.com)$|^(noreply@anthropic\.com|git@github\.com)$'; then
        report "$label" "e-mail address (use example.com in examples)"
    fi
    # DE89 3704 0044 0532 0130 00 is the published specimen number.
    tr -d ' ' < "$file" > "$work/joined"
    if has_other exact "$work/joined" 'DE[0-9]{20}' '^DE89370400440532013000$'; then
        report "$label" "IBAN"
    fi
    if has_other exact "$file" '(/home/|/Users/|[A-Za-z]:\\+Users\\+)[A-Za-z0-9._-]+' '(/|\\)(user|runner|name)$'; then
        report "$label" "path of a personal home directory"
    fi
    if has_term "$file"; then
        report "$label" "contains an entry of your private list"
    fi
}

check_raw() { # reads git's raw -z format; $1 says where the files come from
    local meta path mode blob
    while IFS= read -r -d '' meta && IFS= read -r -d '' path; do
        read -r _ mode _ blob _ <<< "$meta"
        check_blob "$mode" "$blob" "$path" "$1"
    done
}

case "${1:-}" in
    staged)
        # --no-renames: a rename is checked like a new file.
        git diff --cached --raw -z --no-abbrev --no-renames --diff-filter=AMT > "$work/raw"
        check_raw staged < "$work/raw"
        ;;
    commits)
        shift
        git rev-list "$@" > "$work/commits"
        while read -r commit; do
            git diff-tree -r -m --root --raw -z --no-abbrev --no-renames --no-commit-id --diff-filter=AMT "$commit" > "$work/raw"
            check_raw "commit ${commit:0:9}" < "$work/raw"
            git show -s --format=%B "$commit" > "$work/message"
            if has_term "$work/message"; then
                report "message of commit ${commit:0:9}" "contains an entry of your private list"
            fi
        done < "$work/commits"
        ;;
    *)
        echo "usage: $0 staged | commits <rev>..." >&2
        exit 2
        ;;
esac

if [ "$failed" -ne 0 ]; then
    echo >&2
    echo "Private data check failed. Nothing was committed or pushed. See docs/REPOSITORY.md." >&2
    exit 1
fi
