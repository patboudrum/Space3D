#!/usr/bin/env bash
# Regenerates assets/easy/{ship,ambience}-<id>.png: 320x180 thumbnails of the Easy assistant's
# choices, cropped from the path-traced picture the application makes in Easy mode (needs a GPU
# or software Vulkan and ImageMagick). Ship styles are shown over the nebula (no planet to
# compete with the hull); ambiences are shown with the default ship. Run it after changing the
# ship generator, the Easy composition or the path tracer.
#
# The crop is the picture area of the 1440x900 window: x 300, y 181, 1140x641 (16:9).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p space3d-app
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
ships="military cargo sleek alien"
ambiences="blue-planet gas-giant ice-world nebula"

shoot() { # <name> <ship> <ambience>
  echo "thumbnail: $1"
  SPACE3D_CONFIG_DIR="$work/config" SPACE3D_DEV_EASY="$2,$3" SPACE3D_DEV_RENDER=1 \
    SPACE3D_SCREENSHOT="$work/$1.png" env -u WAYLAND_DISPLAY target/debug/space3d >/dev/null 2>&1
  convert "$work/$1.png" -crop 1140x641+300+181 +repage -resize 320x180! \
    -strip -define png:compression-level=9 "assets/easy/$1.png"
}
for ship in $ships; do shoot "ship-$ship" "$ship" nebula; done
for ambience in $ambiences; do shoot "ambience-$ambience" military "$ambience"; done
