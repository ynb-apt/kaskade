#!/bin/sh
# Baut die Android-App einer Version aus dem öffentlichen Quelltext nach und vergleicht sie mit den
# veröffentlichten APKs. Sind beide bis auf die Signatur gleich, steckt in der Veröffentlichung genau
# dieser Quelltext und nichts anderes.
#
#   tools/android-reproduce.sh v1.5.0            APKs von GitHub laden und vergleichen
#   tools/android-reproduce.sh v1.5.0 ordner/    mit den APKs in diesem Ordner vergleichen
#
# Braucht Linux, git, curl, python3, JDK 25, das Android-SDK (ANDROID_HOME) mit dem NDK aus
# android/app/build.gradle.kts und rustup mit der Rust-Version aus android/wgsocks/Cargo.toml.
# Dauert etwa fünf Minuten und braucht 2 GB Platz (TMPDIR). Geht ab Version 1.5.0.
set -eu

tag=${1:-}
case "$tag" in
v[0-9]*) ;;
*) sed -n '2,/^set -eu/{/^#/s/^# \{0,1\}//p}' "$0"; exit 2 ;;
esac
repo=${KASKADE_REPO:-https://github.com/ynb-apt/kaskade}
here=$(cd "$(dirname "$0")" && pwd)
apks=${2:+$(cd "$2" && pwd)}
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
[ -d "$ANDROID_HOME" ] || { echo "Android-SDK nicht gefunden, bitte ANDROID_HOME setzen" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM

git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" \
    --recurse-submodules --shallow-submodules "$repo" "$tmp/kaskade"
cd "$tmp/kaskade"

rust=$(sed -n 's/^release-rust = "\(.*\)"$/\1/p' android/wgsocks/Cargo.toml)
[ -n "$rust" ] || { echo "$tag ist zu alt: Nachbauen geht ab Version 1.5.0" >&2; exit 1; }
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
# Fehlt etwas, sagt das Skript es; rustup soll nichts ungefragt nachladen.
export RUSTUP_AUTO_INSTALL=0
targets="aarch64-linux-android armv7-linux-androideabi x86_64-linux-android"
rust_ok() {
    [ "$(rustc --version 2>/dev/null | cut -d' ' -f2)" = "$rust" ] || return 1
    lib=$(rustc --print sysroot)/lib/rustlib
    for target in $targets; do [ -d "$lib/$target" ] || return 1; done
}
# Die Standard-Version von rustup, wenn sie passt, sonst die genannte.
if ! rust_ok; then
    export RUSTUP_TOOLCHAIN="$rust"
    if ! rust_ok; then
        echo "Rust $rust mit den Android-Zielen fehlt. Installieren mit:" >&2
        echo "  rustup toolchain install $rust --profile minimal --target $(echo "$targets" | tr ' ' ',')" >&2
        exit 1
    fi
fi
java=$(java -version 2>&1 | sed -n '1s/.*"\([0-9]*\).*/\1/p')
[ "$java" = 25 ] || echo "Achtung: JDK $java statt 25, die APKs können sich deshalb unterscheiden" >&2

if [ -z "$apks" ]; then
    apks=$tmp/apks
    mkdir "$apks"
    for arch in arm64 armv7 x86_64; do
        curl -fsSL -o "$apks/kaskade-android-$arch.apk" "$repo/releases/download/$tag/kaskade-android-$arch.apk"
    done
fi

# Mit CI=true ist ein fehlendes Rust-Ziel ein Fehler statt nur eine Warnung. Ohne Schlüssel bleibt die
# APK unsigniert.
unset KASKADE_KEYSTORE
(cd android && CI=true ./gradlew --no-daemon --no-build-cache --quiet \
    -Pkotlin.compiler.execution.strategy=in-process assembleRelease)

result=0
for pair in arm64:arm64-v8a armv7:armeabi-v7a x86_64:x86_64; do
    published=$apks/kaskade-android-${pair%%:*}.apk
    [ -f "$published" ] || { echo "$published fehlt, übersprungen" >&2; result=1; continue; }
    python3 "$here/apk-compare.py" "$published" "android/app/build/outputs/apk/release/app-${pair#*:}-release-unsigned.apk" || result=1
done
exit $result
