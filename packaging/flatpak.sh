#!/usr/bin/env bash
# Builds the Flatpak from the archive linux.sh wrote, for the processor it runs on:
#
#   packaging/flatpak.sh dist/openava-<version>-linux-<arch>.tar.gz
#
# The result, dist/unsigned-<arch>.flatpak, is not meant for anybody yet: flatpak-site.sh signs it.
# Needs flatpak, flatpak-builder and librsvg2-common.
archive=$(realpath "${1:?usage: packaging/flatpak.sh <archive>}")
. "$(dirname "$0")/env.sh"

mkdir "$WORK/stage"
tar -xzf "$archive" -C "$WORK/stage" --strip-components=1
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
# Runners and containers have no FUSE.
flatpak-builder --user --install-deps-from=flathub --disable-rofiles-fuse --default-branch=stable \
    --state-dir="$WORK/state" --repo="$WORK/repo" "$WORK/build" packaging/flatpak.yml
flatpak build-bundle "$WORK/repo" "$DIST/unsigned-$(uname -m).flatpak" "$APP_ID" stable
