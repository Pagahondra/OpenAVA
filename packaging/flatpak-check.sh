#!/usr/bin/env bash
# Installs OpenAVA from the site flatpak-site.sh wrote, opens its window, publishes a next version on a copy of the site
# and updates to it, as a person's computer would:
#
#   packaging/flatpak-check.sh <folder of the web site> <picture.png>
#
# Installs for the current user, so only for runners. Needs the signing key in gpg, Python for a web server, and what
# window-check.sh needs.
site=$(realpath "${1:?usage: packaging/flatpak-check.sh <site> <picture>}")
picture=$(realpath -m "$2")
. "$(dirname "$0")/env.sh"

here=http://localhost:8099
cp -R "$site" "$WORK/site"
python3 -m http.server 8099 --directory "$WORK/site" > /dev/null 2>&1 &
trap 'kill %1' EXIT
sleep 1
sed "s|^Url=.*|Url=$here/repo/|" "$site/openava.flatpakref" > "$WORK/openava.flatpakref"

# The single file of the release. It names the real site, which may not have this version yet.
flatpak install --user -y --noninteractive "$DIST/openava-$VERSION-linux-$(uname -m).flatpak"
flatpak run "$APP_ID" --version
flatpak uninstall --user -y --noninteractive "$APP_ID"

flatpak install --user -y --noninteractive "$WORK/openava.flatpakref"
installed() { flatpak info --user --show-commit "$APP_ID"; }
first=$(installed)
flatpak run "$APP_ID" --version
packaging/window-check.sh "$picture" flatpak run "$APP_ID"
flatpak kill "$APP_ID" || true
[ -s "$HOME/.var/app/$APP_ID/data/openava/openava.db" ] || { echo "the data are not where they belong" >&2; exit 1; }

key=$(gpg --batch --list-secret-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }')
ref=app/$APP_ID/$(uname -m)/stable
next_version() { flatpak build-commit-from --force --timestamp=NOW --src-ref="$ref" "$@" "$WORK/site/repo" "$ref"; }

# Somebody else could put this one there, but not sign it.
next_version --no-update-summary
flatpak build-update-repo --gpg-sign="$key" "$WORK/site/repo"
flatpak update --user -y --noninteractive "$APP_ID" || true
[ "$(installed)" = "$first" ] || { echo "an update without a signature was installed" >&2; exit 1; }

next_version --no-update-summary --gpg-sign="$key"
flatpak build-update-repo --gpg-sign="$key" "$WORK/site/repo"
flatpak update --user -y --noninteractive "$APP_ID"
[ "$(installed)" != "$first" ] || { echo "the update did not arrive" >&2; exit 1; }
flatpak run "$APP_ID" --version
echo "ok: installs from the site, opens its window and updates itself, but only to what is signed"
