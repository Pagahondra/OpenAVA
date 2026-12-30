#!/usr/bin/env bash
# Starts OpenAVA on a screen without a monitor and takes a picture of its window:
#
#   packaging/window-check.sh <picture.png> <command that starts OpenAVA...>
#
# Needs Xvfb, xdotool and ImageMagick.
set -euo pipefail
picture=$1
shift
export DISPLAY=:99
unset WAYLAND_DISPLAY
Xvfb :99 -screen 0 1400x860x24 2> /dev/null &
screen=$!
sleep 2
"$@" &
program=$!
trap 'kill "$program" "$screen" 2> /dev/null || true' EXIT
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
kill -0 "$program" || { echo "OpenAVA has ended" >&2; exit 1; }
# An empty screen has one colour.
[ "$(identify -format %k "$picture")" -gt 50 ] || { echo "the window is empty" >&2; exit 1; }
