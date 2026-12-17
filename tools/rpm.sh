#!/usr/bin/env bash
# Baut ein RPM-Paket (Fedora, openSUSE, RHEL mit EPEL) aus einer fertigen kaskade-Binärdatei.
#
#   tools/rpm.sh <binärdatei> <x86_64|aarch64> [ziel.rpm]
#
# Ohne Ziel entsteht kaskade-<version>-1.<arch>.rpm im aktuellen Ordner. Die Version kommt wie bei
# deb.sh aus `<binärdatei> --version`, oder aus $VERSION. Braucht rpmbuild (Debian/Ubuntu: Paket
# rpm, Fedora: rpm-build). Der Release-Workflow nimmt die statischen musl-Binärdateien, deshalb
# hängt das Paket nur von tor ab.
#
# Inhalt wie beim Debian-Paket: /usr/bin/kaskade, Manpages (en, de), bash- und zsh-Vervollständigung,
# systemd-Units (nicht aktiviert), READMEs und Lizenz. Mit xz gepackt, das lesen auch ältere rpm.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "Aufruf: $0 <binärdatei> <x86_64|aarch64> [ziel.rpm]" >&2
    exit 2
fi
bin=$(realpath -- "$1")
arch=$2
case $arch in
    x86_64 | aarch64) ;;
    *) echo "unbekannte Architektur: $arch (x86_64 oder aarch64)" >&2; exit 2 ;;
esac
version=${VERSION:-$("$bin" --version | cut -d' ' -f2)}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "keine gültige Version: '$version'" >&2; exit 1; }
out=$(realpath -m -- "${3:-kaskade-${version}-1.${arch}.rpm}")
command -v rpmbuild >/dev/null || { echo "rpmbuild fehlt (Debian/Ubuntu: sudo apt install rpm, Fedora: sudo dnf install rpm-build)" >&2; exit 1; }

cd "$(dirname -- "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
src=$tmp/SOURCES
mkdir -p "$src/man/de" "$src/completions" "$src/systemd" "$tmp/SPECS"
install -m755 "$bin" "$src/kaskade"
gzip -9n < man/kaskade.1 > "$src/man/kaskade.1.gz"
gzip -9n < man/de/kaskade.1 > "$src/man/de/kaskade.1.gz"
cp completions/kaskade.bash completions/_kaskade "$src/completions/"
cp systemd/kaskade@.service systemd/kaskade.service "$src/systemd/"
cp README.md README.de.md LICENSE "$src/"

# Feste Pfade statt Makros wie %{_unitdir}: Die gibt es nur mit den Fedora-Makros, nicht im rpm von Ubuntu.
cat > "$tmp/SPECS/kaskade.spec" <<EOF
Name:           kaskade
Version:        $version
Release:        1
Summary:        Tor with hand-picked entry, middle and exit countries
License:        GPL-3.0-or-later
URL:            https://github.com/ynb-apt/kaskade
Requires:       tor
Suggests:       wireguard-tools
Suggests:       openvpn
Suggests:       nftables
Suggests:       torbrowser-launcher
Suggests:       libnotify
# Fertige statische Binärdatei: keine Bibliotheken als Abhängigkeit, nichts zu übersetzen.
AutoReqProv:    no

%description
kaskade is a terminal UI that starts its own Tor instance and lets you pick
the countries of the entry, middle and exit relays on a world map. Started
with sudo it can put Tor behind a VPN (WireGuard, AmneziaWG or OpenVPN, e.g.
Mullvad or Proton) with a kill switch and run any program in a network
namespace that only reaches Tor.

Restricting relay countries makes you easier to single out: kaskade is not
more anonymous than Tor Browser.

%install
cd %{_sourcedir}
install -Dm755 kaskade %{buildroot}/usr/bin/kaskade
install -Dm644 man/kaskade.1.gz %{buildroot}/usr/share/man/man1/kaskade.1.gz
install -Dm644 man/de/kaskade.1.gz %{buildroot}/usr/share/man/de/man1/kaskade.1.gz
install -Dm644 completions/kaskade.bash %{buildroot}/usr/share/bash-completion/completions/kaskade
install -Dm644 completions/_kaskade %{buildroot}/usr/share/zsh/site-functions/_kaskade
install -Dm644 systemd/kaskade@.service %{buildroot}/usr/lib/systemd/system/kaskade@.service
install -Dm644 systemd/kaskade.service %{buildroot}/usr/lib/systemd/user/kaskade.service
install -Dm644 -t %{buildroot}/usr/share/doc/kaskade README.md README.de.md
install -Dm644 LICENSE %{buildroot}/usr/share/licenses/kaskade/LICENSE

%files
/usr/bin/kaskade
/usr/share/man/man1/kaskade.1.gz
/usr/share/man/de/man1/kaskade.1.gz
/usr/share/bash-completion/completions/kaskade
/usr/share/zsh/site-functions/_kaskade
/usr/lib/systemd/system/kaskade@.service
/usr/lib/systemd/user/kaskade.service
%dir /usr/share/doc/kaskade
%doc /usr/share/doc/kaskade/README.md
%doc /usr/share/doc/kaskade/README.de.md
%dir /usr/share/licenses/kaskade
%license /usr/share/licenses/kaskade/LICENSE
EOF

# Kein Strippen, keine Debug-Pakete, keine .build-id-Links: Die Binärdatei ist schon fertig.
rpmbuild -bb --quiet --target "$arch" \
    --define "_topdir $tmp" \
    --define "__os_install_post %{nil}" \
    --define "debug_package %{nil}" \
    --define "_build_id_links none" \
    --define "_binary_payload w6.xzdio" \
    "$tmp/SPECS/kaskade.spec"
cp "$tmp/RPMS/$arch/kaskade-$version-1.$arch.rpm" "$out"
echo "$out"
