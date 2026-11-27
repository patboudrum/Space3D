#!/usr/bin/env bash
# Regenerates assets/templates/<id>.png: 320x180 thumbnails of the scene templates, cropped from
# the path-traced picture the application itself makes in Easy mode (needs a GPU or software
# Vulkan and ImageMagick). Run it after changing a template, the ship generator, the Easy
# composition or the path tracer.
#
# Each template gets its own configuration directory: a render long enough to be autosaved
# would otherwise offer its recovery file ("Projet à récupérer") on top of the next picture.
#
# The crop is the picture area of the 1440x900 window: x 300, y 181, 1140x641 (16:9).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p space3d-app
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# The ids are the `template(...)` entries of the catalogue.
ids=$(grep -oE '(template|city|station|desert)\("[a-z-]*"' crates/space3d-core/src/templates.rs | cut -d'"' -f2)
# Pass ids as arguments to redo only those.
if [ "$#" -gt 0 ]; then ids="$*"; fi
for id in $ids; do
  echo "thumbnail: $id"
  SPACE3D_CONFIG_DIR="$work/config-$id" SPACE3D_DEV_TEMPLATE="$id" SPACE3D_DEV_RENDER=1 \
    SPACE3D_SCREENSHOT="$work/$id.png" env -u WAYLAND_DISPLAY target/debug/space3d >/dev/null 2>&1
  convert "$work/$id.png" -crop 1140x641+300+181 +repage -resize 320x180! \
    -strip -define png:compression-level=9 "assets/templates/$id.png"
done
