<h1 align="center">kaskade</h1>

<p align="center">
  <b>Tor mit frei wählbaren Entry-, Middle- und Exit-Ländern.</b><br>
  Als TUI mit Weltkarte für Linux, macOS und Windows und als VPN-App für Android.
</p>

<p align="center">
  <a href="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ynb-apt/kaskade/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ynb-apt/kaskade"></a>
  <a href="https://crates.io/crates/kaskade"><img alt="crates.io" src="https://img.shields.io/crates/v/kaskade?logo=rust"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust">
  <img alt="Linux, macOS, Windows und Android" src="https://img.shields.io/badge/Plattform-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20Android-informational">
  <a href="LICENSE"><img alt="Lizenz: GPL-3.0" src="https://img.shields.io/badge/Lizenz-GPL--3.0-blue"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Deutsch</b></p>

<p align="center">
  <img src="docs/demo.de.gif" width="100%"
       alt="Demo: Schweiz suchen, als Exit-Land wählen, über ein WireGuard-VPN verbinden, dann die Five-Eyes-Länder live sperren">
</p>

kaskade startet eine eigene Tor-Instanz und lässt dich pro Rolle festlegen, welche Länder Tor nutzen darf:
Land auf der Karte anklicken und **Entry**, **Middle**, **Exit** oder **nie** wählen. Änderungen gelten sofort,
ohne Tor neu zu starten. Bedient sich wie eine VPN-App: Profil wählen, verbinden, sehen, wo der Verkehr rauskommt.

- **Länder pro Rolle:** mehrere pro Rolle oder „nie“ für einzelne Länder und ganze Gruppen wie die Five Eyes.
  kaskade prüft nach jeder Änderung das echte Exit-Land, zeigt, wie viel Auswahl deine Länder Tor lassen, und
  warnt vor Entscheidungen, die der Anonymität schaden.
- **Ein VPN vor Tor (optional):** WireGuard, AmneziaWG oder OpenVPN, z. B. Mullvad (mit einem Befehl
  eingerichtet) oder Proton, in einem eigenen Netz-Namespace mit hartem Kill Switch. Am restlichen System
  ändert sich nichts.
- **Alles drumherum:** Bridges (obfs4, Snowflake, meek, WebTunnel), HTTP-Proxy, Tor Browser mit deiner
  Länderwahl und beliebige Programme über Tor, in einem Netz, das nur Tor kennt.
