#!/usr/bin/env bash
# Schreibt PKGBUILD und .SRCINFO für das AUR-Paket kaskade-tor-bin in einen Ordner,
# z. B. in den eigenen Klon von ssh://aur@aur.archlinux.org/kaskade-tor-bin.git.
#
#   tools/aur.sh <ordner> [version]
#
# Ohne Version gilt die aus Cargo.toml. Der Release dazu muss schon veröffentlicht sein: die
# Prüfsummen kommen aus seinen .sha256-Dateien. Das Paket nimmt die statischen musl-Binärdateien
# aus dem Release-Archiv, also nichts zu übersetzen.
#
# Der Name „kaskade“ ist im AUR schon vergeben (eine Kafka-Oberfläche, die ebenfalls
# /usr/bin/kaskade installiert). Deshalb heißt das Paket kaskade-tor-bin und steht mit „kaskade“
# in conflicts.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
    echo "Aufruf: $0 <ordner> [version]" >&2
    exit 2
fi
dir=$1
cd "$(dirname -- "$0")/.." || exit 1
version=${2:-$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "keine gültige Version: '$version'" >&2; exit 1; }
[[ -d $dir ]] || { echo "Ordner fehlt: $dir" >&2; exit 1; }

url=https://github.com/ynb-apt/kaskade
desc='Tor with hand-picked entry, middle and exit countries: terminal UI with a world map, optional VPN (WireGuard, OpenVPN)'
optdepends=(
    'wireguard-tools: Tor behind a WireGuard VPN'
    'openvpn: Tor behind an OpenVPN VPN'
    'nftables: run programs over Tor'
    'obfs4proxy: obfs4 and meek bridges'
    'snowflake-pt-client: Snowflake bridges'
    'torbrowser-launcher: start Tor Browser from kaskade'
    'libnotify: desktop notifications with notify-send'
)

declare -A sum
for arch in x86_64 aarch64; do
    asset=kaskade-$arch-linux.tar.gz
    line=$(curl -fsSL "$url/releases/download/v$version/$asset.sha256") || {
        echo "Prüfsumme für $asset in v$version nicht gefunden – ist der Release veröffentlicht?" >&2
        exit 1
    }
    read -r hash name <<< "$line"
    [[ $hash =~ ^[0-9a-f]{64}$ && $name == "$asset" ]] || { echo "unerwartete Prüfsummendatei: $line" >&2; exit 1; }
    sum[$arch]=$hash
done

{
    echo '# Maintainer: ynb-apt <238906946+ynb-apt@users.noreply.github.com>'
    echo "# Erzeugt von tools/aur.sh im kaskade-Repository ($url)."
    echo
    echo 'pkgname=kaskade-tor-bin'
    echo "pkgver=$version"
    echo 'pkgrel=1'
    echo "pkgdesc='$desc'"
    echo "arch=('x86_64' 'aarch64')"
    echo "url='$url'"
    echo "license=('GPL-3.0-or-later')"
    echo "depends=('tor')"
    echo 'optdepends=('
    printf "    '%s'\n" "${optdepends[@]}"
    echo ')'
    echo '# Anderes Programm (Kafka-Oberfläche) mit derselben /usr/bin/kaskade'
    echo "conflicts=('kaskade')"
    echo "options=('!strip' '!debug')"
    for arch in x86_64 aarch64; do
        echo "source_$arch=(\"kaskade-\$pkgver-$arch-linux.tar.gz::\$url/releases/download/v\$pkgver/kaskade-$arch-linux.tar.gz\")"
        echo "sha256sums_$arch=('${sum[$arch]}')"
    done
    cat <<'EOF'

package() {
    cd "kaskade-$pkgver-$CARCH-linux"
    install -Dm755 kaskade "$pkgdir/usr/bin/kaskade"
    install -Dm644 man/kaskade.1 "$pkgdir/usr/share/man/man1/kaskade.1"
    install -Dm644 man/de/kaskade.1 "$pkgdir/usr/share/man/de/man1/kaskade.1"
    install -Dm644 completions/kaskade.bash "$pkgdir/usr/share/bash-completion/completions/kaskade"
    install -Dm644 completions/_kaskade "$pkgdir/usr/share/zsh/site-functions/_kaskade"
    install -Dm644 systemd/kaskade@.service "$pkgdir/usr/lib/systemd/system/kaskade@.service"
    install -Dm644 systemd/kaskade.service "$pkgdir/usr/lib/systemd/user/kaskade.service"
    install -Dm644 -t "$pkgdir/usr/share/doc/$pkgname" README.md README.de.md
}
EOF
} > "$dir/PKGBUILD"

# .SRCINFO wie von `makepkg --printsrcinfo`, das es hier ohne Arch nicht gibt.
{
    echo 'pkgbase = kaskade-tor-bin'
    printf '\tpkgdesc = %s\n' "$desc"
    printf '\tpkgver = %s\n\tpkgrel = 1\n\turl = %s\n' "$version" "$url"
    printf '\tarch = x86_64\n\tarch = aarch64\n\tlicense = GPL-3.0-or-later\n\tdepends = tor\n'
    printf '\toptdepends = %s\n' "${optdepends[@]}"
    printf '\tconflicts = kaskade\n\toptions = !strip\n\toptions = !debug\n'
    for arch in x86_64 aarch64; do
        printf '\tsource_%s = kaskade-%s-%s-linux.tar.gz::%s/releases/download/v%s/kaskade-%s-linux.tar.gz\n' \
            "$arch" "$version" "$arch" "$url" "$version" "$arch"
        printf '\tsha256sums_%s = %s\n' "$arch" "${sum[$arch]}"
    done
    printf '\npkgname = kaskade-tor-bin\n'
} > "$dir/.SRCINFO"

echo "PKGBUILD und .SRCINFO für kaskade-tor-bin $version liegen in $dir"
