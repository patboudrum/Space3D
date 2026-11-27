#!/usr/bin/env bash
# Smoke test of an AppImage (P10.2): content, launcher validity and, with SMOKE_LAUNCH=1, a real launch.
# Usage:  ./packaging/linux/smoke.sh out/Space3D-0.0.1-x86_64.AppImage
# REQUIRE_NOTICES=1 also checks the third-party notices. SMOKE_LAUNCH=1 needs a display (X11 / Wayland, or xvfb-run) and a Vulkan driver (llvmpipe is enough).
set -euo pipefail
image=$(readlink -f "${1:?usage: smoke.sh <AppImage>}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
"$image" --appimage-extract >/dev/null
for f in AppRun space3d.desktop space3d.svg .DirIcon usr/bin/space3d \
  usr/share/applications/space3d.desktop usr/share/icons/hicolor/scalable/apps/space3d.svg \
  usr/share/metainfo/space3d.metainfo.xml usr/share/doc/space3d/LICENSE usr/share/doc/space3d/NOTICE; do
  [ -e "squashfs-root/$f" ] || { echo "missing in the AppImage: $f" >&2; exit 1; }
done
# Release builds (REQUIRE_NOTICES=1) must carry the third-party licence notices.
if [ -n "${REQUIRE_NOTICES:-}" ] && [ ! -s squashfs-root/usr/share/doc/space3d/THIRD_PARTY_LICENSES.txt ]; then
  echo "missing in the AppImage: usr/share/doc/space3d/THIRD_PARTY_LICENSES.txt" >&2; exit 1
fi
[ -x squashfs-root/AppRun ] && [ -x squashfs-root/usr/bin/space3d ] || { echo "AppRun / space3d not executable" >&2; exit 1; }
if command -v desktop-file-validate >/dev/null; then desktop-file-validate squashfs-root/space3d.desktop; fi
echo "content OK"
if [ -n "${SMOKE_LAUNCH:-}" ]; then
  # Still running after 10 s = it started (timeout exits with 124); anything else = it died.
  code=0
  SPACE3D_CONFIG_DIR="$work/config" timeout 10 "$image" --appimage-extract-and-run >"$work/run.log" 2>&1 || code=$?
  if [ "$code" -ne 124 ]; then echo "the app exited early (code $code):" >&2; tail -n 20 "$work/run.log" >&2; exit 1; fi
  echo "launch OK"
fi
echo "OK: $image"
