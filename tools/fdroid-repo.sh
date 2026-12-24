#!/usr/bin/env bash
# Baut eine signierte F-Droid-Paketquelle aus den APKs eines Releases, als statische Dateien für
# GitHub Pages (der Release-Workflow legt sie unter https://ynb-apt.github.io/kaskade/fdroid ab).
#
#   tools/fdroid-repo.sh <zielordner> <app.apk>...
#
# Die APKs bleiben, wie sie sind (vom Entwickler signiert); signiert wird nur das Verzeichnis der
# Quelle, mit dem Schlüssel aus $FDROID_KEYSTORE (PKCS12-Datei, Alias kaskade-fdroid) und dem Passwort
# aus $FDROID_KEYSTORE_PASSWORD (für Keystore und Schlüssel). Texte, Symbol, Bildschirmfotos und
# Änderungshinweise kommen aus fastlane/metadata/android. Braucht fdroidserver mit androguard 4 (Ubuntu
# ab 26.04: Paket fdroidserver, sonst pip install fdroidserver; ältere wie in Ubuntu 24.04 lesen die
# resources.arsc heutiger APKs nicht), keytool aus einem JDK und aapt2 aus dem Android-SDK
# ($ANDROID_HOME). Ergebnis:
#
#   repo/       die Quelle (index-v1.jar, index-v2.json, entry.jar, die APKs, Symbole und Bilder)
#   index.html  Seite mit Adresse, Fingerabdruck und Link zum Hinzufügen
#
# Haben mehrere APKs denselben Versionscode (bis 1.4.0, vor den Codes je Prozessor), kommt nur die
# für arm64-v8a hinein: F-Droid-Clients unterscheiden die APKs einer App am Versionscode.
#
# Den Signierschlüssel einmal anlegen und als Secrets ins Repo legen (eine Sicherung offline schadet
# nicht; geht er verloren, muss jede und jeder die Quelle mit dem neuen Fingerabdruck neu hinzufügen):
#
#   keytool -genkeypair -keystore kaskade-fdroid.p12 -storetype PKCS12 -alias kaskade-fdroid \
#     -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=kaskade F-Droid repository"
#   base64 -w0 kaskade-fdroid.p12 | gh secret set FDROID_KEYSTORE --repo ynb-apt/kaskade
#   gh secret set FDROID_KEYSTORE_PASSWORD --repo ynb-apt/kaskade
set -euo pipefail

appid=io.github.ynb_apt.kaskade
url=https://ynb-apt.github.io/kaskade/fdroid/repo
alias=kaskade-fdroid