- **[Android-App](#android-app-vorschau) (Vorschau):** schickt alle Apps durch Tor, mit derselben Länderwahl,
  Bridges und WireGuard vor Tor, ohne Root. Aus kaskades eigener F-Droid-Paketquelle oder mit Obtainium.
- Deutsch, Englisch, Spanisch und Französisch (die App auch Persisch), statische Linux-Binärdateien, Versionen für
  macOS und Windows (nur Tor), Debian- und RPM-Pakete, signierte und bescheinigte Releases, APKs zum Nachbauen.

```
Tor:              Du ➜ [VPN (optional)] ➜ [Bridge] / Entry ➜ Middle ➜ Exit
                                           Länder je Rolle frei wählbar, einzelne nie
über Tor:         Tor Browser (b), SOCKS :9250, HTTP-Proxy :9252, „Programm über Tor“ (r)
andere Programme: Du ➜ Internet (direkt, das VPN gilt nur für Tor)
```

**Inhalt:** [Schnellstart](#schnellstart) · [Installation](#installation) · [Android-App](#android-app-vorschau) ·
[Bedienung](#bedienung) · [Funktionen](#funktionen) · [Extras](#extras-o) ·
[Datenschutz](#datenschutz-hinweise-zur-länderwahl) · [VPN einrichten](#vpn-einrichten-optional) ·
[Programme über Tor](#programme-über-tor-nutzen) · [Root](#was-als-root-läuft) · [Grenzen](#ehrliche-grenzen) ·
[Sicherheit](#sicherheit) · [Entwicklung](#entwicklung) · [Lizenz](#lizenz)

## Schnellstart

1. `kaskade` starten (mit VPN: `sudo kaskade`), nachdem du es [installiert](#installation) hast.
2. `/` drücken, `schweiz` tippen, zweimal `Enter`: Exit-Land ist die Schweiz. (Oder Land auf der Karte anklicken.)
3. `c` verbindet. Oben steht dann `● Verbunden  Exit Schweiz  …  0:00:12  ↓ 1,2 MB/s ↑ 40 kB/s`.
4. `b` startet den Tor Browser über kaskades Tor. Andere Programme auf SOCKS `127.0.0.1:9250` oder den
   HTTP-Proxy `127.0.0.1:9252` stellen, oder mit `r` direkt über Tor starten (siehe [unten](#programme-über-tor-nutzen)).
5. Gefällt dir die Kombination: `p`, `s`, Namen eingeben, `Enter`. Ab jetzt lädt und verbindet `1` sie mit einem Tastendruck.

> [!NOTE]
> Die Oberfläche spricht Deutsch, Englisch, Spanisch und Französisch und richtet sich nach der Systemsprache (`LANG`).
> Umschalten unter Extras (`o` → `Sprache · Language`, wird gemerkt) oder für eine Sitzung mit `--lang de`.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/de/menu.png" alt="Rollen-Menü nach Klick auf Deutschland: als Entry, Middle oder Exit verwenden, nie verwenden"></td>
    <td width="50%"><img src="docs/screenshots/de/extras.png" alt="Extras-Dialog: Tor Browser, Programm über Tor, Geschwindigkeit, Länder sperren, Bridges, Auto-Neuverbinden, Benachrichtigungen, Routen-Timer, HTTP-Proxy, Farben, Sprache"></td>
  </tr>
  <tr>
    <td align="center">Land anklicken, Rolle wählen</td>
    <td align="center">Extras (<code>o</code>)</td>
  </tr>
</table>

<sub>Die Bilder zeigen Beispieldaten (`tools/screenshots.sh`); die IP-Adressen stammen aus den Dokumentationsnetzen (RFC 5737).</sub>

## Installation

Die Desktop-Version läuft unter Linux (x86_64 und 64-Bit-ARM); unter [macOS und Windows](#macos-und-windows-nur-tor) nur
mit Tor, ohne VPN. Fürs Handy siehe [Android-App](#android-app-vorschau).

### Paket für Debian und Ubuntu

Das `.deb` des neuesten Releases installieren:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb.sha256
sha256sum -c kaskade-x86_64-linux.deb.sha256
sudo apt install ./kaskade-x86_64-linux.deb
```

Das Paket enthält die statische Binärdatei, beide Manpages, die Tab-Vervollständigung und die systemd-Units
(nicht aktiviert); `apt` installiert `tor` gleich mit. Für ein Update das `.deb` des neuen Releases genauso
installieren. Für 64-Bit-ARM (z. B. Raspberry Pi 4/5) `x86_64` durch `aarch64` ersetzen. Die optionalen
Programme für VPN, Bridges und Tor Browser stehen [unten](#voraussetzungen-debianubuntu).

### RPM-Paket (Fedora, openSUSE)

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.rpm
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.rpm.sha256
sha256sum -c kaskade-x86_64-linux.rpm.sha256
sudo dnf install ./kaskade-x86_64-linux.rpm
```

Derselbe Inhalt wie im Debian-Paket; `dnf` installiert `tor` gleich mit (RHEL, Alma und Rocky Linux: aus
EPEL). Unter openSUSE: `sudo zypper install --allow-unsigned-rpm ./kaskade-x86_64-linux.rpm`. Für 64-Bit-ARM
`x86_64` durch `aarch64` ersetzen. Eine dnf-Paketquelle gibt es nicht: das RPM eines neuen Releases genauso
installieren.

### Fertige Binärdatei

Statische Binärdateien (musl) für Linux x86_64 und aarch64, ohne weitere Abhängigkeiten außer den
Programmen unten:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz.sha256
sha256sum -c kaskade-x86_64-linux.tar.gz.sha256
tar xzf kaskade-x86_64-linux.tar.gz
sudo install -m 755 kaskade-*-x86_64-linux/kaskade /usr/local/bin/
```

Für 64-Bit-ARM `x86_64` durch `aarch64` ersetzen. Im Archiv liegen auch die Manpages und die
Tab-Vervollständigung, siehe [unten](#manpage-und-tab-vervollständigung).

### Mit cargo

```bash
cargo install --locked kaskade
```

Braucht Rust 1.85 oder neuer und installiert nur die Binärdatei, nach `~/.cargo/bin`. Für `sudo kaskade` dann
`sudo ~/.cargo/bin/kaskade` aufrufen oder die Datei nach `/usr/local/bin` kopieren.

### Aus dem Quellcode

Braucht Rust 1.85 oder neuer (Debian 13: `sudo apt install cargo git`).

```bash
git clone https://github.com/ynb-apt/kaskade.git
cd kaskade
cargo build --release
./target/release/kaskade
```

### macOS und Windows (nur Tor)

Dort kann kaskade alles, was nur Tor braucht: Länder je Rolle, gesperrte Länder, Bridges, den HTTP-Proxy,
Tor Browser, Geschwindigkeitstest, Verbindungen, Profile und den Betrieb ohne Fenster. Das VPN vor Tor,
„Programm über Tor“ und Benachrichtigungen brauchen Linux (Netz-Namespaces, D-Bus); VPN-Configs im
Config-Ordner bleiben mit einem Hinweis unbenutzt. `sudo` ist nicht nötig.

**macOS** (eine Datei für Apple-Chips und Intel):

```bash
brew install tor
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-macos.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-macos.tar.gz.sha256
shasum -a 256 -c kaskade-macos.tar.gz.sha256
tar xzf kaskade-macos.tar.gz
sudo install -m 755 kaskade-*-macos/kaskade /usr/local/bin/
```

Die Datei ist nicht von Apple signiert: Mit dem Browser statt mit `curl` geladen, startet macOS sie erst nach
`xattr -d com.apple.quarantine kaskade`. `cargo install --locked kaskade` geht auch. Bridges nehmen
`lyrebird` aus dem Tor Browser in `/Applications`.

**Windows** (x86_64, Windows 10 oder 11; im Windows Terminal sieht die Karte am besten aus):

1. Das *Tor Expert Bundle* für Windows von [torproject.org/download/tor](https://www.torproject.org/download/tor/)
   laden und in einen Ordner ohne Leerzeichen entpacken, z. B. im Terminal: `mkdir C:\Tor` und
   `tar -xzf tor-expert-bundle-windows-x86_64-<Version>.tar.gz -C C:\Tor`.
2. `kaskade-x86_64-windows.zip` aus dem [neuesten Release](https://github.com/ynb-apt/kaskade/releases/latest)
   laden und `kaskade.exe` nach `C:\Tor\tor` legen, neben `tor.exe`.
3. `C:\Tor\tor\kaskade.exe` im Terminal starten.

Dort findet kaskade Tor, dessen GeoIP-Dateien für die Länder (`C:\Tor\data`) und die Bridge-Programme
(`C:\Tor\tor\pluggable_transports`; aus einem Pfad mit Leerzeichen kann Tor sie nicht starten). Einstellungen
liegen in `%USERPROFILE%\.config\kaskade`, Tors Daten in `%TEMP%\kaskade`. Die Datei ist nicht signiert, beim
ersten Start kann SmartScreen warnen. Das Fenster zu schließen beendet auch Tor.

### Voraussetzungen (Debian/Ubuntu)

```bash
sudo apt install tor                         # Pflicht
sudo apt install wireguard-tools             # nur für das VPN
sudo apt install openvpn                     # nur für OpenVPN-Configs
sudo apt install nftables                    # nur für „Programm über Tor“
sudo apt install obfs4proxy snowflake-client # nur für Bridges (obfs4 und meek, Snowflake)
sudo apt install torbrowser-launcher         # nur für den Tor Browser (einmal torbrowser-launcher starten)
sudo apt install libnotify-bin               # optional, für Benachrichtigungen (sonst gdbus, meist schon da)
sudo systemctl disable --now tor             # optional, der System-Tor wird nicht gebraucht
```

`MiddleNodes` gibt es ab Tor 0.4.3. Kennt deine Tor-Version die Option nicht
(`tor --list-torrc-options | grep MiddleNodes`), ist die Middle-Rolle ausgegraut und das Log sagt warum.

### Manpage und Tab-Vervollständigung

Das Debian-Paket installiert beides schon. Sonst aus dem entpackten Archiv oder dem Quellordner:

```bash
sudo install -Dm644 man/kaskade.1 /usr/local/share/man/man1/kaskade.1
sudo install -Dm644 man/de/kaskade.1 /usr/local/share/man/de/man1/kaskade.1
sudo install -Dm644 completions/kaskade.bash /usr/local/share/bash-completion/completions/kaskade
sudo install -Dm644 completions/_kaskade /usr/local/share/zsh/site-functions/_kaskade
```

Danach geht `man kaskade` (mit deutschem `LANG` auf Deutsch). bash und zsh ergänzen Optionen, Kartenstile,
Sprachen und die Namen deiner Profile (`kaskade --profile <Tab>`); vorher eine neue Shell öffnen.

### Downloads prüfen

GitHub Actions baut jede Datei eines Releases aus dem markierten Quellcode, und für jedes Archiv, jedes
Debian- und RPM-Paket und die Android-APK signiert GitHub eine Build-Attestierung (Sigstore). Mit der
[GitHub-CLI](https://cli.github.com) lässt sich prüfen, dass eine Datei aus dem Release-Workflow dieses Repos
stammt und danach nicht verändert wurde:

```bash
gh attestation verify kaskade-x86_64-linux.deb --repo ynb-apt/kaskade
```

Die Ausgabe nennt den Workflow und den Commit, der die Datei gebaut hat. Attestierungen gibt es ab Version 1.2.1.
`gh attestation` braucht die GitHub-CLI ab 2.49; Debian 13 bringt 2.46 mit, neuere Versionen gibt es auf
[cli.github.com](https://cli.github.com).

## Android-App (Vorschau)

kaskade läuft auch auf Android-Handys, als VPN-App ohne Root, zum Beispiel unter GrapheneOS. Sie schickt
den Verkehr aller Apps durch Tor und bietet dieselbe Wahl von Entry-, Middle-, Exit- und gesperrten
Ländern, auf einer Weltkarte zum Antippen und Zoomen. Änderungen gelten sofort. Bridges, WireGuard vor Tor,
Regeln für einzelne Apps und Profile gibt es auch.

<p align="center">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/1_connected.png" width="24%" alt="Verbunden: Status-Ring, Live-Verkehr, Pfad auf der Karte und als Kaskade">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/6_connecting.png" width="24%" alt="Verbinden: Tors Fortschritt">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/2_countries.png" width="24%" alt="Exit-Länder wählen, auf der Karte und in der Liste mit Relay-Zahlen">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/7_log.png" width="24%" alt="Protokoll mit dem Knopf für den Diagnosebericht">
</p>
<p align="center">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/4_bridges.png" width="24%" alt="Bridges: obfs4, Snowflake, meek oder eigene">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/8_wireguard.png" width="24%" alt="WireGuard vor Tor mit importierter Config">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/5_apps.png" width="24%" alt="Einzelne Apps von Tor ausnehmen">
  <img src="fastlane/metadata/android/de-DE/images/phoneScreenshots/3_profiles.png" width="24%" alt="Profile, austauschbar mit der Desktop-Version">
</p>

```
Android:        Apps ➜ VPN-Schnittstelle ➜ hev-socks5-tunnel ➜ Tor (in der App) ➜ [Bridge] / Entry ➜ Middle ➜ Exit
mit WireGuard:  Apps ➜ VPN-Schnittstelle ➜ hev-socks5-tunnel ➜ Tor ➜ wgsocks ➜ WireGuard-Server ➜ [Bridge] / Entry ➜ Middle ➜ Exit
```

### Installieren

Braucht Android 10 oder neuer. Kein Root und keine Google-Play-Dienste. Es gibt eine APK je Prozessor:
`kaskade-android-arm64.apk` für jedes aktuelle Handy, `kaskade-android-armv7.apk` für ältere 32-Bit-Handys und
`kaskade-android-x86_64.apk` für Chromebooks und Emulatoren.

- **Mit F-Droid** oder einem anderen F-Droid-Client wie Droid-ify (bringt Updates der regulären Releases):
  **[kaskade-Paketquelle hinzufügen](https://fdroid.link/#https://ynb-apt.github.io/kaskade/fdroid/repo?fingerprint=CA9EFFA0C571ED5764A0C3F99BB915A41D75519436CEF008C9D84B885657CC97)**
  öffnet eine Seite mit dem Knopf *Add to F-Droid* auf dem Handy und einem QR-Code zum Scannen mit F-Droid am
  Rechner. Von Hand diese Adresse in F-Droid unter *Einstellungen → Paketquellen* eintragen; am Fingerabdruck am
  Ende prüft F-Droid, dass die Paketquelle wirklich die von kaskade ist:

  ```
  https://ynb-apt.github.io/kaskade/fdroid/repo?fingerprint=CA9EFFA0C571ED5764A0C3F99BB915A41D75519436CEF008C9D84B885657CC97
  ```

  Die Paketquelle enthält dieselben APKs wie die Releases: bei 1.4.0 nur die für arm64, ab 1.5.0 alle drei.
- **Mit [Obtainium](https://obtainium.imranr.dev/)** (bringt Updates):
  **[kaskade zu Obtainium hinzufügen](https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22io.github.ynb_apt.kaskade%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Fynb-apt%2Fkaskade%22%2C%22author%22%3A%22ynb-apt%22%2C%22name%22%3A%22kaskade%22%2C%22additionalSettings%22%3A%22%7B%5C%22includePrereleases%5C%22%3Atrue%7D%22%7D)**
  öffnet Obtainium mit fertig eingerichtetem kaskade, samt Vorabversionen. Von Hand:
  `https://github.com/ynb-apt/kaskade` eintragen; mit *Include prereleases* kommen neue Versionen schon, während
  sie noch getestet werden.
- **Direkt:** die APK für dein Handy und die zugehörige `.sha256` aus dem
  [neuesten Release](https://github.com/ynb-apt/kaskade/releases/latest) laden, Prüfsumme prüfen und die APK auf
  dem Handy öffnen (einmalig die Installation aus Browser oder Dateimanager erlauben).

Signiert ist jede Version mit demselben Schlüssel, egal auf welchem Weg installiert, Updates überschreiben die App
also ohne Datenverlust. Zum Prüfen der Signatur, zum Beispiel mit
[AppVerifier](https://github.com/soupslurpr/AppVerifier), den SHA-256 des Signaturzertifikats vergleichen:

```
io.github.ynb_apt.kaskade
E1:1F:6D:E0:7C:DA:1B:74:9B:D5:8B:EC:7D:BC:A8:D4:CB:14:E6:3E:3C:98:FF:47:62:F7:C6:C6:D3:52:0D:46
```

`gh attestation verify kaskade-android-arm64.apk --repo ynb-apt/kaskade` prüft, wo die APK gebaut wurde. Ab 1.5.0
kannst du die APKs auch selbst nachbauen: `tools/android-reproduce.sh v1.5.0` baut die App aus dem Quelltext dieser
Version und vergleicht sie Byte für Byte mit dem Release; nur die Signatur darf sich unterscheiden. Nach jedem Release
macht ein zweiter Rechner bei GitHub dasselbe.

> [!TIP]
> In den Android-Einstellungen unter VPN kaskade als *durchgehend aktives VPN* einstellen und *Verbindungen
> ohne VPN blockieren* einschalten. Dann verlässt nichts am Tor vorbei das Handy, auch nicht, während Tor
> noch startet.

### Was die App kann

- **Status auf einen Blick:** ein Ring in den Rollenfarben, der sich beim Start von Tor füllt, das Exit-Land
  mit Flagge und die aktuelle Download- und Upload-Rate mit einer Kurve der letzten Minute.
- **Dein Pfad:** der aktuelle Circuit auf der Weltkarte und als Kaskade Du → Entry → Middle → Exit → Internet,
  mit Name, IP-Adresse und Land jedes Relays.
- **Länder pro Rolle:** auf der Karte antippen oder aus einer durchsuchbaren Liste mit Relay-Zahlen pro Rolle
  wählen. Vorlagen sperren die Five, Nine oder Fourteen Eyes. Unter 5 passenden Relays warnt die App, und
  *Auswahl* `●●○○○` zeigt, wie viel von Tors Kapazität zu deinen Ländern passt, wie in der
  [Desktop-Version](#funktionen).
- **Neue Identität** in der App und in der Benachrichtigung, die auch *Trennen* anbietet; eine **Schnellkachel**
  verbindet und trennt.
- **Exit-Prüfung** über check.torproject.org nach dem Verbinden und nach jeder Änderung, mit Warnung, wenn der
  Exit in keinem deiner Exit-Länder steht.
- **Bridges**, wo Tor gesperrt ist: die eingebauten obfs4-, Snowflake- und meek-Bridges der Desktop-Version
  oder eigene Zeilen, z. B. WebTunnel von [bridges.torproject.org](https://bridges.torproject.org).
- **WireGuard vor Tor:** eine WireGuard-Config deines VPN-Anbieters (Proton VPN, Mullvad, …) importieren. Tor
  verbindet sich dann darüber: Dein Netz sieht nur WireGuard, der Anbieter sieht Tor, aber nicht, was du tust.
  Zusammen mit einer Bridge sieht auch der Anbieter kein Tor. Die Config bleibt in der App und landet nie in einer
  Sicherung.
- **Apps:** einzelne Apps von Tor ausnehmen (z. B. Banking-Apps, die Tor sperren) oder nur gewählte durchschicken.
- **Exit-Land pro App (experimentell):** Eine einzelne App kann Tor in einem eigenen Land verlassen, z. B. der
  Browser in der Schweiz und alles andere wie sonst ([Grenzen](#grenzen)).
- **Profile** im Format der `profiles.conf` der Desktop-Version: zum Rechner teilen oder von dort einfügen.
- **Protokoll** dessen, was kaskade und Tor tun, mit Relay-Namen und Ländern, aber nie deiner IP-Adresse oder
  den besuchten Seiten. Ein Absturz steht dort beim nächsten Start.
- **Diagnosebericht** (*Protokoll → Diagnosebericht*): prüft Rechte, Länderwahl, Bridges und WireGuard ohne jede
  Verbindung ins Netz. Im Bericht stehen keine IP-Adressen, Schlüssel und Namen von Servern, Relays oder Apps, du
  kannst ihn also in ein Issue einfügen.
- Deutsch, Englisch, Spanisch, Französisch und Persisch, nach der Systemsprache (oder der App-Sprache in den
  Android-Einstellungen). Spanisch, Französisch und Persisch sind maschinell übersetzt,
  [Korrekturen](CONTRIBUTING.md#helping-without-code) sind willkommen. Die Lizenzen aller enthaltenen Bibliotheken
  stehen in der App.

### So funktioniert es

- Tor läuft in der App: [tor-android](https://github.com/guardianproject/tor-android) vom Guardian
  Project, dieselbe Bibliothek wie in Orbot. Nur Tors eigene Verbindungen gehen am VPN vorbei.
- [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) verbindet die VPN-Schnittstelle mit
  Tors SOCKS-Port. DNS bleibt im Tunnel: Namen löst das Exit-Relay auf, `.onion`-Adressen funktionieren.
- Für Apps mit eigenem Exit-Land fragt kaskade Android, zu welcher App eine Verbindung gehört, und lässt dasselbe
  Tor sie über ein bestimmtes Exit-Relay in diesem Land verlassen. Guards, Middle-Länder, Bridges und WireGuard
  bleiben, wie sie sind.
- IPv6 geht ebenfalls in den Tunnel. UDP außer DNS wird verworfen, weil Tor es nicht transportieren kann;
  die meisten Apps weichen auf TCP aus (QUIC → HTTPS), Sprach- und Videoanrufe über UDP gehen nicht.
- Bridges laufen in der App über [IPtProxy](https://github.com/tladesignz/IPtProxy) (Lyrebird und Snowflake,
  wie im Tor Browser).
- Android lässt nur ein VPN gleichzeitig zu, deshalb läuft auch WireGuard in der App: `wgsocks`
  (`android/wgsocks`, in Rust) ist WireGuard im Userspace ([boringtun](https://github.com/cloudflare/boringtun))
  mit eigenem TCP/IP-Stack ([smoltcp](https://github.com/smoltcp-rs/smoltcp)) und einem SOCKS5-Proxy davor, den
  Tor als `Socks5Proxy` nutzt; mit Bridges gehen stattdessen die Bridge-Verbindungen hindurch. Hostnamen werden im
  Tunnel aufgelöst. Ohne Handshake startet Tor gar nicht, verbindet sich also nie aus Versehen direkt,
  und der Proxy verlangt ein zufälliges Passwort, damit andere Apps auf dem Handy den Tunnel nicht nutzen können.

### Grenzen

Die App ist neu und viel weniger erprobt als [Orbot](https://orbot.app/) oder die Beta von
[Tor VPN](https://support.torproject.org/tor-vpn/) des Tor Project, verlass dich also nicht darauf, wenn
deine Sicherheit davon abhängt.

- **WireGuard**, mit und ohne Bridges, ist bisher am Rechner gegen WireGuard unter Linux und das echte Tor-Netz
  getestet, noch nicht auf einem Handy mit einem echten Anbieter. Nur normales WireGuard (kein AmneziaWG, kein
  OpenVPN).
- **Das Exit-Land pro App** ist experimentell und ebenfalls noch nicht auf einem Handy ausprobiert. Alle Apps mit
  demselben Land teilen sich ein Exit-Relay, das alle zehn Minuten wechselt; diese Verbindungen sind oft langsamer,
  weil manche einen Umweg über ein viertes Relay nehmen. Hat Tor in dem Land keinen passenden Exit, bekommt die App
  keine Verbindung statt einer aus einem anderen Land. Verbindungen zu reinen IPv6-Adressen werden abgelehnt, die
  Apps nehmen dann IPv4.
- Wie bei jedem VPN können Apps das Handy weiterhin auf anderen Wegen erkennen (Konten, Geräte-IDs). Und feste
  Länder machen dich leichter von anderen Tor-Nutzern unterscheidbar, siehe die
  [Datenschutz-Hinweise](#datenschutz-hinweise-zur-länderwahl).

Du hast ein Handy, einen VPN-Anbieter und zehn Minuten? [docs/testing.de.md](docs/testing.de.md) nennt, was noch
niemand ausprobiert hat.

## Bedienung

```bash
kaskade          # nur Tor, kein root nötig
sudo kaskade     # mit VPN (VPN und Netz-Namespaces brauchen root)
```

Für das VPN **mit `sudo`** starten (nicht aus einer root-Shell): Nur dann läuft Tor trotzdem als dein User.
Ohne root ist der VPN-Bereich ausgegraut.

| Option | Wirkung |
|---|---|
| `--configs <dir>` | VPN-Configs (Standard: `~/.config/kaskade`), siehe [VPN einrichten](#vpn-einrichten-optional) |
| `--socks-port <port>` | Tor-SOCKS-Port (Standard: 9250) |
| `--control-port <port>` | Tor-Control-Port (Standard: 9251) |
| `--http-port <port>` | HTTP-Proxy (Standard: SOCKS-Port + 2, also 9252; abschaltbar unter Extras) |
| `--tor-browser <ordner>` | Tor Browser dort statt an den üblichen Orten suchen |
| `--marker <stil>` | Kartenstil `braille` (Standard), `halfblock` oder `dot` |
| `--lang <de\|en\|es\|fr>` | Sprache für diese Sitzung (Standard: die Wahl aus den Extras, sonst die Systemsprache) |
| `--allow-tor-without-vpn` | Configs sind da, Tor soll trotzdem ohne VPN laufen |
| `-c`, `--connect` | gleich nach dem Start verbinden |
| `--profile <name\|nr>` | mit einem gespeicherten Profil starten und verbinden, z. B. `--profile "Schweiz raus"` oder `--profile 1` |
| `--entry`, `--middle`, `--exit <de,nl,…>` | mit diesen Ländern je Rolle starten statt mit der letzten Auswahl; Rollen ohne Angabe sind automatisch |
| `--exclude <de,nl,…>` | diese Länder nie benutzen |
| `--headless` | ohne Fenster laufen, z. B. als Dienst, siehe [Ohne Fenster](#ohne-fenster-headless) |
| `--user <name>` | als root gestartet: Tor und deine Dateien gehören diesem User wie unter `sudo` (für den Dienst) |
| `--setup-mullvad` | Mullvad einrichten und beenden, siehe [Mullvad](#mullvad) |
| `--countries <de,ch,…>` | mit `--setup-mullvad`: nur diese Länder (Standard: alle) |
| `--per-country <n>` | mit `--setup-mullvad`: Server je Land (Standard: 2, `0` = alle) |
| `--doctor` | Tor, Bridges, VPN und Rechte prüfen und einen Bericht für Fehlermeldungen ausgeben (ohne IP-Adressen, Schlüssel und Namen; ohne Verbindung ins Netz), mit VPN: `sudo kaskade --doctor` |
| `-V`, `--version` | Version anzeigen |

Ein unbekanntes Profil bricht vor dem Start ab und listet die vorhandenen auf.

### Das Fenster

Oben die Statuszeile (`● Verbunden  Exit Schweiz  VPN ● NL (proton)  SOCKS 127.0.0.1:9250 · HTTP :9252  0:12:34  ↓ … ↑ …`,
bei Abbruch `⟳ Neu in 5 s`), links die Karte, rechts **Profile** (die ersten neun, aktives mit `●`),
**Tor-Rollen** (Chips, gesperrte Länder in der Zeile `Nie`, der Spielraum in der Zeile `Auswahl`, Hinweise),
**Land** (Relays, Guards, Exits und
Anteil an der Exit-Kapazität des gehoverten oder gewählten Landes; fällt in kleinen Fenstern weg) und
**VPN** (eine Zeile, aufklappbar). Darunter die Live-Route, die Buttons und das Log. Alle Grenzen dazwischen
lassen sich mit der Maus verschieben; wird das Terminal kleiner, schrumpfen die Bereiche von selbst (Karte
und Tor-Rollen behalten ihr Minimum).

### Tasten und Maus

Die Taste `?` zeigt alles in der TUI.

| Taste | Aktion |
|---|---|
| `c` / `d` | verbinden (bzw. VPN-Wechsel übernehmen) / alles trennen |
| `1`–`9` | Profil laden und verbinden |
| `p` | Profile: laden (`Enter`, `1`–`9`), speichern (`s`), löschen (`Entf`, zweimal) |
| `/` | Land suchen (Name in deiner Sprache, auf Deutsch oder Englisch, ISO-Code, `holland`, `england`, …) |
| `o` | Extras (Tor Browser, Programm über Tor, Tempo, Länder sperren, Bridges, …) |
| `b` / `r` / `t` | Tor Browser starten / Programm über Tor starten / Geschwindigkeit testen |
| `Tab` / `Shift+Tab` | nächstes / voriges Relay-Land (nach Relay-Zahl sortiert) |
| `Enter` / `Leertaste` | Rollen-Menü für das Land |
| im Menü `↑↓` `Enter`, `e` `m` `x`, `n`, `r`, `Esc` | wählen; Entry/Middle/Exit umschalten; nie verwenden; Entfernen; Abbrechen |
| `Entf` | Land aus allen Rollen nehmen |
| `a` | alle Rollen auf automatisch |
| Pfeile, `+` `-` | Karte verschieben / zoomen |
| `0` / `w` | Europa / Weltansicht |
| `m` | Kartenstil Braille → HalfBlock → Dot |
| `n` / `i` | neue Tor-Route / Exit und IP jetzt prüfen |
| `h` | Verbindungen: Circuits, Ziele, Relay-Details, Routenverlauf |
| `s` / `v` | nächster VPN-Server über alle Anbieter (inkl. „ohne VPN“) / VPN-Liste aufklappen |
| `l` | Log ein-/ausklappen (Standard: 3 Zeilen) |
| `q` | Beenden: trennt Tor und VPN |

| Maus | Aktion |
|---|---|
| Klick auf Land | Rollen-Menü an der Klickstelle |
| Klick auf Chip (`DE ×`) | Land aus dieser Rolle entfernen; in der Zeile `Nie`: wieder zulassen |
| Maus über Land | voller Ländername auf der Karte, Info im Seitenpanel |
| Ziehen / Scrollrad | Karte verschieben / zoomen |
| Rand ziehen | Bereich vergrößern/verkleinern: Karte \| Seitenpanel, Oberkante Log, Grenzen im Seitenpanel (wird gemerkt). Der Rand unter der Maus leuchtet gelb |
| Doppelklick auf einen Rand | diese Grenze zurück auf Standard |
| Klick auf `○ Getrennt` / `● Verbunden` | verbinden / trennen |
| Klick auf ein Profil im Panel | Profil laden und verbinden |
| Klick auf die Route | Verbindungen (wie `h`) |
| Klick auf Buttons, Log-Titel, VPN-Titel | Aktion, Log oder VPN ein-/ausklappen |
| in Dialogen: Klick auf Zeile, `✕`, daneben | wählen; löschen (zweimal) bzw. schließen; schließen |

### Was kaskade sich merkt

Kleine Textdateien in `~/.config/kaskade/`. Unter `sudo` gehören sie trotzdem dir.

- **`ui.toml`:** Kartenstil (`m`), zuletzt genutzte Länder (auch gesperrte, `exclude`) und VPN-Server, gezogene Größen
  (`panel_breite`, `log_hoehe`, `profile_hoehe`, `land_hoehe`, `vpn_hoehe`; fehlt ein Wert, gilt der Standard)
  und die Extras (`bridges = "aus|obfs4|snowflake|meek|eigene"`, `auto_neu_verbinden = "an"`,
  `benachrichtigungen = "an"`, `neue_route_min = 0`, `http_proxy = "an"`, `programm = "…"` = zuletzt über Tor
  gestartetes Programm; `farben = "dunkel|hell|ohne"` und `sprache = "de|en"` nur, wenn in den Extras gewählt).
  Schlüssel und Werte bleiben auch bei englischer Oberfläche deutsch. `--marker` und `--lang` überschreiben
  Stil bzw. Sprache für einen Start. „Ohne VPN“ wird bewusst *nicht* gemerkt: Beim nächsten Start ist wieder
  ein VPN-Server vorgewählt, damit Tor nicht versehentlich ohne VPN startet.
- **`profiles.conf`:** ein Abschnitt pro Profil, auch von Hand bearbeitbar:

```ini
[Schweiz raus]
entry =
middle =
exit = ch, at
exclude = us, gb, ca, au, nz
vpn = proton/NL-FREE-12
bridges = snowflake
neue_route_min = 10
```

`vpn = aus` heißt ohne VPN. Fehlt die Zeile, lässt das Profil das VPN, wie es ist. Genauso bei `bridges`
(steht nur drin, wenn beim Speichern Bridges an waren) und `neue_route_min` (Routen-Timer, `0` = aus). Länder sind
ISO-Codes (`uk` geht auch). `exclude` (Länder, die nie verwendet werden) darf fehlen. Unbekanntes
wird beim Lesen ignoriert.

- **`bridges.txt`** (nur für Bridges „eigene“): eine Bridge pro Zeile, wie von bridges.torproject.org.

Die Relay-Zahlen landen in `~/.cache/kaskade/relays.tsv`, damit die Karte beim nächsten Start sofort stimmt.

### Ohne Fenster (headless)

Für einen Server, einen Raspberry Pi oder als Dienst im Hintergrund: `kaskade --headless` verbindet sofort
und schreibt sein Log auf die Standardausgabe. Dahinter steckt dieselbe Logik wie in der TUI
(Auto-Neuverbinden, Routen-Timer, Exit-Prüfung, VPN-Wächter), nur ohne Fenster.

```bash
kaskade --headless --exit ch,at --exclude ru       # nur Tor
sudo kaskade --headless --profile "Schweiz raus"   # mit VPN
```

Die Länder kommen aus `--profile`, aus `--entry`/`--middle`/`--exit`/`--exclude` oder aus der letzten
Auswahl in der TUI, der VPN-Server aus dem Profil oder der letzten Auswahl. `SIGTERM` oder `Strg+C` trennt
Tor und VPN sauber, `SIGUSR1` holt eine neue Route. Ein Start, der so nicht klappen kann (Tor fehlt,
VPN-Configs ohne root, kein VPN-Server gewählt), endet sofort mit Status 2.

Das Debian- und das AUR-Paket bringen zwei systemd-Units mit (für andere Installationen liegen sie in
[`systemd/`](systemd)):

```bash
sudo systemctl enable --now kaskade@$USER   # mit VPN; Tor und deine Dateien bleiben deine
systemctl --user enable --now kaskade       # nur Tor, ohne root
journalctl -u kaskade@$USER -f              # das Log, mit Prioritäten
sudo systemctl kill -s USR1 kaskade@$USER   # neue Route
```

Der User-Dienst läuft nur, solange du angemeldet bist, außer du rufst einmal `loginctl enable-linger $USER`
auf. Für andere Optionen `ExecStart` mit `sudo systemctl edit kaskade@$USER` ändern; mit cargo installiert
ist der Pfad `~/.cargo/bin/kaskade`.

SOCKS- und HTTP-Port lauschen nur auf `127.0.0.1`. Von einem anderen Gerät aus tunnelst du sie über SSH,
statt sie fürs Netz zu öffnen:

```bash
ssh -N -L 9250:127.0.0.1:9250 pi@raspberrypi   # auf dem anderen Gerät, dann SOCKS 127.0.0.1:9250
```

Ohne Fenster schreibt kaskade keine Routen ins Log: Sonst läge dein Guard dauerhaft im Journal.

## Funktionen

- **Rollen pro Land:** Klick auf ein Land öffnet ein Menü direkt an der Klickstelle:
  `Als Entry (Guard)` · `Als Middle` · `Als Exit` · `Nie verwenden` · `Entfernen` · `Abbrechen`.
  Pro Rolle gehen mehrere Länder, zum Beispiel Exit = {DE, NL, CH}. Keine Auswahl heißt automatisch.
  „Nie verwenden“ sperrt das Land für alle Rollen (`ExcludeNodes`); auf der Karte ist es dann ein rotes `×`,
  in Tor-Rollen steht es in der Zeile `Nie`.
  Hat ein Land für eine Rolle keine Relays, ist der Eintrag ausgegraut und nennt den Grund.
- **Live, ohne Neustart:** Jede Änderung geht als ein `SETCONF EntryNodes=… MiddleNodes=… ExitNodes=… ExcludeNodes=… StrictNodes=…`
  an den Control-Port. Danach schließt kaskade alle bestehenden Circuits für normalen Verkehr
  (`GENERAL` und Conflux) und schickt `SIGNAL NEWNYM`. Ohne das Schließen würde Tor alte Circuits
  weiterbenutzen, und neue Verbindungen liefen noch eine Weile über die alten Länder (NEWNYM ist auf
  einmal pro 10 s gedrosselt). Laufende Downloads brechen beim Wechsel ab, Onion-Dienste nicht.
- **Automatische Prüfung:** Nach dem Start, nach jedem Rollenwechsel und nach `n` fragt kaskade über den
  SOCKS-Port `check.torproject.org` und bestimmt das Land der Exit-IP mit Tors eigener GeoIP-Datenbank.
  Die Route-Zeile zeigt dann zum Beispiel
  `✓ über Tor, Exit 185.220.101.28 (Deutschland) passt zur Auswahl · ✓ Route passt zur Auswahl`.
  Passt etwas nicht, steht dort ein rotes `✗`, liegt ein Hop noch in einem gesperrten Land, ein gelber Hinweis.
  `i` prüft sofort noch einmal und zeigt zusätzlich deine IP ohne Tor.
- **Echte Relay-Daten:** Nach dem Bootstrap liest kaskade den Tor-Konsens (`GETINFO ns/all` + `ip-to-country`)
  und zählt pro Land Relays, Guards, Exits und die Bandbreite laut Konsens (`w Bandwidth=`). Der Land-Kasten
  zeigt, welchen Anteil der Exit-Kapazität ein Land hat, ein größerer Kasten die schnellsten Exit-Länder
  (anklickbar). Die Karte zeigt jedes Land, in dem es Relays gibt.
- **Wie viel Auswahl bleibt:** `Auswahl ●●○○○ 1 von 120 Wegen` zeigt, wie viele der Wege, die Tor sonst nähme, noch
  zu deinen Ländern passen, und jede Rolle nennt ihren Anteil an Tors Kapazität. Je weniger übrig bleiben, desto
  leichter bist du zu unterscheiden; kaskade nennt dann die Rolle, die am stärksten einengt. Ein grobes Maß:
  Relay-Familien, benachbarte Netze und Tors genaue Gewichte fehlen darin.
- **Verbindungen (`h`):** welches Ziel über welchen Circuit läuft (beim Tor Browser auch die Website, die es
  geöffnet hat), wie alt jeder Circuit ist und seine Relays im Detail: Land, IP, Flags, Anteil am
  Bandbreiten-Gewicht des Netzes, Größe der Familie, Exit-Ports und Fingerprint. Ein zweiter Reiter zeigt die
  Routen dieser Sitzung. Nichts davon landet auf der Festplatte.
- **Profile:** Eine Kombination aus Entry-, Middle- und Exit-Ländern (plus VPN-Server, Bridges und
  Routen-Timer) unter einem Namen speichern. Die ersten neun stehen im Seitenpanel und laden mit `1`–`9`
  oder per Klick, inklusive Verbinden. Läuft Tor schon, wird live umgestellt ([Format](#was-kaskade-sich-merkt)).
  Bridges merkt sich ein Profil nur, wenn sie an sind: Laden schaltet sie so nie unbemerkt ab.
- **Ländersuche:** `/` und ein paar Buchstaben: der Name in deiner Sprache, auf Deutsch oder Englisch, ISO-Code
  oder Umgangssprache (`holland`, `england`, `amerika`), Umlaute egal (`osterreich`). Treffer
  zeigen Relays und Exits. `Enter` öffnet das Rollen-Menü, Exit ist vorausgewählt.
- **Status wie bei einer VPN-App:** `● Verbunden` / `◐ Verbinde 45 %` / `○ Getrennt` (anklickbar zum
  Verbinden und Trennen), dazu das echte Exit-Land, VPN, SOCKS-Adresse, Verbindungsdauer und
  aktuelle Datenrate über Tor.
- **Karte:** Küsten und Landesgrenzen als durchgehende Linien (Natural Earth 1:50m), ab Europa-Zoom mit
  dezenten Ländercodes. Start auf Europa, `w` für die Welt. Zeichenstil Braille (Standard, feinste Linien),
  HalfBlock oder Dot, umschaltbar mit `m`. Gewählte Länder sind nach Rolle eingefärbt.
- **Route mit Pfeilen:** Jede Etappe der Live-Route (Guard → Middle → Exit) ist ein leicht gebogener Bogen
  in der Farbe ihres Ziels, mit Richtungspfeilen (`→ ↗ ↑ …`) darauf. Hop-Tags markieren die Stationen
  (`G·M`, wenn zwei Hops im selben Land liegen), Hops außerhalb des Ausschnitts erscheinen als Pfeil am Kartenrand.
- **VPN optional und nur für Tor:** Ohne Configs startet Tor direkt. Mit Configs gilt die feste
  Reihenfolge „erst VPN, dann Tor“. Tor läuft dann in einem eigenen Netz-Namespace, dessen einziger
  Weg nach draußen das VPN ist (harter Kill Switch). Alle anderen Programme bleiben direkt.
- **Eigene Tor-Instanz** (SOCKS `127.0.0.1:9250`, HTTP-Proxy `127.0.0.1:9252`). Sie läuft als dein User, nie
  als root, und beendet sich mit kaskade (`__OwningControllerProcess`).
- **Merkt sich die letzte Auswahl:** Länder, VPN-Server, Kartenstil, Aufteilung und Extras sind beim nächsten
  Start wieder da.
- **Deutsch, Englisch, Spanisch und Französisch:** Oberfläche, Log und Fehlermeldungen, samt Ländernamen und
  Zahlenformat. Spanisch und Französisch sind maschinell übersetzt,
  [Korrekturen](CONTRIBUTING.md#helping-without-code) sind willkommen.
- **Diagnosebericht:** `kaskade --doctor` prüft Tor, Bridges, VPN-Configs, Rechte und Ports und sagt, was nicht
  stimmt. Dabei geht nichts ins Netz, und im Bericht fehlen IP-Adressen, Schlüssel und Namen, du kannst ihn also
  in ein Issue einfügen.
- **Benachrichtigungen:** eine Desktop-Meldung, wenn die Verbindung abbricht, das VPN ausfällt (Kill Switch),
  der Exit im falschen Land liegt und wenn alles wieder steht. Gesendet mit `notify-send` oder, falls das
  fehlt, mit `gdbus`; unter `sudo` als dein User. In den Extras abschaltbar.
- **Tor-Version im Blick:** Nach dem Verbinden fragt kaskade Tor, ob das Tor-Netz seine Version noch empfiehlt,
  und warnt im Log, wenn sie alt oder veraltet ist.
- **Helle Terminals und `NO_COLOR`:** Extras → Farben schaltet zwischen dunkel, hell und ohne Farben.
  Ohne eigene Wahl richtet sich kaskade nach [`NO_COLOR`](https://no-color.org).
- **Ohne Fenster:** `--headless` für Server und den Raspberry Pi, mit systemd-Units
  ([Details](#ohne-fenster-headless)).
- **Manpage und Tab-Vervollständigung** für bash und zsh, auch für die Namen deiner Profile
  ([Installation](#manpage-und-tab-vervollständigung)).

<p align="center"><img src="docs/screenshots/de/light.png" width="80%" alt="kaskade im hellen Farbschema"></p>

## Extras (`o`)

Ein Dialog für alles, was über „Länder wählen und verbinden“ hinausgeht. `↑↓` wählt, `Enter` oder Klick
startet bzw. schaltet weiter, `←→` schaltet Werte vor und zurück. Einstellungen landen in `~/.config/kaskade/ui.toml`.

| Zeile | Taste | Was passiert |
|---|---|---|
| Tor Browser starten | `b` | startet deinen Tor Browser mit kaskades Tor statt seinem eigenen ([Details](#programme-über-tor-nutzen)) |
| Programm über Tor starten … | `r` | fragt nach einem Befehl (z. B. `thunderbird`) und startet ihn in einem Netz, das nur Tor kennt (braucht `sudo`) |
| Geschwindigkeit testen | `t` | lädt 10 s über die aktuelle Route, zeigt Mbit/s im Route-Titel und die Zeit bis zum ersten Byte im Log |
| Länder sperren | | aus → Five Eyes → Nine Eyes → Fourteen Eyes → aus. Gewählte Länder aus der Vorlage fallen aus ihren Rollen (das Log sagt welche) |
| Bridges | | aus → obfs4 → Snowflake → meek → eigene (`bridges.txt`); startet Tor neu |
| Auto-Neuverbinden | | an (Standard): Bricht Tor oder das VPN ab, verbindet kaskade nach 5, 10, 20, 40, dann alle 60 s neu. `d` bricht ab |
| Benachrichtigungen | | an (Standard): Desktop-Meldung bei Abbruch, VPN-Ausfall, falschem Exit und wenn die Verbindung wieder steht; beim Einschalten kommt eine Probemeldung |
| Neue Route alle | | aus / 10 / 30 / 60 Min.: wie `n`, laufende Verbindungen bleiben |
| HTTP-Proxy | | an (Standard) / aus; startet Tor neu |
| Farben | | dunkel / hell / ohne Farben; ohne Wahl gilt `NO_COLOR` |
| Sprache · Language | | Deutsch / English / Español / Français, gilt sofort und wird gemerkt |

**Länder sperren** setzt `ExcludeNodes` mit `StrictNodes 1`: Tor nutzt dort dann keine Relays, in keiner Rolle,
auch nicht für interne Circuits. Five Eyes = US, GB, CA, AU, NZ; Nine Eyes zusätzlich DK, FR, NL, NO;
Fourteen Eyes zusätzlich DE, BE, IT, ES, SE. Tor sperrt dann von sich aus auch Relays ohne bekanntes Land
(`GeoIPExcludeUnknown auto`, im Control-Port als `{??}` zu sehen). Bleibt zu wenig Exit-Kapazität übrig
(unter 50 %), warnt kaskade. Einzelne Länder sperrst du über das Rollen-Menü (`Nie verwenden`, Taste `n`).

**Bridges** verstecken, dass du Tor nutzt, und helfen gegen Tor-Sperren. Die eingebauten obfs4-, Snowflake-
und meek-Bridges sind dieselben wie im Tor Browser (`rdsys-admin`, `conf/builtin.json`, zuletzt verglichen mit
Commit `27a788f1`). meek läuft über ein CDN: langsam, aber der letzte Ausweg, wenn obfs4 und Snowflake gesperrt
sind (braucht `obfs4proxy`). Eigene Bridges (z. B. von <https://bridges.torproject.org>) kommen zeilenweise in
`~/.config/kaskade/bridges.txt`, mit oder ohne `Bridge` davor; `#` leitet Kommentare ein. Mit Bridges ist
die Bridge der Einstieg: Entry-Länder gelten dann nicht (das Menü graut sie aus), in der Route heißt der
erste Hop `Bridge`. Fehlt das Programm für einen Transport, sagt das Log, welches Paket fehlt; Tor läuft
dann unverändert weiter. Bridges und VPN gehen auch zusammen (Bridge-Verbindung durchs VPN).
Gesperrte Länder gelten auch für Bridges: Tor lässt eine Bridge in einem gesperrten Land aus.

**WebTunnel**-Bridges sehen aus wie gewöhnliches HTTPS. Eingebaute gibt es keine: Das Tor-Projekt verteilt sie
einzeln, damit Zensoren sie nicht als Liste sammeln können. Auf <https://bridges.torproject.org> welche holen
(WebTunnel wählen), in `bridges.txt` eintragen und Bridges → eigene wählen. Sie brauchen `webtunnel-client`
(`sudo apt install webtunnel`, ab Debian 14) oder `lyrebird`; kaskade nimmt auch das `lyrebird` aus dem
Tor Browser, für alle Transporte.

**Geschwindigkeit** misst gegen `speed.cloudflare.com` (Ersatz: `fsn1-speed.hetzner.com`), über den
SOCKS-Port, also über dieselbe Route wie deine Programme. Tor-Routen schwanken stark; `n` und neu messen
zeigt, wie sehr.

## Datenschutz-Hinweise zur Länderwahl

> [!IMPORTANT]
> Das Tor-Projekt rät generell davon ab, Relay-Länder einzuschränken: Eine kleinere Auswahl an Relays macht
> dich leichter herauszufiltern. kaskade ist für Leute gedacht, die wissen, warum sie es wollen, zum Beispiel
> um Relays in bestimmten Ländern aus ihren Circuits herauszuhalten, für Geo-Tests oder um zu verstehen, wie
> Tor Verkehr leitet. Es ist **nicht** anonymer als der Tor Browser allein.

kaskade zeigt diese Hinweise kurz im Rollen-Bereich an:

- **Entry-Länder festlegen ersetzt deine Guards.** Tor hält sonst über Monate dieselben wenigen, zufällig
  gewählten Guards. Feste Entry-Länder machen dich leichter wiedererkennbar (Fingerprinting) und verkleinern
  die Menge, in der du dich versteckst. Nur nutzen, wenn du genau weißt, warum.
- **Entry und Exit im selben Land:** Ein Beobachter in einem Land sieht dann Anfang und Ende deiner Verbindung.
  kaskade warnt bei gleicher Länderwahl und, für die Live-Route, wenn Guard und Exit in derselben /16 liegen.
- **Zu wenige Relays:** Unter 5 passenden Relays (z. B. Exits) pro Rolle warnt kaskade. Mit sehr wenigen
  Kandidaten baut Tor eventuell gar keinen Circuit. Die Zeile `Auswahl` warnt früher, sobald nur noch wenige von
  Tors üblichen Wegen übrig sind.
- Ein festes Exit-Land ist gut für Geo-Unblocking, nicht für maximale Anonymität.
- `StrictNodes 1` wird gesetzt, sobald eine Rolle festgelegt oder ein Land gesperrt ist. Laut `man tor` wirkt es
  vor allem auf `ExcludeNodes`: Mit `StrictNodes 1` nutzt Tor gesperrte Länder auch dann nicht, wenn ein
  Onion-Dienst oder ein Verzeichnis-Abruf es sonst erfordern würde (das kann einzelne Verbindungen scheitern
  lassen). `EntryNodes`, `MiddleNodes` und `ExitNodes` hält Tor für normale Circuits ohnehin ein.
- **Länder sperren ist kein Schutz vor Geheimdiensten an sich.** Der Verkehr kann trotzdem durch die Netze
  dieser Länder laufen (Unterseekabel, Transit). Es verhindert nur, dass Relays dort Teil deiner Route sind.

## VPN einrichten (optional)

Mit VPN sieht dein ISP nur eine Verbindung zum VPN-Server, nicht dass du Tor nutzt. Der Tor-Guard
sieht die IP des VPN-Servers statt deiner. Reihenfolge: **Du → VPN → Guard → Middle → Exit**.

Das VPN gilt **nur für Tor**:

- kaskade legt das VPN-Interface `kas0` an und schiebt es in einen eigenen Netz-Namespace
  `kaskade`. Dort ist `kas0` neben `lo` das einzige Interface und die einzige Route.
- Tor läuft in diesem Namespace. Ohne VPN hat er dort **gar keinen Weg ins Netz**: ein harter
  Kill Switch, ganz ohne Firewall-Regeln.
- SOCKS- und Control-Port bleiben trotzdem unter `127.0.0.1:9250`/`9251` erreichbar. Tor lauscht
  im Namespace auf Unix-Sockets, und kaskade leitet die gewohnten Ports dorthin weiter.
- Am restlichen System ändert sich nichts: keine Routing-Regeln, kein DNS, keine Firewall. Browser,
  Updates & Co. gehen weiter direkt raus.

kaskade unterscheidet drei Arten von Configs am Inhalt:

| Art | Dateien | Braucht | Wofür |
|---|---|---|---|
| WireGuard | `*.conf` | `wireguard-tools` | der Normalfall: schnell und einfach (Mullvad, Proton, die meisten Anbieter) |
| AmneziaWG | `*.conf` mit `Jc`, `S1`, `H1` … | AmneziaWG-Kernel-Modul, `amneziawg-tools` | Netze, die WireGuard erkennen und sperren |
| OpenVPN | `*.ovpn` | `openvpn` | Anbieter ohne WireGuard-Configs |

```
~/.config/kaskade/
├── mullvad/
│   ├── de-fra-wg-001.conf
│   └── ch-zrh-wg-001.conf
├── proton/
│   ├── NL-FREE-12.conf
│   └── laptop.conf          ← Name egal, das Land steht in der Config
└── arbeit/
    ├── se-sto.ovpn          ← OpenVPN
    └── auth.txt             ← Zugangsdaten dazu: Benutzername und Passwort, je eine Zeile
```

Jeder Unterordner ist ein Anbieter. Die Dateien enthalten deinen Private Key oder deine Zugangsdaten,
deshalb `chmod 600 ~/.config/kaskade/*/*`.

### Proton VPN (geht auch mit dem kostenlosen Konto)

1. Auf <https://account.protonvpn.com> anmelden → **Downloads** → **WireGuard-Konfiguration**.
2. Einen Namen eingeben (z. B. `kaskade`), Plattform **GNU/Linux**, einen Server wählen.
   Im Free-Konto stehen nur die kostenlosen Server zur Wahl.
3. **Erstellen**, dann **Herunterladen**. Für mehrere Server: Schritt 2–3 wiederholen.
   Eine Config pro Server geht leider nicht anders: Protons Serverliste mit den Server-Schlüsseln
   gibt es nur nach dem Login, und eine WireGuard-Config kann nur einen Server als Ziel haben.
   Zwei, drei Server reichen meist.
4. Dateien ablegen:
   ```bash
   mkdir -p ~/.config/kaskade/proton
   mv ~/Downloads/*.conf ~/.config/kaskade/proton/
   chmod 600 ~/.config/kaskade/proton/*.conf
   ```
5. `sudo kaskade` starten (WireGuard braucht root, Tor läuft trotzdem als dein User), dann klappt `v` den
   VPN-Bereich auf, `s` wählt den Server, `c` verbindet.

Free-Konten erlauben **eine** gleichzeitige Verbindung. Läuft die Proton-App auf einem anderen
Gerät, kann der Server die Verbindung ablehnen.

### Mullvad

Am schnellsten geht es mit einem Befehl (ohne `sudo`):

```bash
kaskade --setup-mullvad
```

kaskade fragt nach deiner Kontonummer (unsichtbar beim Tippen), erzeugt einen WireGuard-Schlüssel, meldet
ihn bei Mullvad an und schreibt je Server eine Config nach `~/.config/kaskade/mullvad/`: standardmäßig zwei
pro Land, verteilt auf verschiedene Städte. `--countries de,ch,se` beschränkt die Länder, `--per-country 0`
nimmt alle Server. Ein erneuter Aufruf frischt die Liste auf: kaskade behält den Schlüssel, Mullvad zählt
also kein weiteres Gerät, und ersetzt nur Configs, die es selbst geschrieben hat. Die Kontonummer geht nur an
`api.mullvad.net` (direkt, nicht über Tor) und wird nicht gespeichert.

Von Hand: Account → WireGuard-Konfiguration → Linux → Server wählen, ZIP herunterladen und nach
`~/.config/kaskade/mullvad/` entpacken. Die Dateinamen passen bereits.

### Andere Anbieter

Jeder Anbieter mit WireGuard-Configs für Linux funktioniert genauso: ein Ordner je Anbieter, eine `.conf`
je Server, `chmod 600`. Steht beim `Endpoint` ein Hostname statt einer IP, den Ländercode an den Anfang des
Dateinamens schreiben (z. B. `us-tx1.conf`), sonst erkennt kaskade das Land nicht. Wo es die Configs gibt
(Stand Dezember 2026):

- **IVPN:** Einen Generator gibt es nicht, den Schlüssel erzeugst du selbst.
  `umask 077; wg genkey > ivpn.key; wg pubkey < ivpn.key` zeigt den öffentlichen Schlüssel. Den unter
  Client Area → VPN Accounts → WireGuard → Key Management → Add New Key eintragen; IVPN zeigt dann deine
  Adresse. Die Config schreibst du mit dieser Adresse und Schlüssel und Host eines Servers aus IVPNs Serverliste:
  ```ini
  [Interface]
  PrivateKey = <Inhalt von ivpn.key>
  Address = <deine Adresse von IVPN>
  DNS = 172.16.0.1

  [Peer]
  PublicKey = <Schlüssel des Servers>
  Endpoint = us-tx1.wg.ivpn.net:2049
  AllowedIPs = 0.0.0.0/0, ::/0
  ```
- **AirVPN:** Client Area → Config Generator, WireGuard und Linux wählen. Jede aktive Verbindung zählt
  zum Limit deines Tarifs.
- **Windscribe:** My Account → Config Generator, WireGuard wählen.
- **Nur OpenVPN-Configs?** Siehe den nächsten Abschnitt.

### OpenVPN und AmneziaWG

**OpenVPN** ist für Anbieter ohne WireGuard-Configs. Die `.ovpn`-Dateien kommen wie oben in einen
Anbieter-Ordner. Will eine Config Zugangsdaten (`auth-user-pass`), Benutzername und Passwort daneben in
`auth.txt` schreiben, je eine Zeile, und `chmod 600`. kaskade startet `openvpn` selbst:

- mit einer bereinigten Kopie der Config: Befehle und Plugins (`up`, `down`, `plugin` …) fliegen raus, weil
  sie als root liefen, ebenso alles, was kaskade selbst einrichtet (Gerät, Routen, DNS, Protokoll);
- OpenVPN bleibt im normalen Netz, dort liegt seine Verbindung zum Server. Sein tun-Gerät `kas0` wandert in
  den Namespace, sobald es existiert. Der Kill Switch ist also derselbe wie bei WireGuard;
- kaskade wartet bis zu 30 s auf die Verbindung und prüft danach alle 15 s, ob noch Daten vom Server kommen.
  OpenVPNs Protokoll liegt in `/run/kaskade/openvpn.log`.

Es gehen nur Configs mit `dev tun`, nicht `tap`.

**AmneziaWG** ist WireGuard mit Verschleierung für Netze, die WireGuard erkennen und sperren. kaskade
erkennt solche Configs an `Jc`, `S1`, `H1` und Co. und nimmt `awg` statt `wg`. Nötig sind das
AmneziaWG-Kernel-Modul (z. B. Paket `amneziawg` aus dem Amnezia-PPA, `amneziawg-dkms` unter Fedora) und
`amneziawg-tools`. Die Userspace-Variante `amneziawg-go` wird nicht unterstützt.

Beides ist neu in 1.4.0 und bisher nur mit Unit-Tests abgedeckt, nicht mit echten Servern ausprobiert.
Berichte sind willkommen.

### Was kaskade prüft

- **Land des Servers:** zuerst Protons Servername in der Config (`# NL-FREE#12`), dann der
  Dateiname (Großbuchstaben-Codes zuerst: in `my-laptop-NL-…` gilt NL, nicht Malaysia), zuletzt
  der Standort der Server-IP laut Tors GeoIP-Datenbank.
- **Vollständiger Tunnel:** Configs ohne `AllowedIPs = 0.0.0.0/0` werden übersprungen. Sonst käme
  Tor nicht zu allen Relays. Unvollständige Configs ebenso.
- **Handshake:** WireGuard meldet beim Einrichten auch Erfolg, wenn der Server nie antwortet.
  kaskade wartet deshalb bis zu 10 s auf den ersten Handshake. Kommt keiner, wird das VPN wieder
  abgebaut und Tor startet nicht (Log: „Keine Antwort vom VPN-Server …“). Dann einen anderen
  Server wählen. Während der Verbindung prüft kaskade alle 15 s, ob der Server noch antwortet.
- **Nicht übernommen:** `Table` und `PreUp`/`PostUp` aus der Config. kaskade nutzt wg-quick nicht.
  `DNS` gilt nur im Namespace (`/etc/netns/kaskade/resolv.conf`, ohne IPv4-Eintrag Quad9): Tor selbst
  braucht kein DNS, Snowflake schon. Am System-DNS ändert sich nichts. Fehlt `PersistentKeepalive`, setzt kaskade 25 s.

### Verhalten

- **Keine Configs:** Tor startet mit `c` direkt. Statuszeile und Log sagen, dass Tor dann direkt über deinen
  ISP läuft. Dein ISP sieht, dass du Tor nutzt, aber nicht wohin.
- **Configs vorhanden:** `c` verbindet zuerst das VPN, dann Tor. Ohne `sudo` ist der VPN-Bereich grau, und `c` sagt,
  wie es weitergeht (mit `sudo` starten oder `--allow-tor-without-vpn`).
- **Kill Switch (hart):** Verschwindet `kas0`, hat Tor im Namespace sofort keine Route mehr. kaskade bemerkt das
  innerhalb einer Sekunde, stoppt Tor und räumt den Namespace ab. Mit Auto-Neuverbinden (Standard) baut kaskade
  danach VPN und Tor selbst wieder auf, ebenso wenn der VPN-Server 3 Minuten nicht antwortet (z. B. nach Standby).
- **Configs vorhanden, aber ohne VPN:** mit `s` „ohne VPN“ wählen (oder ein Profil mit `vpn = aus` laden).
  Diese bewusste Wahl gilt für die laufende Sitzung. Alternativ mit `--allow-tor-without-vpn` starten:
  Dann ist „Kein VPN“ vorgewählt, und mit `s` kannst du trotzdem einen Server wählen.
- **VPN wechseln, während Tor läuft:** Server mit `s` wählen, dann `c` (Button `⇄ VPN wechseln`).
  kaskade stoppt Tor, baut das VPN um und startet Tor neu.

## Programme über Tor nutzen

- **Tor Browser** (empfohlen, wegen Fingerprinting-Schutz): `b` oder Extras → „Tor Browser starten“.
  kaskade sucht ihn bei torbrowser-launcher (`~/.local/share/torbrowser/tbb/x86_64/tor-browser`), unter
  `~/tor-browser*`, `~/Downloads/tor-browser*`, `~/Desktop`/`~/Schreibtisch` und `/opt/tor-browser`, oder dort,
  wo `--tor-browser` hinzeigt. Er startet als dein User (auch unter `sudo`) mit `TOR_SKIP_LAUNCH=1` und
  bekommt SOCKS-Port, Control-Port und Cookie von kaskade. Er startet dann kein eigenes Tor und nutzt
  deine Länderwahl und das VPN. Den Control-Port braucht er, sonst ignoriert er die SOCKS-Angaben.
  Quellen: [Tor-Browser-Wiki: Environment variables](https://gitlab.torproject.org/tpo/applications/wiki/-/wikis/Environment-variables-and-related-preferences),
  [Issue 42160](https://gitlab.torproject.org/tpo/applications/tor-browser/-/issues/42160).
- **HTTP-Proxy** `127.0.0.1:9252` für Programme ohne SOCKS (apt, git, viele Bibliotheken):
  `http_proxy=http://127.0.0.1:9252 https_proxy=http://127.0.0.1:9252 curl https://check.torproject.org/api/ip`.
  kaskade spricht `CONNECT` (für HTTPS) und einfache `http://`-Anfragen und reicht den Hostnamen an Tor
  weiter, DNS läuft also auch über Tor. (Tors eigener `HTTPTunnelPort` geht nicht über Unix-Sockets, die
  kaskade mit VPN braucht, daher der eigene Proxy.)
- **Programm über Tor** (`r`, braucht `sudo`): startet ein beliebiges Programm (z. B. `thunderbird`,
  `firefox -P tor --no-remote`) als dein User in einem eigenen Netz-Namespace `kaskade-app`. Dessen einziger
  Weg nach draußen ist Tor: TCP geht an Tors `TransPort`, DNS an Tors `DNSPort` (auch `.onion`-Namen),
  alles andere (UDP, IPv6, andere Ziele) ist gesperrt. Das Programm muss dafür keinen Proxy kennen.
  Mit VPN dockt das Netz im VPN-Namespace an, ohne VPN am Host. Nach Trennen hat das Programm kein Netz,
  nach dem Verbinden wieder. Beim Beenden von kaskade verschwindet das Netz, das Programm läuft ohne Netz weiter.
  Ausgaben des Programms: `/run/kaskade/apps.log`.
- **curl:** `curl --socks5-hostname 127.0.0.1:9250 https://check.torproject.org/api/ip`
- **Firefox** (zum Ausprobieren): Einstellungen → Verbindungs-Einstellungen → Manuelle Proxy-Konfiguration,
  SOCKS-Host `127.0.0.1`, Port `9250`, SOCKS v5, „DNS über SOCKS v5“ anhaken.
- **CLI-Programme:** `torsocks` bzw. `proxychains` auf Port 9250 einstellen.

Ein normaler Firefox über Tor ist leicht zu fingerprinten. Für Anonymität den Tor Browser nehmen.

## Was als root läuft

- Ohne `sudo` läuft nichts als root; VPN und „Programm über Tor“ sind dann aus.
- Mit `sudo` läuft kaskade selbst als root, weil es das VPN-Interface, die Netz-Namespaces
  `kaskade`/`kaskade-app`, ein veth-Paar und nftables-Regeln für den Programm-Namespace anlegt.
  **Tor, der Tor Browser und mit `r` gestartete Programme laufen als dein User** (aus `SUDO_UID`).
- Der Dienst `kaskade@<user>` lässt kaskade genauso als root laufen wie `sudo`; Tor läuft als der User hinter dem `@`.
- Mit einer OpenVPN-Config läuft auch `openvpn` als root (wie wenn du es selbst startest), dazu ein kurzes
  Skript von kaskade, das sein Gerät in den Namespace schiebt. Befehle aus der Config laufen nicht.
- Außer den Namespaces selbst (über `ip netns`) schreibt kaskade nur nach `/run/kaskade`,
  `/etc/netns/kaskade*` und in dein `~/.config/kaskade` / `~/.cache/kaskade` (die dir gehören).
  Routing und DNS des Systems bleiben unverändert; die einzigen Firewall-Regeln sind kaskades eigene
  nftables-Tabellen `kaskadeapp` für „Programm über Tor“. Beim Beenden verschwinden Namespaces und
  Interfaces; Reste nach einem Absturz räumt der nächste Start ab (oder `sudo ip netns del kaskade`).

## Ehrliche Grenzen

- Das **VPN gilt nur für Tor**. Programme ohne SOCKS-/HTTP-Proxy gehen direkt raus, auch mit VPN.
  Dein ISP sieht ihren Verkehr wie immer.
- **Programm über Tor:** Läuft dasselbe Programm schon normal, reicht der neue Aufruf oft nur an die
  laufende Instanz weiter, und die ist *nicht* über Tor (Firefox, Chromium, viele Messenger). Vorher
  schließen oder ein eigenes Profil nehmen. Das Programm sieht weiter deine Dateien und den D-Bus deiner
  Sitzung; über den kann es andere Programme bitten, Links zu öffnen, die dann ohne Tor laufen. X11-Programme
  brauchen den Datei-Socket unter `/tmp/.X11-unix` (Standard bei Xorg, unter Wayland/Xwayland meist auch).
  Eine Host-Firewall (ufw, firewalld), die `kasapp0` blockt, muss das Interface zulassen, wenn Tor ohne VPN läuft.
- Die Länder kommen aus Tors eigener GeoIP-Datenbank. Die kann bei einzelnen Relays danebenliegen.
- Das Terminal zu schließen trennt sauber. Wird kaskade hart beendet (`kill -9`, Absturz), beendet sich Tor
  zwar, der Namespace mit dem VPN bleibt aber bestehen (ohne Wirkung aufs System). Der nächste Start räumt
  ihn ab, oder sofort: `sudo ip netns del kaskade`.
- Unter **macOS und Windows** läuft kaskade nur mit Tor. Beide werden auf GitHub Actions gebaut und mit den
  Unit-Tests geprüft, samt Start bis zur Prüfung auf Tor, von Hand ausprobiert hat sie aber noch niemand.
- Die volle Desktop-Version gibt es nur für Linux. Getestet ist sie gegen ein echtes Tor (Control-Port-Protokoll,
  Rollen, `ExcludeNodes`, HTTP-Proxy, Geschwindigkeitstest, Auto-Neuverbinden, Programm über Tor in einem
  User-Namespace, die eingebauten obfs4-, Snowflake- und meek-Bridges, die Versionsprüfung) und gegen einen
  lokalen WireGuard-Server; Benachrichtigungen auf einem KDE-Desktop. Noch nicht getestet: das Namespace-VPN
  mit einem echten Proton-Server, OpenVPN und AmneziaWG mit echten Servern, die Mullvad-Einrichtung mit einem
  echten Konto, WebTunnel-Bridges, Benachrichtigungen unter `sudo`, der Systemdienst `kaskade@` (der
  Headless-Modus selbst ist getestet, ohne VPN). Hast du eines dieser Konten oder Geräte, steht in
  [docs/testing.de.md](docs/testing.de.md), was du ausprobieren und wie du berichten kannst.
- Spanisch und Französisch, in der App auch Persisch, sind maschinell übersetzt und noch von niemandem gelesen, der
  damit aufgewachsen ist.
- Die Android-App ist eine Vorschau, siehe ihre [Grenzen](#grenzen).

## Sicherheit

Sicherheitsprobleme bitte privat über
[GitHubs Meldung von Sicherheitslücken](https://github.com/ynb-apt/kaskade/security/advisories/new) melden,
nicht in einem öffentlichen Issue. Details in [`SECURITY.md`](SECURITY.md).

## Entwicklung

| Datei | Inhalt |
|---|---|
| `main.rs` | Argumente, root/sudo-Erkennung, gemerkte Auswahl und Profile laden, Relay-Cache, Event-Loop |
| `headless.rs`, `signals.rs` | Betrieb ohne Fenster (Log nach stdout oder ins Journal), sauberes Ende bei Signalen (unter Windows Strg+C) |
| `sys.rs` | Aufrufe nur für Unix (Besitzer und Rechte von Dateien, Tor als sudo-User starten), unter Windows ohne Wirkung |
| `app.rs` | Zustand, Tastatur, Maus, Rollen-Popup inkl. Hit-Test, Dialoge (Profile, Speichern, Suche, Extras, Programm), ziehbare Ränder, Kartenausschnitt |
| `ui.rs` | Rendering mit ratatui: Statuszeile, Karte, Seitenpanel, Dialoge (Overlays ohne Überlappung) |
| `worker.rs` | Hintergrund-Thread: VPN/Tor schalten, Auto-Neuverbinden, Routen-Timer, Relay-Daten, Status, IP-Check, Speedtest, Programme über Tor |
| `tor.rs` | Tor starten (direkt oder im VPN-Namespace), Control-Port-Client (Cookie-Auth, Streaming-Antworten, Circuits) |
| `vpn.rs` | Configs finden und prüfen (WireGuard, AmneziaWG, OpenVPN; Land, Tunnel), VPN-Namespace auf- und abbauen, Handshake |
| `mullvad.rs` | `--setup-mullvad`: Schlüssel anmelden und Configs über Mullvads API schreiben |
| `insight.rs` | Ansicht „Verbindungen“: Circuits mit ihren Zielen, Relay-Details, Tors Zeitformat |
| `fwd.rs` | Weiterleitung `127.0.0.1:9250/9251` → Tors Unix-Sockets im Namespace, HTTP-Proxy (CONNECT + `http://`) → SOCKS |
| `appnet.rs` | „Programm über Tor“: Namespace `kaskade-app`, veth, nftables-Regeln, Start als User |
| `selection.rs`, `relays.rs`, `store.rs` | Rollen-Auswahl, `SETCONF`/torrc-Zeilen und Warnungen; Streaming-Parser für `ns/all` und Cache; `profiles.conf` und `ui.toml` |
| `spread.rs` | wie viel Auswahl die Länder Tor lassen (Zeile `Auswahl`) |
| `doctor.rs` | `--doctor`: Prüfungen und der Bericht ohne private Daten |
| `bridges.rs`, `browser.rs` | eingebaute Bridges, `bridges.txt`, Transport-Programme (auch aus dem Tor Browser); Tor Browser finden und starten |
| `notify.rs`, `theme.rs` | Desktop-Benachrichtigungen über `notify-send` oder `gdbus`; Farbschemata (dunkel, hell, ohne), `NO_COLOR` |
| `countries.rs`, `geo.rs` | Ländertabelle (ISO-Code, deutscher und englischer Name, Koordinaten); Weltkarte als Linien aus `assets/world.bin` |
| `i18n.rs`, `lang/` | Sprache der Oberfläche: `t!("Deutsch", "English")` bzw. `tf!(…)` stehen im Code direkt nebeneinander, alle anderen Sprachen als gettext-Dateien `lang/*.po`; `tools/lang.py` gleicht sie mit dem Code ab |
| `screenshots.rs` | nur für Tests: Beispiel-Zustände in beiden Sprachen als HTML für `tools/screenshots.sh` (Relay-Zahlen aus `tools/demo-relays.tsv`) |
| `completions/`, `man/` | Vervollständigung für bash und zsh, Manpages auf Englisch und Deutsch (ein Test prüft, dass jede Option drinsteht) |
| `systemd/` | Units für den Betrieb ohne Fenster: Systemdienst mit VPN, User-Dienst nur mit Tor |
| `tools/deb.sh`, `tools/rpm.sh` | Debian- und RPM-Paket aus einer fertigen Binärdatei |
| `tools/apt-repo.sh` | signierte apt-Paketquelle für GitHub Pages; der Release-Workflow baut sie erst, wenn das Secret `APT_GPG_PRIVATE_KEY` existiert (wie man den Schlüssel anlegt, steht im Skript) |
| `tools/fdroid-repo.sh` | F-Droid-Paketquelle für GitHub Pages aus den APKs eines Releases (Signierschlüssel: siehe Skript) |
| `tools/aur.sh` | `PKGBUILD` und `.SRCINFO` für ein AUR-Paket `kaskade-tor-bin` |
| `tools/ne_to_bin.py` | erzeugt `assets/world.bin` aus den Natural-Earth-Shapefiles |
| `tools/redact-cases.tsv` | Beispiele, was ein Diagnosebericht verbergen muss, getestet auf dem Desktop und in der App |

Die Android-App liegt in `android/` (Kotlin, Jetpack Compose); hev-socks5-tunnel ist ein Git-Submodul, die
Ländertabelle erzeugt Gradle aus `countries.rs`, und die Karte ist dieselbe `assets/world.bin`:

| Datei | Inhalt |
|---|---|
| `KaskadeVpnService.kt` | das VPN: Tor (TorService aus tor-android) und Tunnel, Circuits, Verkehr, Benachrichtigung |
| `TorConfig.kt`, `Selection.kt` | torrc und Tunnel-Konfiguration, Länderwahl, Vorlagen und Warnungen |
| `Bridges.kt`, `Apps.kt` | Bridges (eingebaute Zeilen aus `bridges.rs`, Transporte über IPtProxy), App-Regeln |
| `WireGuard.kt` | WireGuard-Configs prüfen, `wgsocks` starten und überwachen |
| `ExitCheck.kt`, `Profiles.kt` | Exit-Prüfung über check.torproject.org, `profiles.conf` wie in der Desktop-Version |
| `KaskadeTileService.kt` | Schnellkachel |
| `Relays.kt`, `Countries.kt`, `WorldMap.kt` | Relay-Zahlen aus dem Konsens, Ländertabelle, Kartenlinien |
| `Tunnel.kt` | JNI-Brücke zu hev-socks5-tunnel |
| `AppExits.kt`, `jni/app-exits.c` | Exit-Land pro App: zu welcher App gehört eine Verbindung, Wahl des Exit-Relays |
| `Spread.kt` | wie viel Auswahl die Länder Tor lassen, wie auf dem Desktop |
| `Diagnosis.kt`, `Redact.kt` | Diagnosebericht, Schwärzen von IP-Adressen, Schlüsseln und Namen |
| `Store.kt`, `EventLog.kt`, `VpnState.kt` | gespeicherte Auswahl und Relay-Cache, Protokoll und Absturzbericht, gemeinsamer Zustand |
| `ui/` | Compose-Ansichten (Haupt-, Länder-, Extras-, Protokollansicht), die Karte und das Farbschema der TUI |
| `android/wgsocks/` | WireGuard für Tor (Rust): boringtun, smoltcp und ein SOCKS5-Server, gebaut von Gradle mit cargo |
| `tools/android-licenses.py` | sammelt die Lizenzen aller enthaltenen Bibliotheken in `assets/licenses.txt` |
| `tools/android-reproduce.sh`, `tools/apk-compare.py` | baut die APKs eines Releases nach und vergleicht sie mit den veröffentlichten |

```bash
cargo test                          # 145 Unit- und Layout-Tests (140×45, 100×30, 80×24, alle Sprachen, alle Farbschemata)
cargo test -- --ignored --nocapture # Live-Tests: echtes tor inkl. SETCONF Entry/Middle/Exit, eingebaute Bridges, eine Desktop-Meldung, README-Bilder
cargo clippy --all-targets -- -W clippy::incompatible_msrv   # braucht: sudo apt install rust-clippy
tools/screenshots.sh                # Bilder und GIFs für beide READMEs neu erzeugen (braucht Chrome/Chromium und ffmpeg)
git submodule update --init --recursive && cd android
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android  # für wgsocks
./gradlew testDebugUnitTest lintDebug assembleDebug                  # Android-App: Unit-Tests, Lint und APKs (JDK 17+, Android-SDK, NDK 28.2, rustup)
./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'  # Android-Bilder für beide READMEs, ohne Handy (-Pscreenshots=/ordner: alle Ansichten in allen Sprachen)
cd wgsocks && cargo test -- --include-ignored                       # wgsocks, Ende zu Ende gegen Kernel-WireGuard (braucht wg und unshare, kein Root)
```

Die Layout-Tests legen Text-Snapshots unter `target/snapshots/` ab. Neue Texte in der Oberfläche brauchen
Deutsch und Englisch; ein Test rendert alle Ansichten auf Englisch und schlägt bei deutschen Wörtern an, ein anderer
prüft, dass die Texte aller Sprachen ins Fenster passen. GitHub Actions
baut und testet jeden Push mit Rust 1.85 und dem aktuellen stabilen Rust, samt crates.io-Paket, einer
Probe-Installation des Debian-Pakets, macOS, Windows, der Android-App und `wgsocks` gegen Kernel-WireGuard
(`.github/workflows/ci.yml`). Ein neuer
Release auf GitHub baut die statischen Linux-Binärdateien, Debian- und RPM-Pakete, die Dateien für macOS und
Windows und die signierten APKs und bescheinigt ihre Herkunft; ein regulärer Release, auch einer, der zuerst
Vorabversion war, erneuert außerdem die signierte F-Droid-Paketquelle auf GitHub Pages. Die APKs baut danach ein
zweiter Rechner nach und vergleicht sie (`.github/workflows/release.yml`). Code-Kommentare sind deutsch; Issues und Pull Requests auf Deutsch oder
Englisch sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md); Fragen und Ideen gehören in die
[Discussions](https://github.com/ynb-apt/kaskade/discussions).

## Lizenz

GPL-3.0-or-later, siehe [`LICENSE`](LICENSE). Die eingebauten Kartendaten sind Public Domain (siehe unten).

Die Android-App enthält außerdem [Tor](https://www.torproject.org/) über tor-android (BSD-3-Clause),
[hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) (MIT, mit lwIP unter BSD-3-Clause),
IPtProxy (MIT) mit Lyrebird und Snowflake (BSD), boringtun (BSD-3-Clause), smoltcp (0BSD) und weitere
Rust-Crates sowie die Schrift [Hack](https://sourcefoundry.org/hack/) (MIT und Bitstream Vera License). Alle
Lizenztexte stehen in der App unter *Lizenzen* (`android/app/src/main/assets/licenses.txt`).

## Kartendaten

Küsten und Grenzen stammen aus [Natural Earth](https://www.naturalearthdata.com/) (1:50m, Public Domain):
`ne_50m_coastline` und `ne_50m_admin_0_boundary_lines_land`. `tools/ne_to_bin.py` vereinfacht sie auf etwa
2 km Genauigkeit und schreibt sie als `assets/world.bin` (168 KB), das in die Binary eingebaut wird.
Zur Laufzeit lädt kaskade nichts nach. Grenzverläufe in umstrittenen Gebieten folgen Natural Earth.
