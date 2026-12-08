#!/bin/sh
# Erzeugt die Bilder fürs README (docs/screenshots/*.png) aus Beispiel-Zuständen.
# Braucht Chrome oder Chromium (headless) und die Schrift „DejaVu Sans Mono“.
set -eu
cd "$(dirname "$0")/.."

cargo test --quiet screenshots -- --ignored >/dev/null

browser=""
for b in google-chrome chromium chromium-browser; do
    if command -v "$b" >/dev/null 2>&1; then browser="$b"; break; fi
done
[ -n "$browser" ] || { echo "Chrome/Chromium nicht gefunden" >&2; exit 1; }

profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
mkdir -p docs/screenshots

for html in target/screenshots/*.html; do
    name=$(basename "$html" .html)
    size=$(cat "target/screenshots/$name.size")
    "$browser" --headless=new --disable-gpu --hide-scrollbars --no-first-run \
        --force-device-scale-factor=2 --default-background-color=00000000 \
        --user-data-dir="$profile" --window-size="$size" \
        --screenshot="$PWD/docs/screenshots/$name.png" "file://$PWD/$html" 2>/dev/null
    echo "docs/screenshots/$name.png"
done
