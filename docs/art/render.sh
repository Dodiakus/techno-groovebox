#!/usr/bin/env bash
# Rebuilds the README pictures in docs/images. Run from the repository root in
# Git Bash on Windows:  bash docs/art/render.sh
#
# The app screenshots come from the app's own snapshot mode (see README,
# "Developer screenshots"); this script makes the banner and renders the two
# promo pictures with Microsoft Edge in headless mode (a throwaway profile, no
# window, nothing else on screen is captured).
set -euo pipefail
root="$(pwd -W 2>/dev/null || pwd)"
edge="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
profile="$(mktemp -d)"
trap 'rm -rf "$profile"' EXIT

bash docs/art/make-banner.sh

render() { # page width height output
  "$edge" --headless=new --disable-gpu --hide-scrollbars --no-first-run --disable-extensions \
    --disable-sync --user-data-dir="$profile" --force-device-scale-factor=1 \
    --window-size="$2,$3" --screenshot="$root/$4" "file:///$root/$1" 2>/dev/null
  echo "rendered $4"
}
render docs/art/hero.html 1600 900 docs/images/hero.png
render docs/art/social.html 1280 640 docs/images/social-preview.png
