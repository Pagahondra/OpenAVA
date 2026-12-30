#!/usr/bin/env bash
# Builds OpenAVA for macOS, on a Mac, for Apple's and Intel's processors in one program, and tries it out:
#
#   dist/openava-<version>-macos-universal.dmg
#
# It is not signed with a certificate of Apple, so macOS asks before the first start (README.md). Needs jq.
. "$(dirname "$0")/env.sh"

export MACOSX_DEPLOYMENT_TARGET=11.0
dmg=$DIST/openava-$VERSION-macos-universal.dmg

programs=()
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked -p openava-gui --target "$target"
    programs+=("target/$target/release/openava")
done
draw_icons

app=$WORK/image/OpenAVA.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/openava" "${programs[@]}"
iconutil -c icns -o "$app/Contents/Resources/openava.icns" "$WORK/icons/openava.iconset"
copy_licences "$app/Contents/Resources"
cat > "$app/Contents/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>OpenAVA</string>
  <key>CFBundleDisplayName</key><string>OpenAVA</string>
  <key>CFBundleExecutable</key><string>openava</string>
  <key>CFBundleIdentifier</key><string>$APP_ID</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleDevelopmentRegion</key><string>de</string>
  <key>CFBundleShortVersionString</key><string>${VERSION%%-*}</string>
  <key>CFBundleVersion</key><string>${VERSION%%-*}</string>
  <key>CFBundleIconFile</key><string>openava</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.business</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
END
plutil -lint "$app/Contents/Info.plist"
# An ad hoc signature, without which Apple's processors start nothing.
codesign --force --sign - "$app"
codesign --verify --strict --deep "$app"

ln -s /Applications "$WORK/image/Applications"
# hdiutil now and then finds the disk busy.
again() {
    local pause
    for pause in 3 6 12 24; do
        "$@" && return
        sleep "$pause"
    done
    "$@"
}
again hdiutil create -srcfolder "$WORK/image" -volname OpenAVA -fs HFS+ -format UDZO -ov "$dmg"

# ---- Copies the program out of the image and opens its window, as a person would ------------------
mkdir "$WORK/mount"
again hdiutil attach "$dmg" -readonly -nobrowse -mountpoint "$WORK/mount"
ditto "$WORK/mount/OpenAVA.app" "$WORK/OpenAVA.app"
again hdiutil detach "$WORK/mount"
codesign --verify --strict --deep "$WORK/OpenAVA.app"
program=$WORK/OpenAVA.app/Contents/MacOS/openava
"$program" --version
OPENAVA_DB="$WORK/check.db" "$program" &
started=$!
sleep 15
kill -0 "$started" || { echo "OpenAVA has ended" >&2; exit 1; }
screencapture -x "$WORK/window.png" || true
kill "$started"
[ -s "$WORK/check.db" ]
echo "ok: the image holds a program that starts"
