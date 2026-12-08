#!/bin/sh
# Erzeugt die Bilder fürs README (docs/screenshots/*.png, docs/demo.gif, docs/social-preview.png)
# aus Beispiel-Zuständen.
# Braucht Chrome oder Chromium (headless), ffmpeg und die Schrift „DejaVu Sans Mono“.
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

# Vorschaubild für geteilte Links (wird auf GitHub von Hand hochgeladen).
"$browser" --headless=new --disable-gpu --hide-scrollbars --no-first-run --force-device-scale-factor=1 \
    --user-data-dir="$profile" --window-size=1280,640 \
    --screenshot="$PWD/docs/social-preview.png" "file://$PWD/tools/social-preview.html" 2>/dev/null
echo docs/social-preview.png

# Demo-GIF: Einzelbilder bündig rendern, dann mit gemeinsamer Palette zusammensetzen.
command -v ffmpeg >/dev/null 2>&1 || { echo "ffmpeg nicht gefunden, docs/demo.gif bleibt, wie es ist" >&2; exit 0; }
gif=target/screenshots/gif
size=$(cat "$gif/size")
: >"$gif/list.txt"
last=""
while read -r name ms; do
    "$browser" --headless=new --disable-gpu --hide-scrollbars --no-first-run \
        --force-device-scale-factor=1 --user-data-dir="$profile" --window-size="$size" \
        --screenshot="$PWD/$gif/$name.png" "file://$PWD/$gif/$name.html" 2>/dev/null
    printf "file '%s.png'\nduration %s\n" "$name" "$(awk "BEGIN{print $ms/1000}")" >>"$gif/list.txt"
    last=$name
done <"$gif/frames.txt"
printf "file '%s.png'\n" "$last" >>"$gif/list.txt"   # ffmpeg braucht das letzte Bild doppelt
ffmpeg -loglevel error -y -f concat -safe 0 -i "$gif/list.txt" \
    -vf "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none" \
    -fps_mode vfr -loop 0 docs/demo.gif
echo docs/demo.gif
