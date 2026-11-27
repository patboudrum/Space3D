#!/usr/bin/env bash
# Builds the Linux AppImage: release build of space3d, AppDir, appimagetool.
# Usage:  ./packaging/linux/build-appimage.sh            (env: SKIP_BUILD=1, REQUIRE_NOTICES=1, OIDN_DIR=<folder with libOpenImageDenoise.so*>)
# Output: out/Space3D-<version>-x86_64.AppImage  (git-ignored)
# Build on the oldest distribution you support: the AppImage needs at least the glibc of the build machine.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
version=$(sed -n 's/^version *= *"\([0-9.]*\)".*/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "workspace version not found in Cargo.toml" >&2; exit 1; }
arch=${ARCH:-$(uname -m)}
[ -n "${SKIP_BUILD:-}" ] || cargo build --release -p space3d-app
exe=target/release/space3d
[ -x "$exe" ] || { echo "$exe not found (run without SKIP_BUILD)" >&2; exit 1; }
command -v appimagetool >/dev/null || { echo "appimagetool not found: https://github.com/AppImage/appimagetool" >&2; exit 1; }

appdir=out/Space3D.AppDir
rm -rf "$appdir"
install -Dm755 "$exe" "$appdir/usr/bin/space3d"
install -Dm644 packaging/linux/space3d.desktop "$appdir/usr/share/applications/space3d.desktop"
install -Dm644 packaging/linux/space3d.svg "$appdir/usr/share/icons/hicolor/scalable/apps/space3d.svg"
install -Dm644 packaging/linux/space3d.metainfo.xml "$appdir/usr/share/metainfo/space3d.metainfo.xml"
install -Dm644 LICENSE "$appdir/usr/share/doc/space3d/LICENSE"
install -Dm644 NOTICE "$appdir/usr/share/doc/space3d/NOTICE"
# Third-party notices (./scripts/notices.sh); REQUIRE_NOTICES=1 (release) refuses to build without them.
notices=out/THIRD_PARTY_LICENSES.txt
if [ -f "$notices" ]; then
  install -Dm644 "$notices" "$appdir/usr/share/doc/space3d/THIRD_PARTY_LICENSES.txt"
elif [ -n "${REQUIRE_NOTICES:-}" ]; then
  echo "$notices not found: run ./scripts/notices.sh first" >&2; exit 1
fi
# AppImage root entries: launcher, icon, AppRun.
cp packaging/linux/space3d.desktop "$appdir/space3d.desktop"
cp packaging/linux/space3d.svg "$appdir/space3d.svg"
ln -s space3d.svg "$appdir/.DirIcon"
if [ -n "${OIDN_DIR:-}" ]; then
  ls "$OIDN_DIR"/libOpenImageDenoise.so* >/dev/null  # fails (set -e) when the library is not there
  mkdir -p "$appdir/usr/lib"
  cp -a "$OIDN_DIR"/*.so* "$appdir/usr/lib/"
fi
# The GPU driver (Vulkan) and the windowing libraries come from the host; OIDN is found in usr/lib.
cat > "$appdir/AppRun" <<'RUN'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
export LD_LIBRARY_PATH="$here/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$here/usr/bin/space3d" "$@"
RUN
chmod 755 "$appdir/AppRun"

out="out/Space3D-$version-$arch.AppImage"
mkdir -p out
ARCH=$arch appimagetool --appimage-extract-and-run "$appdir" "$out"
echo "OK: $out"
