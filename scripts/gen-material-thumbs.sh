#!/usr/bin/env bash
# Regenerates assets/materials/<preset id>.png: 128x128 thumbnails of the material presets, cropped
# from the path-traced picture the application makes of a lit sphere wearing the preset (dev hook
# SPACE3D_DEV_MATERIAL; needs a GPU or software Vulkan and ImageMagick). Run it after changing a
# preset, the sample scene (space3d-core/src/material_sample.rs) or the path tracer.
# With ids as arguments, only those are redone.
#
# The sphere is centred in the picture area of the 1440x900 window (x 300, y 181, 1140x641): the
# crop is its central 641x641 square.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p space3d-app
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p assets/materials
if [ "$#" -gt 0 ]; then ids="$*"; else
  # The ids are the first argument of the preset constructors in the library.
  ids=$(grep -A1 -E '^    (hull|lights)\($' crates/space3d-core/src/material_presets.rs | grep -o '"[a-z-]*"' | tr -d '"' ; \
        grep -oE '^    (metal|paint|polymer|glow)\("[a-z-]+"' crates/space3d-core/src/material_presets.rs | grep -o '"[a-z-]*"' | tr -d '"')
fi
for id in $ids; do
  echo "thumbnail: $id"
  SPACE3D_CONFIG_DIR="$work/config" SPACE3D_DEV_MATERIAL="$id" SPACE3D_DEV_RENDER=1 \
    SPACE3D_SCREENSHOT="$work/$id.png" env -u WAYLAND_DISPLAY target/debug/space3d >/dev/null 2>&1
  magick "$work/$id.png" -crop 641x641+659+181 +repage -resize 128x128 \
    -strip -define png:compression-level=9 "assets/materials/$id.png"
done
