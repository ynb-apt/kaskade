#!/bin/sh
# Erzeugt die Bilder fürs README aus Beispiel-Zuständen, in beiden Sprachen:
#   englisch: docs/screenshots/*.png, docs/demo.gif (README.md)
#   deutsch:  docs/screenshots/de/*.png, docs/demo.de.gif (README.de.md)
# und docs/social-preview.png (aus dem englischen Hauptbild und dem Android-Bild
# fastlane/metadata/android/en-US/images/phoneScreenshots/1_connected.png,
# das Gradle mit -Pscreenshots erzeugt).
# Braucht Chrome oder Chromium (headless), ffmpeg und die Schrift „DejaVu Sans Mono“.
set -eu
cd "$(dirname "$0")/.."

rm -rf target/screenshots
cargo test --quiet screenshots -- --ignored >/dev/null

browser=""
for b in google-chrome chromium chromium-browser; do
    if command -v "$b" >/dev/null 2>&1; then browser="$b"; break; fi
done
[ -n "$browser" ] || { echo "Chrome/Chromium nicht gefunden" >&2; exit 1; }

profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT

shot() { # shot <html> <png> <größe> <skalierung> [transparent]
    bg=""
    [ "${5:-}" = transparent ] && bg="--default-background-color=00000000"
    # shellcheck disable=SC2086
    "$browser" --headless=new --disable-gpu --hide-scrollbars --no-first-run \
        --force-device-scale-factor="$4" $bg \
        --user-data-dir="$profile" --window-size="$3" \
        --screenshot="$PWD/$2" "file://$PWD/$1" 2>/dev/null
}

for lang in en de; do
    src=target/screenshots/$lang
    if [ "$lang" = en ]; then out=docs/screenshots; else out=docs/screenshots/de; fi
    mkdir -p "$out"
    for html in "$src"/*.html; do
        name=$(basename "$html" .html)
        shot "$html" "$out/$name.png" "$(cat "$src/$name.size")" 2 transparent
        echo "$out/$name.png"
    done
done

# Vorschaubild für geteilte Links (wird auf GitHub von Hand hochgeladen).
shot tools/social-preview.html docs/social-preview.png 1280,640 1
echo docs/social-preview.png

# Demo-GIFs: Einzelbilder bündig rendern, dann mit gemeinsamer Palette zusammensetzen.
command -v ffmpeg >/dev/null 2>&1 || { echo "ffmpeg nicht gefunden, die GIFs bleiben, wie sie sind" >&2; exit 0; }
for lang in en de; do
    gif=target/screenshots/$lang/gif
    if [ "$lang" = en ]; then out=docs/demo.gif; else out=docs/demo.de.gif; fi
    size=$(cat "$gif/size")
    : >"$gif/list.txt"
    last=""
    while read -r name ms; do
        shot "$gif/$name.html" "$gif/$name.png" "$size" 1
        printf "file '%s.png'\nduration %s\n" "$name" "$(awk "BEGIN{print $ms/1000}")" >>"$gif/list.txt"
        last=$name
    done <"$gif/frames.txt"
    printf "file '%s.png'\n" "$last" >>"$gif/list.txt"   # ffmpeg braucht das letzte Bild doppelt
    ffmpeg -loglevel error -y -f concat -safe 0 -i "$gif/list.txt" \
        -vf "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none" \
        -fps_mode vfr -loop 0 "$out"
    echo "$out"
done
