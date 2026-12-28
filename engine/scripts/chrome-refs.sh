#!/bin/sh
# usage: engine/scripts/chrome-refs.sh <pages-dir> <page.html> <seconds,seconds,...> <ref-dir> [WxH]   (paths from the repo root)
# Writes <ref-dir>/<page path under pages-dir, / as __>@<seconds>.png with `vawe frame --at`, the names `conformance --chrome-ref` reads.
set -eu
cd "$(dirname "$0")/../.."
pages=$1; page=$2; times=$3; refs=$4; size=${5:-480x270}
key=$(printf '%s' "${page#"$pages"/}" | sed 's/\.html$//; s#/#__#g')
mkdir -p "$refs"
for t in $(printf '%s' "$times" | tr ',' ' '); do
  bin/vawe frame "$page" --at "$t" --size "$size" --out "$refs/$key@$t.png"
done
