#!/bin/sh
# usage: scripts/chrome-refs.sh <vawe-repo> <films-dir> <page.html> <seconds,seconds,...> <ref-dir> [WxH]
# Writes <ref-dir>/<page path under films-dir, / as __>@<seconds>.png with `vawe frame --at`, the names `conformance --chrome-ref` reads.
set -eu
repo=$1; films=$2; page=$3; times=$4; refs=$5; size=${6:-480x270}
key=$(printf '%s' "${page#"$films"/}" | sed 's/\.html$//; s#/#__#g')
mkdir -p "$refs"
for t in $(printf '%s' "$times" | tr ',' ' '); do
  (cd "$repo" && bin/vawe frame "$page" --at "$t" --size "$size" --out "$refs/$key@$t.png")
done
