#!/usr/bin/env bash
# Builds OpenAVA for Linux and packs it for the processor it runs on:
#
#   dist/openava-<version>-linux-<arch>.tar.gz     to unpack anywhere; arch.sh starts from it
#   dist/openava-<version>-linux-<arch>.deb        Debian, Ubuntu, Mint
#   dist/openava-<version>-linux-<arch>.rpm        Fedora, openSUSE
#   dist/openava-<version>-linux-<arch>.AppImage   any distribution, with .zsync for small updates
#
# The program needs the glibc of the system it was built on or a later one. The release therefore builds on
# Ubuntu 22.04. Needs curl and jq, and zsyncmake for the .zsync.
. "$(dirname "$0")/env.sh"

nfpm=2.49.2 appimagetool=1.9.1 runtime=20251108
case $(uname -m) in
    x86_64)
        arch=x86_64 NFPM_ARCH=amd64 nfpm_file=x86_64
        nfpm_sum=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
        tool_sum=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
        runtime_sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
        ;;
    aarch64)
        arch=aarch64 NFPM_ARCH=arm64 nfpm_file=arm64
        nfpm_sum=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
        tool_sum=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
        runtime_sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
        ;;
    *) echo "no packages for $(uname -m)" >&2; exit 1 ;;
esac
export NFPM_ARCH
name=openava-$VERSION-linux-$arch

cargo build --release --locked -p openava-gui
draw_icons

# What every package contains, as it lies below /usr.
tree=$WORK/tree
install -Dm755 target/release/openava "$tree/bin/openava"
mkdir -p "$tree/share/applications" "$tree/share/metainfo"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "$WORK/icons/$size.png" "$tree/share/icons/hicolor/${size}x$size/apps/$APP_ID.png"
done
install -Dm644 docs/images/icon.svg "$tree/share/icons/hicolor/scalable/apps/$APP_ID.svg"
copy_licences "$tree/share/doc/openava"

cat > "$tree/share/applications/$APP_ID.desktop" <<END
[Desktop Entry]
Type=Application
Name=OpenAVA
GenericName=Tenders and Offers
GenericName[de]=Ausschreibung und Angebot
Comment=$SUMMARY
Comment[de]=Leistungsverzeichnisse, Ausschreibungen und Angebote am Bau
Exec=openava
Icon=$APP_ID
Terminal=false
StartupNotify=true
StartupWMClass=$APP_ID
Categories=Office;Finance;
Keywords=AVA;GAEB;LV;Leistungsverzeichnis;Angebot;Ausschreibung;Kalkulation;Bau;
END

cat > "$tree/share/metainfo/$APP_ID.metainfo.xml" <<END
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>$APP_ID</id>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>MIT OR Apache-2.0</project_license>
  <name>OpenAVA</name>
  <summary>$SUMMARY</summary>
  <summary xml:lang="de">Leistungsverzeichnisse, Ausschreibungen und Angebote am Bau</summary>
  <developer id="io.github.pagahondra">
    <name>Pagahondra</name>
  </developer>
  <description>
    <p>
      OpenAVA is for companies that answer construction tenders in Germany. Import a tender as a GAEB file, enter
      your prices and send the offer as a GAEB file and a PDF. You can also write bills of quantities of your own.
    </p>
    <p xml:lang="de">
      OpenAVA ist für Betriebe, die sich um Bauaufträge bewerben: Ausschreibung als GAEB-Datei einlesen, Preise
      eintragen und das Angebot als GAEB-Datei und PDF abgeben. Auch eigene Leistungsverzeichnisse lassen sich
      schreiben.
    </p>
  </description>
  <launchable type="desktop-id">$APP_ID.desktop</launchable>
  <icon type="stock">$APP_ID</icon>
  <categories>
    <category>Office</category>
    <category>Finance</category>
  </categories>
  <url type="homepage">$HOMEPAGE</url>
  <url type="bugtracker">$HOMEPAGE/issues</url>
  <screenshots>
    <screenshot type="default">
      <caption>A bill of quantities with prices and sums</caption>
      <caption xml:lang="de">Ein Leistungsverzeichnis mit Preisen und Summen</caption>
      <image>https://raw.githubusercontent.com/Pagahondra/OpenAVA/main/docs/images/lv.png</image>
    </screenshot>
  </screenshots>
  <provides>
    <binary>openava</binary>
  </provides>
  <content_rating type="oars-1.1"/>
  <releases>
    <release version="$VERSION" date="$(git log -1 --format=%cs)"/>
  </releases>
</component>
END

if command -v desktop-file-validate > /dev/null; then
    desktop-file-validate "$tree/share/applications/$APP_ID.desktop"
fi
if command -v appstreamcli > /dev/null; then
    appstreamcli validate --no-net --explain "$tree/share/metainfo/$APP_ID.metainfo.xml"
fi

tar -czf "$DIST/$name.tar.gz" --owner=0 --group=0 --transform "s|^\.|$name|" -C "$tree" .

fetch "https://github.com/goreleaser/nfpm/releases/download/v$nfpm/nfpm_${nfpm}_Linux_$nfpm_file.tar.gz" \
    "$nfpm_sum" "$WORK/nfpm.tar.gz"
tar -xzf "$WORK/nfpm.tar.gz" -C "$WORK" nfpm
for kind in deb rpm; do
    "$WORK/nfpm" package -f packaging/nfpm.yml -p "$kind" -t "$DIST/$name.$kind"
done

# The runtime is what starts the program inside the file; without a fixed one the tool downloads the newest.
github=https://github.com/AppImage
fetch "$github/appimagetool/releases/download/$appimagetool/appimagetool-$arch.AppImage" "$tool_sum" "$WORK/appimagetool"
fetch "$github/type2-runtime/releases/download/$runtime/runtime-$arch" "$runtime_sum" "$WORK/runtime"
chmod +x "$WORK/appimagetool"
app=$WORK/AppDir
mkdir "$app"
cp -R "$tree" "$app/usr"
ln -s usr/bin/openava "$app/AppRun"
cp "$tree/share/applications/$APP_ID.desktop" "$app/"
cp "$WORK/icons/256.png" "$app/$APP_ID.png"
ln -s "$APP_ID.png" "$app/.DirIcon"
# Tools such as AppImageUpdate find the next version through this line. The .zsync is written into the current folder.
update="gh-releases-zsync|Pagahondra|OpenAVA|latest|openava-*-linux-$arch.AppImage.zsync"
(cd "$DIST" && ARCH=$arch APPIMAGE_EXTRACT_AND_RUN=1 "$WORK/appimagetool" --no-appstream \
    --runtime-file "$WORK/runtime" -u "$update" "$app" "$name.AppImage")

ls -lh "$DIST"
