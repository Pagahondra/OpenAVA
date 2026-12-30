#!/usr/bin/env bash
# Signs the Flatpaks and puts them into a repository that programs such as Discover and GNOME Software update from:
#
#   packaging/flatpak-site.sh <folder with unsigned-*.flatpak> <folder for the web site>
#
# The site belongs at $SITE. dist/ gets the same Flatpaks as single files, which update from the site as well.
# The signing key is the only secret key in the keyring of gpg.
unsigned=$(realpath "${1:?usage: packaging/flatpak-site.sh <folder> <site>}")
site=$(realpath -m "${2:?usage: packaging/flatpak-site.sh <folder> <site>}")
. "$(dirname "$0")/env.sh"
SITE=${SITE:-https://pagahondra.github.io/OpenAVA}
flathub=https://dl.flathub.org/repo/flathub.flatpakrepo

key=$(gpg --batch --list-secret-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }')
[ -n "$key" ] || { echo "gpg has no secret key" >&2; exit 1; }
if [ -n "${FINGERPRINT:-}" ] && [ "$key" != "$FINGERPRINT" ]; then
    echo "this is not the key of the releases: no installed Flatpak would accept the update" >&2
    exit 1
fi
gpg --batch --export "$key" > "$WORK/key.gpg"

# Rebuilt with every release and without the versions before it: updating needs only the newest.
mkdir -p "$site"
ostree init --repo="$site/repo" --mode=archive-z2
for bundle in "$unsigned"/unsigned-*.flatpak; do
    flatpak build-import-bundle --no-update-summary --gpg-sign="$key" "$site/repo" "$bundle"
done
flatpak build-update-repo --gpg-sign="$key" --title=OpenAVA --homepage="$HOMEPAGE" --comment="$SUMMARY" \
    --icon="$SITE/icon.svg" --default-branch=stable --generate-static-deltas "$site/repo"
for bundle in "$unsigned"/unsigned-*.flatpak; do
    arch=$(basename "${bundle#*unsigned-}" .flatpak)
    flatpak build-bundle --arch="$arch" --repo-url="$SITE/repo/" --runtime-repo="$flathub" --gpg-keys="$WORK/key.gpg" \
        "$site/repo" "$DIST/openava-$VERSION-linux-$arch.flatpak" "$APP_ID" stable
done

cp docs/images/icon.svg "$site/icon.svg"
cat > "$site/openava.flatpakref" <<END
[Flatpak Ref]
Title=OpenAVA
Name=$APP_ID
Branch=stable
Url=$SITE/repo/
Homepage=$HOMEPAGE
Icon=$SITE/icon.svg
IsRuntime=false
SuggestRemoteName=openava
RuntimeRepo=$flathub
GPGKey=$(base64 -w0 "$WORK/key.gpg")
END
cat > "$site/index.html" <<END
<!DOCTYPE html>
<html lang="de">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>OpenAVA für Linux</title>
<link rel="icon" href="icon.svg">
<style>
  :root { color-scheme: light dark; }
  body { font: 17px/1.6 system-ui, sans-serif; max-width: 40rem; margin: 3rem auto; padding: 0 1.2rem; }
  h1 { display: flex; align-items: center; gap: 1rem; }
  code { display: block; overflow-x: auto; padding: .8rem 1rem; border-radius: .5rem; background: #8882; }
  a.install { display: inline-block; padding: .7rem 1.4rem; border-radius: .5rem; background: #0b6a5b; color: #fff;
              text-decoration: none; }
</style>
<h1><img src="icon.svg" width="72" height="72" alt=""> OpenAVA für Linux</h1>
<p>Leistungsverzeichnisse, Ausschreibungen und Angebote am Bau. Version $VERSION.</p>
<p><a class="install" href="openava.flatpakref">OpenAVA installieren</a></p>
<p>Die Datei öffnet sich in der Softwareverwaltung, zum Beispiel in Discover oder GNOME Software. Neue Versionen
  erscheinen dort von selbst. Oder im Terminal:</p>
<code>flatpak install --user $SITE/openava.flatpakref</code>
<p>Dateien für Windows, macOS und andere Linux-Pakete stehen bei den
  <a href="$HOMEPAGE/releases">Veröffentlichungen</a>. Fragen und Fehler bitte auf <a href="$HOMEPAGE">GitHub</a>.</p>
<p><small>Fingerabdruck des Schlüssels, mit dem alles unterschrieben ist: $key</small></p>
</html>
END
