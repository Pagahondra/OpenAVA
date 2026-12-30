#!/bin/sh
# Fetches the official schemas of GAEB DA XML into a folder outside the repository. They are free to
# use but not to pass on, so they must not be committed.
#
#   scripts/gaeb-schemas.sh <folder>
#   OPENAVA_GAEB_SCHEMAS=<folder> cargo test -p openava-core --test x84
set -eu
folder=${1:?usage: scripts/gaeb-schemas.sh <folder>}
site=https://www.gaeb.de/wp-content/uploads
mkdir -p "$folder"
cd "$folder"

fetch() { # version, address, checksum
    curl -sSfL --retry 3 -o "$1.zip" "$site/$2"
    echo "$3  $1.zip" | sha256sum -c - >/dev/null
    unzip -qojd "$1" "$1.zip"
    rm "$1.zip"
}
fetch 3.2 2019/04/Leistungsverzeichnis.zip b655e955db75df43c82f49bea0a4246c19f25bcb2ad01186a6a14ffdae03fe76
fetch 3.3 2021/06/2021-05_Leistungsverzeichnis.zip d4f19a79c46119ba6a7bbca1067bc2a26ccadb60d1b5fd8a82725f45b491e203
