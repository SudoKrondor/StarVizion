#!/usr/bin/env bash
# Builds dist/StarVizion-x86_64.AppImage from the branch that is checked out, with any changes not committed yet.
# Needs cargo and curl. For the licence notices it also needs jq and cargo-about.
#
# For your own computer only: it runs on distributions as new as this one. What users get is built by release.yml.
set -euo pipefail
cd "$(dirname "$(realpath "$0")")"

output=dist/StarVizion-x86_64.AppImage
branch=$(git branch --show-current)
changes=$(git status --porcelain)
echo "Building ${branch:-a detached HEAD} at $(git log -1 --format='%h %s')${changes:+, with uncommitted changes}"

cargo build --release --package starvizion

mkdir -p dist
# WHY: beside the output, so that the last step is a rename. A build that fails leaves the old AppImage as it was, and one
# that is running keeps running.
work=$(mktemp -d dist/.build-XXXXXX)
trap 'rm -rf "$work"' EXIT

if command -v cargo-about >/dev/null && command -v jq >/dev/null; then
    packaging/notices.sh "$work/notices.txt"
else
    echo "cargo-about or jq is not installed: this AppImage has no licence notices, so do not give it to others." >&2
    echo "A local build without the licence notices. Not for distribution." >"$work/notices.txt"
fi

packaging/appimage.sh "${CARGO_TARGET_DIR:-target}/release/starvizion" "$work/notices.txt" "$work/StarVizion.AppImage"
chmod 755 "$work/StarVizion.AppImage"
mv -f "$work/StarVizion.AppImage" "$output"
echo "Built $PWD/$output"
