#!/bin/sh
# Builds ANGLE (libEGL, libGLESv2; Metal backend only) at the revision of the pinned Chrome and installs it where
# vawe-engine looks for it (~/.cache/vawe-engine/angle). The revision is `angle_revision` in Chromium's DEPS at the
# Chrome version in .puppeteerrc.cjs. About 9 GB of disk and 15 minutes on an M-series Mac.
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
CHROME=${CHROME:-$(sed -n "s/.* chrome: { version: '\([0-9.]*\)'.*/\1/p" "$ROOT/.puppeteerrc.cjs")}
WORK=${WORK:-$HOME/.cache/vawe-engine/angle-build}
OUT=${OUT:-$HOME/.cache/vawe-engine/angle}
REV=$(curl -sf "https://chromium.googlesource.com/chromium/src/+/refs/tags/$CHROME/DEPS?format=TEXT" | base64 -d | sed -n "s/.*'angle_revision': '\([0-9a-f]*\)'.*/\1/p")
mkdir -p "$WORK"
cd "$WORK"
[ -d depot_tools ] || git clone --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git
export PATH="$WORK/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0 DEPOT_TOOLS_METRICS=0
[ -f depot_tools/python3_bin_reldir.txt ] || DEPOT_TOOLS_UPDATE=1 "$WORK/depot_tools/ensure_bootstrap" >/dev/null 2>&1 || true
[ -f depot_tools/python3_bin_reldir.txt ] || { echo "depot_tools bootstrap failed: run $WORK/depot_tools/ensure_bootstrap and read its error" >&2; exit 1; }
mkdir -p angle
cd angle
[ -d .git ] || { git init -q && git remote add origin https://chromium.googlesource.com/angle/angle; }
git fetch --depth 1 origin "$REV"
git checkout -q FETCH_HEAD
cat > .gclient <<GCLIENT
solutions = [{"name": ".", "url": "https://chromium.googlesource.com/angle/angle.git", "deps_file": "DEPS", "managed": False,
  "custom_vars": {"checkout_angle_cl_deps": False, "checkout_angle_dawn_deps": False, "checkout_angle_mesa": False}}]
GCLIENT
gclient sync --no-history --shallow -j 8
gn gen out/Release --args='is_debug=false is_component_build=false target_cpu="arm64" angle_enable_metal=true angle_enable_vulkan=false angle_enable_gl=false angle_enable_swiftshader=false angle_enable_null=false angle_build_tests=false angle_has_frame_capture=false angle_enable_wgpu=false dcheck_always_on=false symbol_level=0'
ninja -C out/Release libEGL libGLESv2
mkdir -p "$OUT"
cp out/Release/libEGL.dylib out/Release/libGLESv2.dylib "$OUT/"
cp LICENSE "$OUT/LICENSE-ANGLE"
echo "angle $REV (Chrome $CHROME), Metal only" > "$OUT/REVISION"
echo "installed ANGLE $REV in $OUT"
