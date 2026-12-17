#!/usr/bin/env bash
# Baut ein Debian-/Ubuntu-Paket (.deb) aus einer fertigen kaskade-Binärdatei.
#
#   tools/deb.sh <binärdatei> <amd64|arm64> [ziel.deb]
#
# Ohne Ziel entsteht kaskade_<version>_<arch>.deb im aktuellen Ordner. Die Version kommt aus
# `<binärdatei> --version`, oder aus $VERSION, wenn die Binärdatei hier nicht läuft (fremde
# Architektur). Der Release-Workflow ruft das Skript mit den statischen musl-Binärdateien auf;
# die laufen auf jedem Debian und Ubuntu, deshalb hängt das Paket nur von tor ab.
#
# Inhalt: /usr/bin/kaskade, Manpages (en, de), bash- und zsh-Vervollständigung, systemd-Units
# (nicht aktiviert), READMEs und copyright. Gebaut mit xz, damit auch ältere dpkg (Debian 11) das Paket lesen können.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "Aufruf: $0 <binärdatei> <amd64|arm64> [ziel.deb]" >&2
    exit 2
fi
bin=$(realpath -- "$1")
arch=$2
case $arch in
    amd64 | arm64) ;;
    *) echo "unbekannte Architektur: $arch (amd64 oder arm64)" >&2; exit 2 ;;
esac
version=${VERSION:-$("$bin" --version | cut -d' ' -f2)}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "keine gültige Version: '$version'" >&2; exit 1; }
out=$(realpath -m -- "${3:-kaskade_${version}_${arch}.deb}")

cd "$(dirname -- "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
root=$tmp/pkg
mkdir -m 755 "$root"

install -Dm755 "$bin" "$root/usr/bin/kaskade"
install -Dm644 completions/kaskade.bash "$root/usr/share/bash-completion/completions/kaskade"
install -Dm644 completions/_kaskade "$root/usr/share/zsh/vendor-completions/_kaskade"
# Nur mitgeliefert, nicht aktiviert: systemctl enable macht das, wer es will.
install -Dm644 systemd/kaskade@.service "$root/usr/lib/systemd/system/kaskade@.service"
install -Dm644 systemd/kaskade.service "$root/usr/lib/systemd/user/kaskade.service"
install -d "$root/usr/share/man/man1" "$root/usr/share/man/de/man1"
gzip -9n < man/kaskade.1 > "$root/usr/share/man/man1/kaskade.1.gz"
gzip -9n < man/de/kaskade.1 > "$root/usr/share/man/de/man1/kaskade.1.gz"
chmod 644 "$root"/usr/share/man/*/kaskade.1.gz "$root"/usr/share/man/de/man1/kaskade.1.gz
doc=$root/usr/share/doc/kaskade
install -Dm644 -t "$doc" README.md README.de.md
cat > "$doc/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: kaskade
Upstream-Contact: https://github.com/ynb-apt/kaskade/issues
Source: https://github.com/ynb-apt/kaskade

Files: *
Copyright: 2026 ynb-apt
License: GPL-3.0+

Files: assets/world.bin
Copyright: Natural Earth (https://www.naturalearthdata.com/)
License: public-domain
 Coastlines and borders from Natural Earth 1:50m, which is in the public domain.

Comment: /usr/bin/kaskade is statically linked against the musl C library (MIT)
 and the Rust crates listed in Cargo.lock of the source, under permissive
 licenses: MIT, Apache-2.0, ISC, BSD-3-Clause, Zlib, Unlicense, BSL-1.0,
 Unicode-3.0 and CDLA-Permissive-2.0 (Mozilla's root certificates in
 webpki-roots).

License: GPL-3.0+
 This program is free software: you can redistribute it and/or modify it under
 the terms of the GNU General Public License as published by the Free Software
 Foundation, either version 3 of the License, or (at your option) any later
 version.
 .
 On Debian systems, the complete text of the GNU General Public License
 version 3 can be found in "/usr/share/common-licenses/GPL-3".
EOF
chmod 644 "$doc/copyright"

install -d -m 755 "$root/DEBIAN"
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
size=$(du -sk --apparent-size "$root/usr" | cut -f1)
cat > "$root/DEBIAN/control" <<EOF
Package: kaskade
Version: $version
Architecture: $arch
Maintainer: ynb-apt <238906946+ynb-apt@users.noreply.github.com>
Installed-Size: $size
Depends: tor
Suggests: wireguard-tools, openvpn, nftables, obfs4proxy | lyrebird, snowflake-client, webtunnel, torbrowser-launcher, libnotify-bin
Section: net
Priority: optional
Homepage: https://github.com/ynb-apt/kaskade
Description: Tor with hand-picked entry, middle and exit countries
 kaskade is a terminal UI that starts its own Tor instance and lets you pick
 the countries of the entry, middle and exit relays on a world map. Started
 with sudo it can put Tor behind a VPN (WireGuard, AmneziaWG or OpenVPN, e.g.
 Mullvad or Proton) with a kill switch and run any program in a network
 namespace that only reaches Tor.
 .
 Restricting relay countries makes you easier to single out: kaskade is not
 more anonymous than Tor Browser.
EOF
chmod 644 "$root/DEBIAN/control" "$root/DEBIAN/md5sums"

dpkg-deb -Zxz --root-owner-group --build "$root" "$out" >/dev/null
echo "$out"
