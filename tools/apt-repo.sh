#!/usr/bin/env bash
# Baut ein signiertes apt-Repository aus fertigen Debian-Paketen, als statische Dateien für
# GitHub Pages (der Release-Workflow legt es unter https://ynb-apt.github.io/kaskade/apt ab).
#
#   tools/apt-repo.sh <zielordner> <paket.deb>...
#
# Signiert mit dem GPG-Schlüssel $APT_KEY (Fingerprint oder User-ID) aus dem Schlüsselbund in
# $GNUPGHOME, ohne $APT_KEY mit dem ersten geheimen Schlüssel dort. Braucht apt-ftparchive
# (Paket apt-utils), dpkg-deb und gpg. Ergebnis:
#
#   dists/stable/{Release,InRelease,Release.gpg}, dists/stable/main/binary-<arch>/Packages(.gz)
#   pool/main/k/kaskade/kaskade_<version>_<arch>.deb
#   kaskade.gpg und kaskade.asc: der öffentliche Schlüssel (für signed-by)
#
# Den Signierschlüssel einmal anlegen und als Secret ins Repo legen (er verlässt den Rechner nur
# dorthin; eine Sicherung offline schadet nicht, sonst braucht es bei Verlust einen neuen Schlüssel):
#
#   export GNUPGHOME=$(mktemp -d)
#   gpg --batch --passphrase '' --quick-gen-key 'kaskade apt repository' ed25519 sign never
#   gpg --armor --export-secret-keys | gh secret set APT_GPG_PRIVATE_KEY --repo ynb-apt/kaskade
#   rm -rf "$GNUPGHOME"
set -euo pipefail

if [[ $# -lt 2 ]]; then
    echo "Aufruf: $0 <zielordner> <paket.deb>..." >&2
    exit 2
fi
out=$1
shift
for c in apt-ftparchive dpkg-deb gpg; do
    command -v "$c" >/dev/null || { echo "$c fehlt (Debian/Ubuntu: sudo apt install apt-utils dpkg gnupg)" >&2; exit 1; }
done
key=${APT_KEY:-$(gpg --batch --list-secret-keys --with-colons 2>/dev/null | awk -F: '$1 == "fpr" { print $10; exit }')}
[[ -n $key ]] || { echo "kein geheimer GPG-Schlüssel zum Signieren (APT_KEY, GNUPGHOME)" >&2; exit 1; }

# Nur einen leeren Ordner oder ein früheres Repository ersetzen, nie irgendeinen Ordner.
if [[ -e $out && ! -d $out/dists && -n $(ls -A -- "$out" 2>/dev/null) ]]; then
    echo "$out ist nicht leer und kein apt-Repository – lieber einen neuen Ordner angeben" >&2
    exit 1
fi
rm -rf -- "$out"
pool=$out/pool/main/k/kaskade
mkdir -p "$pool"
for deb in "$@"; do
    # Name mit Version: Nach einem Release liefert kein Cache eine alte Datei unter neuem Hash aus.
    name=$(dpkg-deb -f "$deb" Package)_$(dpkg-deb -f "$deb" Version)_$(dpkg-deb -f "$deb" Architecture).deb
    cp -- "$deb" "$pool/$name"
done

cd "$out"
archs=$(for d in pool/main/k/kaskade/*.deb; do dpkg-deb -f "$d" Architecture; done | sort -u | xargs)
dist=dists/stable
for a in $archs; do
    mkdir -p "$dist/main/binary-$a"
    apt-ftparchive --arch "$a" packages pool > "$dist/main/binary-$a/Packages"
    gzip -9nk "$dist/main/binary-$a/Packages"
done
release=$(mktemp)
trap 'rm -f -- "$release"' EXIT
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=kaskade \
    -o APT::FTPArchive::Release::Label=kaskade \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o "APT::FTPArchive::Release::Architectures=$archs" \
    -o APT::FTPArchive::Release::Components=main \
    -o "APT::FTPArchive::Release::Description=kaskade: Tor with hand-picked countries" \
    release "$dist" > "$release"
cp -- "$release" "$dist/Release"
gpg --batch --yes --local-user "$key" --clearsign --output "$dist/InRelease" "$dist/Release"
gpg --batch --yes --local-user "$key" --armor --detach-sign --output "$dist/Release.gpg" "$dist/Release"
gpg --batch --yes --export "$key" > kaskade.gpg
gpg --batch --yes --armor --export "$key" > kaskade.asc
echo "$out: $(ls pool/main/k/kaskade | xargs), signiert mit $key"