if [[ $# -lt 2 ]]; then
    echo "Aufruf: $0 <zielordner> <app.apk>..." >&2
    exit 2
fi
out=$1
shift
for c in fdroid keytool python3; do
    command -v "$c" >/dev/null || { echo "$c fehlt (Ubuntu ab 26.04: sudo apt install fdroidserver)" >&2; exit 1; }
done
[[ -f ${FDROID_KEYSTORE:-} ]] || { echo "FDROID_KEYSTORE: Keystore-Datei fehlt" >&2; exit 1; }
[[ -n ${FDROID_KEYSTORE_PASSWORD:-} ]] || { echo "FDROID_KEYSTORE_PASSWORD fehlt" >&2; exit 1; }
keystore=$(realpath -- "$FDROID_KEYSTORE")
# Fingerabdruck des Schlüssels (SHA-256 des Zertifikats, so zeigen ihn F-Droid-Clients). Hier zuerst:
# Ein falsches Passwort oder ein anderer Alias fällt auf, bevor irgendetwas gebaut wird.
certinfo=$(keytool -J-Duser.language=en -list -keystore "$keystore" -storetype PKCS12 -alias "$alias" \
    -storepass:env FDROID_KEYSTORE_PASSWORD 2>&1) || { echo "$certinfo" >&2; exit 1; }
fingerprint=$(sed -n 's/.*(SHA-256): //p' <<< "$certinfo" | tr -d ':')
[[ ${#fingerprint} -eq 64 ]] || { echo "Fingerabdruck des Schlüssels nicht gefunden" >&2; exit 1; }
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}
aapt2=$(ls -d "$sdk"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1 || true)
[[ -x $aapt2 ]] || aapt2=$(command -v aapt2) || { echo "aapt2 fehlt (Android-SDK, ANDROID_HOME)" >&2; exit 1; }

# Nur einen leeren Ordner oder eine frühere Quelle ersetzen, nie irgendeinen Ordner.
if [[ -e $out && ! -d $out/repo && -n $(ls -A -- "$out" 2>/dev/null) ]]; then
    echo "$out ist nicht leer und keine F-Droid-Quelle – lieber einen neuen Ordner angeben" >&2
    exit 1
fi

root=$(cd -- "$(dirname -- "$0")/.." && pwd)
fastlane=$root/fastlane/metadata/android
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/repo/icons" "$work/metadata"

# Versionscode und Prozessor jeder APK aus ihrem Manifest.
files=() codes=() abis=()
for apk in "$@"; do
    badging=$("$aapt2" dump badging "$apk")
    pkg=$(sed -n "s/^package: name='\([^']*\)'.*/\1/p" <<< "$badging")
    [[ $pkg == "$appid" ]] || { echo "$apk ist nicht $appid, sondern ${pkg:-unbekannt}" >&2; exit 1; }
    files+=("$apk")
    codes+=("$(sed -n "s/^package: .* versionCode='\([0-9]*\)'.*/\1/p" <<< "$badging")")
    abis+=("$(sed -n "s/^native-code: '\([^']*\)'.*/\1/p" <<< "$badging")")
done
keep=("${!files[@]}")
if [[ $(printf '%s\n' "${codes[@]}" | sort -u | wc -l) -lt ${#codes[@]} ]]; then
    echo "Mehrere APKs mit demselben Versionscode: Nur die für arm64-v8a kommt in die Quelle." >&2
    keep=()
    for i in "${!files[@]}"; do
        if [[ ${abis[$i]} == arm64-v8a ]]; then keep+=("$i"); fi
    done
    [[ ${#keep[@]} -eq 1 ]] || { echo "keine eindeutige APK für arm64-v8a" >&2; exit 1; }
fi

# Texte und Bilder im fastlane-Format, Änderungshinweise unter dem Versionscode jeder APK (die Dateien
# heißen nach dem Code ohne die Ziffer für den Prozessor, siehe android/app/build.gradle.kts).
mkdir -p "$work/metadata/$appid"
cp -r -- "$fastlane/." "$work/metadata/$appid/"
for i in "${keep[@]}"; do
    code=${codes[$i]}
    cp -- "${files[$i]}" "$work/repo/"
    for log in "$work/metadata/$appid"/*/changelogs; do
        if [[ ! -f $log/$code.txt && -f $log/$((code / 10)).txt ]]; then
            cp -- "$log/$((code / 10)).txt" "$log/$code.txt"
        fi
        [[ -f $log/$code.txt ]] || echo "Warnung: kein Änderungshinweis $log/$code.txt" >&2
    done
done
cat > "$work/metadata/$appid.yml" <<'EOF'
Categories:
  - Internet
  - Security
  - VPN & Proxy
License: GPL-3.0-or-later
AuthorName: ynb-apt
WebSite: https://github.com/ynb-apt/kaskade
SourceCode: https://github.com/ynb-apt/kaskade
IssueTracker: https://github.com/ynb-apt/kaskade/issues
Changelog: https://github.com/ynb-apt/kaskade/releases
EOF
cp -- "$fastlane/en-US/images/icon.png" "$work/kaskade.png"
cp -- "$fastlane/en-US/images/icon.png" "$work/repo/icons/kaskade.png"
cat > "$work/config.yml" <<EOF
repo_url: $url
repo_name: kaskade
repo_icon: kaskade.png
repo_description: >-
  The F-Droid repository of kaskade: Tor with hand-picked entry, middle and exit countries.
  The APKs are the same files as in the GitHub releases, signed by the developer.
archive_older: 0
sdk_path: $sdk
keystore: $keystore
repo_keyalias: $alias
keystorepass: {env: FDROID_KEYSTORE_PASSWORD}
keypass: {env: FDROID_KEYSTORE_PASSWORD}
EOF
chmod 600 "$work/config.yml"

if ! (cd "$work" && fdroid update --pretty); then
    echo "fdroid update ist gescheitert. Steht oben „res1 must be zero!“, ist androguard zu alt für die APKs:" \
        "Es braucht androguard 4 (fdroidserver aus Ubuntu ab 26.04 oder pip install fdroidserver)." >&2
    exit 1
fi

# Stimmt das Ergebnis? Jede APK mit eigenem Versionscode und Prozessor, Texte in jeder Sprache und alle
# Bilder. Nicht jede Sprache hat eigene Bilder und Änderungshinweise: F-Droid zeigt dann die englischen.
python3 - "$work/repo" "$appid" "${#keep[@]}" "$fastlane" <<'EOF'
import glob, json, os, sys
repo, appid, count, fastlane = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
locales = sorted(d for d in os.listdir(fastlane) if os.path.isdir(f"{fastlane}/{d}"))
package = json.load(open(f"{repo}/index-v2.json"))["packages"][appid]
versions = list(package["versions"].values())
codes = sorted(v["manifest"]["versionCode"] for v in versions)
assert len(versions) == count, f"{len(versions)} statt {count} APKs in der Quelle"
assert len(set(codes)) == len(codes), f"doppelte Versionscodes: {codes}"
assert all(v["manifest"].get("nativecode") for v in versions), "APK ohne Prozessorangabe"
meta = package["metadata"]
phone = meta.get("screenshots", {}).get("phone", {})
assert phone.get("en-US"), "Bildschirmfotos fehlen für en-US"
for loc in locales:
    for key in ("summary", "description"):
        assert meta.get(key, {}).get(loc), f"{key} fehlt für {loc}"
    want, got = len(glob.glob(f"{fastlane}/{loc}/images/phoneScreenshots/*.png")), len(phone.get(loc, []))
    assert got == want, f"{got} statt {want} Bildschirmfotos für {loc}"
# Den Änderungshinweis zum höchsten Versionscode legt fdroidserver (2.2 bis 2.4) nur im index-v1 ab.
app = next(a for a in json.load(open(f"{repo}/index-v1.json"))["apps"] if a["packageName"] == appid)
logs = [loc for loc in locales if os.path.isdir(f"{fastlane}/{loc}/changelogs")]
missing = [loc for loc in logs if not app.get("localized", {}).get(loc, {}).get("whatsNew")]
if missing:
    print(f"Warnung: kein Änderungshinweis für {max(codes)} in {missing}", file=sys.stderr)
print(f"{appid}: {len(versions)} APKs, Versionscodes {codes}, Sprachen {locales}")
EOF

# Ohne repo/status: Das sind Protokolle von fdroid update, die kein Client braucht.
rm -rf -- "$out" "$work/repo/status"
mkdir -p "$out"
cp -r -- "$work/repo" "$out/repo"
cat > "$out/index.html" <<EOF
<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>kaskade F-Droid repository</title>
<style>body{font-family:sans-serif;max-width:40em;margin:2em auto;padding:0 1em;line-height:1.5}code{word-break:break-all}</style>
<h1>kaskade F-Droid repository</h1>
<p>kaskade for F-Droid, Droid-ify and other F-Droid clients, with automatic updates. The APKs are the same files
as in the <a href="https://github.com/ynb-apt/kaskade/releases">GitHub releases</a>, signed by the developer.</p>
<p><a href="$url?fingerprint=$fingerprint"><b>Add to F-Droid</b></a> (open this page on your phone)</p>
<p>Or add it by hand:<br>Address: <code>$url</code><br>Fingerprint: <code>$fingerprint</code></p>
<p lang="de"><b>Deutsch:</b> Den Link oben auf dem Handy öffnen oder Adresse und Fingerabdruck in F-Droid unter
<i>Einstellungen → Paketquellen</i> eintragen.</p>
<p><a href="https://github.com/ynb-apt/kaskade#android-app-preview">kaskade on GitHub</a></p>
</html>
EOF
echo "F-Droid-Quelle in $out: $url (Fingerabdruck $fingerprint)"
