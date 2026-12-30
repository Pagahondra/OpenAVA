#!/usr/bin/env bash
# Tests the hooks and scripts/check-private-data.sh in a throwaway repository, with invented data.
# Forbidden values are written in two halves here, or the check would refuse this file.
set -euo pipefail
source=$(git rev-parse --show-toplevel)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git init -q --bare "$work/remote.git"
git init -q -b main "$work/repo"
cd "$work/repo"
mkdir .github scripts
cp -R "$source/.githooks" .
cp "$source/scripts/check-private-data.sh" scripts/ # not this file: it contains the names below
cp "$source/.github/allowed-files.txt" .github/
printf '# comment\n\n  Musterfrau Bau  \nLindenstraße 7\n' > "$work/terms"
export OPENAVA_PRIVATE_TERMS="$work/terms"
git config user.name test
git config user.email test@example.com
git config commit.gpgsign false
git config core.hooksPath .githooks
git remote add origin "$work/remote.git"
git switch -q -c start
git add -A
git commit -q -m start
git branch main
start=$(git rev-parse HEAD)

passed=0 failed=0
verdict() { # name expected actual
    if [ "$2" = "$3" ]; then
        passed=$((passed + 1))
    else
        failed=$((failed + 1))
        echo "FAILED  $1: expected $2, was $3"
    fi
}
commit() { # expected name
    local actual=accepted
    git commit -q -m test > /dev/null 2>&1 || actual=refused
    verdict "$2" "$1" "$actual"
    git reset -q --hard "$start"
    git clean -fdq
}
file() { # expected name path content
    printf '%b' "$4" > "$3"
    git add -f -- "$3"
    commit "$1" "$2"
}
push() { # expected name refspec
    local actual=accepted
    git push -q origin "$3" > /dev/null 2>&1 || actual=refused
    verdict "$2" "$1" "$actual"
}

# File types
file accepted "plain text" notes.md 'text\n'
file refused "GAEB" a.X83 'x'
file refused "PDF" offer.pdf 'x'
file refused "database" p.db 'x'
file refused "spreadsheet, spaces in the name" 'my list.xlsx' 'x'
file refused "no extension" OFFER 'x'
file refused "binary content in a text file" a.md 'ab\0cd'
file refused "oversized text" a.md "$(head -c 400000 /dev/zero | tr '\0' a)"
ln -s /etc/hostname link.md
git add link.md
commit refused "symbolic link"
echo x > logo.pdf
echo "$(git hash-object logo.pdf)  logo.pdf" >> .github/allowed-files.txt
git add -f .
commit accepted "file on the list"
echo x > logo.pdf
echo "$(git hash-object logo.pdf)  logo.pdf" >> .github/allowed-files.txt
echo changed > logo.pdf
git add -f .
commit refused "file on the list, but changed"

# Contents
file accepted "example address" a.md 'info@example.com'
file refused "e-mail address" a.md 'max@''firma-xy.de'
file refused "e-mail address beside an example" a.md 'info@example.com max@''firma-xy.de'
file refused "address that only starts like an example" a.md 'max@''example.com.firma.de'
file accepted "specimen IBAN" a.md 'DE89 3704 0044 0532 0130 00'
file refused "IBAN" a.md 'DE12 ''5001 0517 0648 4898 90'
file refused "home directory" a.md '/home/''erika/offers'

# The private list
file refused "name in another case" a.rs '// MUSTERFRAU bau GmbH'
file refused "name with a hyphen" a.md 'x Musterfrau-Bau y'
file refused "street with umlauts" a.md 'lindenstraße 7'
file refused "name as file name" musterfrau_bau.md 'x'
file accepted "part of a name" a.md 'Muster Bau'

# Findings in a long file. A search that stops at the first hit must not make the check blind
# (it did: the program feeding it was cut off, and that counted as "nothing found").
many() { seq 9000 | sed "s|.*|$1|"; }
file refused "many addresses" a.md "$(many 'max&@''firma-xy.de')"
file refused "many IBANs" a.md "$(seq 100000000 100008000 | sed 's|.*|DE12''50010517&0|; s|$|0|')"
file refused "many home directories" a.md "$(many '/home/''erika&/offers')"
file refused "name at the start of a long file" a.md "$(echo 'Musterfrau Bau'; many 'a long line of harmless text')"

# main and the history
git switch -q main
echo x > a.md
git add a.md
commit refused "commit on main"
git switch -q start
push accepted "first push of main into an empty repository" start:main
push accepted "branch" start
git switch -q -c direct
git commit -q --allow-empty -m direct
push refused "push to an existing main" direct:main

git switch -q -c deleted start
echo x > a.pdf
git add -f a.pdf
git commit -q --no-verify -m add
git rm -q a.pdf
git commit -q --no-verify -m delete
push refused "file added and deleted again" deleted

git switch -q -c message start
git commit -q --no-verify --allow-empty -m "Prices for Musterfrau Bau"
push refused "name in a commit message" message

git switch -q -c merged start
git commit -q --allow-empty -m one
git switch -q -c side start
git commit -q --allow-empty -m two
git switch -q merged
git merge -q --no-ff --no-edit side
echo x > a.zip
git add -f a.zip
git commit -q --no-verify --amend --no-edit
push refused "file hidden in a merge commit" merged

echo "private data check: $passed passed, $failed failed"
[ "$failed" -eq 0 ]
