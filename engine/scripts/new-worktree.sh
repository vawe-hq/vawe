#!/bin/sh
# Make a worktree that starts with a warm build: target/ is an APFS clone of this checkout's
# (instant, no extra disk until files change), so only workspace crates recompile.
# Usage: scripts/new-worktree.sh <branch> [base]   (base defaults to origin/main)
set -eu
branch=${1:?usage: scripts/new-worktree.sh <branch> [base]}
base=${2:-origin/main}
root=$(git rev-parse --show-toplevel)
dir="$(dirname "$root")/vawe-engine-$branch"

git -C "$root" fetch -q origin
git -C "$root" worktree add -q "$dir" -b "$branch" "$base"
if [ -d "$root/target" ]; then
  cp -c -R "$root/target" "$dir/target" 2>/dev/null || cp -R "$root/target" "$dir/target"
fi

v8_version=$(awk '/^name = "v8"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$root/Cargo.lock")
v8_cache="$HOME/.cache/vawe-engine/librusty_v8-$v8_version.a"
if [ ! -f "$v8_cache" ]; then
  built=$(find "$root/target" -path '*gn_out/obj/librusty_v8.a' 2>/dev/null | head -n 1)
  if [ -n "$built" ]; then mkdir -p "$(dirname "$v8_cache")" && cp -c "$built" "$v8_cache"; fi
fi

echo "worktree: $dir"
echo "next: cd $dir && export RUSTC_WRAPPER=sccache RUSTY_V8_ARCHIVE=$v8_cache && cargo check --workspace"
