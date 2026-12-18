#!/bin/sh
# Publish only the known static assets, preserving the existing branch history.
set -eu
cd "$(dirname "$0")/.."
node website/test.mjs
git fetch origin refs/heads/gh-pages
parent=$(git rev-parse FETCH_HEAD)
tmp=$(mktemp -d)
trap 'rm -f "$tmp/index" && rmdir "$tmp"' EXIT
export GIT_INDEX_FILE="$tmp/index"
git --work-tree="$PWD/target/pages" add -f -- .nojekyll browser.html copy.js extend.html index.html reference.html style.css tutorial.html
tree=$(git write-tree)
if [ "$tree" = "$(git rev-parse "$parent^{tree}")" ]; then
  echo "Pages is up to date"
  exit 0
fi
commit=$(git commit-tree "$tree" -p "$parent" -m "Update documentation from $(git rev-parse --short HEAD)")
git push origin "${commit}:refs/heads/gh-pages"
