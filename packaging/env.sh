# shellcheck shell=bash
# What the packaging scripts share: . "$(dirname "$0")/env.sh"
# The version comes from Cargo.toml, the finished packages go to dist/ (or $DIST).
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

APP_ID=io.github.pagahondra.openava
HOMEPAGE=https://github.com/Pagahondra/OpenAVA
SUMMARY="Bills of quantities, tenders and offers for construction"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ -n "$VERSION" ] || { echo "no version in Cargo.toml" >&2; exit 1; }
if [ "${GITHUB_REF_TYPE:-}" = tag ] && [ "$GITHUB_REF_NAME" != "v$VERSION" ]; then
    echo "the tag $GITHUB_REF_NAME does not fit version $VERSION in Cargo.toml" >&2
    exit 1
fi
DIST=${DIST:-$ROOT/dist}
WORK=$ROOT/target/packaging
rm -rf "$WORK"
mkdir -p "$DIST" "$WORK"
export APP_ID HOMEPAGE SUMMARY VERSION DIST WORK

draw_icons() { cargo run --locked --quiet -p openava-gui --example icons -- "$WORK/icons"; }

# Our licences and those of everything built into the program, which have to go with every copy of it.
copy_licences() { # folder
    mkdir -p "$1"
    cp LICENSE-MIT LICENSE-APACHE "$1/"
    packaging/licences.sh > "$1/THIRD-PARTY.txt"
}

fetch() { # address, checksum, file
    curl --proto '=https' -sSfL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c - > /dev/null
}
