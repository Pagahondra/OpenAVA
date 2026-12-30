#!/usr/bin/env bash
# Installs a package in a fresh container, opens the window on a screen without a monitor and takes a picture:
#
#   docker run --rm -v "$PWD:/work" -w /work debian:stable packaging/linux-check.sh dist/<package> <picture.png>
#
# Changes the system it runs on, so only for containers.
set -euo pipefail
package=$(realpath "$1")
picture=$2
start=openava
case $package in
    *.deb)
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq
        apt-get install -y -qq "$package" xvfb xdotool imagemagick > /dev/null
        remove=(apt-get remove -y -qq openava)
        ;;
    *.rpm)
        dnf install -y -q "$package" xorg-x11-server-Xvfb xdotool ImageMagick > /dev/null
        remove=(dnf remove -y -q openava)
        ;;
    *.pkg.tar.zst)
        pacman -Sy --noconfirm --noprogressbar archlinux-keyring > /dev/null
        pacman -Su --noconfirm --noprogressbar xorg-server-xvfb xdotool imagemagick vulkan-swrast > /dev/null
        pacman -U --noconfirm --noprogressbar "$package"
        remove=(pacman -R --noconfirm openava)
        ;;
    *.AppImage)
        export DEBIAN_FRONTEND=noninteractive APPIMAGE_EXTRACT_AND_RUN=1
        apt-get update -qq
        # What a desktop has anyway.
        apt-get install -y -qq mesa-vulkan-drivers libegl1 libxkbcommon-x11-0 libxcursor1 libxi6 libx11-xcb1 \
            xvfb xdotool imagemagick > /dev/null
        chmod +x "$package"
        start=$package
        remove=(true)
        ;;
    *) echo "unknown package $package" >&2; exit 2 ;;
esac

HOME=$(mktemp -d)
export HOME DISPLAY=:99
unset XDG_DATA_HOME
"$start" --version
Xvfb :99 -screen 0 1400x860x24 2> /dev/null &
sleep 2
"$start" &
program=$!
window=
for _ in $(seq 40); do
    sleep 1
    kill -0 "$program" || { echo "OpenAVA has ended" >&2; exit 1; }
    window=$(xdotool search --name '^OpenAVA$' || true)
    [ -z "$window" ] || break
done
[ -n "$window" ] || { echo "no window after 40 seconds" >&2; exit 1; }
sleep 5
import -window root "$picture"
kill -0 "$program"
kill "$program"
# An empty screen has one colour.
[ "$(identify -format %k "$picture")" -gt 50 ] || { echo "the window is empty" >&2; exit 1; }

"${remove[@]}" > /dev/null 2>&1
[ -s "$HOME/.local/share/openava/openava.db" ] || { echo "the data are not where they belong" >&2; exit 1; }
echo "ok: $(basename "$package") installs, opens its window and leaves the data alone when it is removed"
