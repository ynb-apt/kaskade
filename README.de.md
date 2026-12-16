<h1 align="center">kaskade</h1>

<p align="center">
  <b>Tor mit frei wählbaren Entry-, Middle- und Exit-Ländern, als TUI mit Weltkarte.</b><br>
  Optional hinter WireGuard (Mullvad/Proton) · Bridges · HTTP-Proxy · Tor Browser · Programme über Tor ·
  <a href="#android-app-vorschau">Android-App</a>
</p>

<p align="center">
  <a href="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ynb-apt/kaskade/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ynb-apt/kaskade"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust">
  <img alt="Linux und Android" src="https://img.shields.io/badge/Plattform-Linux%20%7C%20Android-informational?logo=linux&logoColor=white">
  <a href="LICENSE"><img alt="Lizenz: GPL-3.0" src="https://img.shields.io/badge/Lizenz-GPL--3.0-blue"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Deutsch</b></p>

<p align="center">
  <img src="docs/demo.de.gif" width="100%"
       alt="Demo: Schweiz suchen, als Exit-Land wählen, über ein WireGuard-VPN verbinden, dann die Five-Eyes-Länder live sperren">
</p>

TUI für **Tor mit frei wählbaren Relay-Ländern** (Entry, Middle, Exit), optional hinter einem
**WireGuard-VPN** (Mullvad oder Proton). Alles per Maus auf einer Weltkarte, mit eigener Tor-Instanz.
Bedient sich wie eine VPN-App: Profil wählen, verbinden, sehen, wo der Verkehr rauskommt.

```
Tor:              Du ➜ [VPN (optional)] ➜ [Bridge] / Entry ➜ Middle ➜ Exit
                                           Länder je Rolle frei wählbar, einzelne nie
über Tor:         Tor Browser (b), SOCKS :9250, HTTP-Proxy :9252, „Programm über Tor“ (r)
andere Programme: Du ➜ Internet (direkt, das VPN gilt nur für Tor)
```

## In 30 Sekunden

1. `kaskade` starten (mit VPN: `sudo kaskade`), siehe [Installation](#paket-für-debian-und-ubuntu).
2. `/` drücken, `schweiz` tippen, zweimal `Enter`: Exit-Land ist die Schweiz. (Oder Land auf der Karte anklicken.)
3. `c` verbindet. Oben steht dann `● Verbunden  Exit Schweiz  …  0:00:12  ↓ 1,2 MB/s ↑ 40 kB/s`.
4. `b` startet den Tor Browser über kaskades Tor. Andere Programme auf SOCKS `127.0.0.1:9250` oder den
   HTTP-Proxy `127.0.0.1:9252` stellen, oder mit `r` direkt über Tor starten (siehe [unten](#programme-über-tor-nutzen)).
5. Gefällt dir die Kombination: `p`, `s`, Namen eingeben, `Enter`. Ab jetzt lädt und verbindet `1` sie mit einem Tastendruck.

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

<sub>Die Bilder zeigen Beispieldaten (`tools/screenshots.sh`); die IP-Adressen stammen aus den Dokumentationsnetzen.</sub>

## Funktionen

- **Profile:** Eine Kombination aus Entry-, Middle- und Exit-Ländern (plus VPN-Server, Bridges und
  Routen-Timer) unter einem Namen speichern. Die ersten neun stehen im Seitenpanel und laden mit `1`–`9`
  oder per Klick, inklusive Verbinden. Läuft Tor schon, wird live umgestellt. Gespeichert in
  `~/.config/kaskade/profiles.conf` ([Format](#was-kaskade-sich-merkt)). Bridges merkt sich ein Profil nur,
  wenn sie an sind: Laden schaltet sie so nie unbemerkt ab.
- **Ländersuche:** `/` und ein paar Buchstaben: deutscher oder englischer Name, ISO-Code
  oder Umgangssprache (`holland`, `england`, `amerika`), Umlaute egal (`osterreich`). Treffer
  zeigen Relays und Exits. `Enter` öffnet das Rollen-Menü, Exit ist vorausgewählt.
- **Status wie bei einer VPN-App:** `● Verbunden` / `◐ Verbinde 45 %` / `○ Getrennt` (anklickbar zum
  Verbinden und Trennen), dazu das echte Exit-Land, VPN, SOCKS-Adresse, Verbindungsdauer und
  aktuelle Datenrate über Tor.
- **Merkt sich die letzte Auswahl:** Länder, VPN-Server, Kartenstil und Extras sind beim nächsten Start wieder da.
- **Deutsch und Englisch:** Oberfläche, Log und Fehlermeldungen in beiden Sprachen, samt Ländernamen und
  Zahlenformat. Standard ist die Systemsprache (`LANG`, „de…“ → Deutsch, sonst Englisch); umschalten unter
  Extras (`Sprache · Language`, wird gemerkt) oder für eine Sitzung mit `--lang de|en`.
- **Extras (`o`):** Tor Browser starten, Programm über Tor starten, Geschwindigkeit testen, Länder sperren
  (Five/Nine/Fourteen Eyes), Bridges, Auto-Neuverbinden, Benachrichtigungen, Routen-Timer, HTTP-Proxy, Farben,
  Sprache. Details [unten](#extras-o).
- **Benachrichtigungen:** eine Desktop-Meldung, wenn die Verbindung abbricht, das VPN ausfällt (Kill Switch),
  der Exit im falschen Land liegt und wenn alles wieder steht. Gesendet mit `notify-send` oder, falls das
  fehlt, mit `gdbus`; unter `sudo` als dein User. In den Extras abschaltbar.
- **Tor-Version im Blick:** Nach dem Verbinden fragt kaskade Tor, ob das Tor-Netz seine Version noch empfiehlt,
  und warnt im Log, wenn sie alt oder veraltet ist.
- **Helle Terminals und `NO_COLOR`:** Extras → Farben schaltet zwischen dunkel, hell und ohne Farben.
  Ohne eigene Wahl richtet sich kaskade nach [`NO_COLOR`](https://no-color.org).
- **Manpage und Tab-Vervollständigung** für bash und zsh, auch für die Namen deiner Profile
  ([Installation](#manpage-und-tab-vervollständigung)).

<p align="center"><img src="docs/screenshots/de/light.png" width="80%" alt="kaskade im hellen Farbschema"></p>

- **Fenster frei aufteilen:** Ränder mit der Maus ziehen, z. B. das Log höher, Tor-Rollen kleiner,
  Land und VPN größer oder das Seitenpanel breiter. Ein größerer Land-Kasten zeigt die schnellsten
  Exit-Länder (Anteil an Tors Exit-Bandbreite, anklickbar), ein größerer VPN-Kasten die Serverliste.
  Die Aufteilung bleibt gespeichert.
- **Echte Relay-Daten:** Nach dem Bootstrap liest kaskade den Tor-Konsens (`GETINFO ns/all` + `ip-to-country`)
  und zählt pro Land Relays, Guards, Exits und die Bandbreite laut Konsens (`w Bandwidth=`). Der Land-Kasten
  zeigt, welchen Anteil der Exit-Kapazität ein Land hat. Die Karte zeigt jedes Land, in dem es Relays gibt.
  Die Daten landen in `~/.cache/kaskade/relays.tsv`, damit die Karte beim nächsten Start sofort stimmt.
- **Rollen pro Land:** Klick auf ein Land öffnet ein Menü direkt an der Klickstelle:
  `Als Entry (Guard)` · `Als Middle` · `Als Exit` · `Nie verwenden` · `Entfernen` · `Abbrechen`.
  „Nie verwenden“ sperrt das Land für alle Rollen (`ExcludeNodes`); auf der Karte ist es dann ein rotes `×`,
  in Tor-Rollen steht es in der Zeile `Nie`.
  Pro Rolle gehen mehrere Länder, zum Beispiel Exit = {DE, NL, CH}. Keine Auswahl heißt automatisch.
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
- **Karte:** Küsten und Landesgrenzen als durchgehende Linien (Natural Earth 1:50m), ab Europa-Zoom mit
  dezenten Ländercodes. Start auf Europa, `w` für die Welt. Zeichenstil Braille (Standard, feinste Linien),
  HalfBlock oder Dot, umschaltbar mit `m`. Gewählte Länder sind nach Rolle eingefärbt. Den vollen
  Ländernamen zeigt die Karte nur, solange die Maus über einem Land steht.
- **Route mit Pfeilen:** Jede Etappe der Live-Route (Guard → Middle → Exit) ist ein leicht nach links
  gebogener Bogen in der Farbe ihres Ziels, mit Richtungspfeilen (`→ ↗ ↑ …`) darauf. Hin- und Rückwege
  zwischen zwei Ländern liegen so nebeneinander statt übereinander. Hop-Tags markieren die Stationen
  (`G·M`, wenn zwei Hops im selben Land liegen).
  Hops außerhalb des Ausschnitts erscheinen als Pfeil am Kartenrand.
- **VPN optional und nur für Tor:** Ohne Configs startet Tor direkt. Mit Configs gilt die feste
  Reihenfolge „erst VPN, dann Tor“. Tor läuft dann in einem eigenen Netz-Namespace, dessen einziger
  Weg nach draußen das VPN ist (harter Kill Switch). Alle anderen Programme bleiben direkt.
- Eigene Tor-Instanz (SOCKS `127.0.0.1:9250`, HTTP-Proxy `127.0.0.1:9252`). Sie läuft als dein User, nie als root,
  und beendet sich mit kaskade (`__OwningControllerProcess`).

## Extras (`o`)

Ein Dialog für alles, was über „Länder wählen und verbinden“ hinausgeht. `↑↓` wählt, `Enter` oder Klick
startet bzw. schaltet weiter, `←→` schaltet Werte vor und zurück. Einstellungen landen in `ui.toml`.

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
| Sprache · Language | | Deutsch / English, gilt sofort und wird gemerkt |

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

## Paket für Debian und Ubuntu

Das `.deb` enthält die statische Binärdatei, beide Manpages und die Tab-Vervollständigung; `apt` installiert
`tor` gleich mit:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb.sha256
sha256sum -c kaskade-x86_64-linux.deb.sha256
sudo apt install ./kaskade-x86_64-linux.deb
```

Für 64-Bit-ARM (z. B. Raspberry Pi 4/5) `x86_64` durch `aarch64` ersetzen. Eine apt-Paketquelle gibt es nicht,
Updates kommen also nicht von selbst: das `.deb` eines neuen Releases genauso installieren. Die optionalen
Programme für VPN, Bridges und Tor Browser stehen [unten](#voraussetzungen-debian).

## Fertige Binärdatei

Statische Binärdateien (musl) für Linux x86_64 und aarch64, ohne weitere Abhängigkeiten außer den
Programmen unten:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz.sha256
sha256sum -c kaskade-x86_64-linux.tar.gz.sha256
tar xzf kaskade-x86_64-linux.tar.gz
sudo install -m 755 kaskade-*-x86_64-linux/kaskade /usr/local/bin/
```

Für 64-Bit-ARM (z. B. Raspberry Pi 4/5) `x86_64` durch `aarch64` ersetzen.
Im Archiv liegen auch Manpage und Tab-Vervollständigung, siehe [unten](#manpage-und-tab-vervollständigung).

## Mit cargo

```bash
cargo install --locked kaskade
```

Braucht Rust 1.85 oder neuer und installiert nur die Binärdatei, nach `~/.cargo/bin`. Für `sudo kaskade` dann
`sudo ~/.cargo/bin/kaskade` aufrufen oder die Datei nach `/usr/local/bin` kopieren.

## Voraussetzungen (Debian)

```bash
sudo apt install cargo git                   # zum Bauen (Debian 13 bringt Rust 1.85 mit)
sudo apt install tor                         # Pflicht
sudo apt install wireguard-tools             # nur für das VPN
sudo apt install nftables                    # nur für „Programm über Tor“
sudo apt install obfs4proxy snowflake-client # nur für Bridges (obfs4 und meek, Snowflake)
sudo apt install torbrowser-launcher         # nur für den Tor Browser (einmal torbrowser-launcher starten)
sudo apt install libnotify-bin               # optional, für Benachrichtigungen (sonst gdbus, meist schon da)
sudo systemctl disable --now tor             # optional, der System-Tor wird nicht gebraucht
```

`MiddleNodes` gibt es ab Tor 0.4.3. Kennt deine Tor-Version die Option nicht
(`tor --list-torrc-options | grep MiddleNodes`), ist die Middle-Rolle ausgegraut und das Log sagt warum.

## Bauen & starten

Selbst bauen (statt der [fertigen Binärdatei](#fertige-binärdatei)):

```bash
git clone https://github.com/ynb-apt/kaskade.git
cd kaskade
cargo build --release
./target/release/kaskade          # nur Tor, kein root nötig
sudo ./target/release/kaskade     # mit VPN (WireGuard und Namespace brauchen root)
```

Mit der installierten Binärdatei heißt das einfach `kaskade` bzw. `sudo kaskade`.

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

GitHub Actions baut jede Datei eines Releases aus dem markierten Quellcode, und für jedes Archiv und jedes
Debian-Paket signiert GitHub eine Build-Attestierung (Sigstore). Mit der [GitHub-CLI](https://cli.github.com)
lässt sich prüfen, dass eine Datei aus dem Release-Workflow dieses Repos stammt und danach nicht verändert wurde:

```bash
gh attestation verify kaskade-x86_64-linux.deb --repo ynb-apt/kaskade
```

Die Ausgabe nennt den Workflow und den Commit, der die Datei gebaut hat. Attestierungen gibt es ab Version 1.2.1.
`gh attestation` braucht die GitHub-CLI ab 2.49; Debian 13 bringt 2.46 mit, neuere Versionen gibt es auf
[cli.github.com](https://cli.github.com).

Für das VPN **mit `sudo`** starten (nicht aus einer root-Shell). Nur dann läuft Tor trotzdem als dein User.
Ohne root ist der VPN-Bereich ausgegraut.

Optionen:

| Option | Wirkung |
|---|---|
| `--configs <dir>` | WireGuard-Configs (Standard: `~/.config/kaskade`) |
| `--socks-port <port>` | Tor-SOCKS-Port (Standard: 9250) |
| `--control-port <port>` | Tor-Control-Port (Standard: 9251) |
| `--http-port <port>` | HTTP-Proxy (Standard: SOCKS-Port + 2, also 9252; abschaltbar unter Extras) |
| `--tor-browser <ordner>` | Tor Browser dort statt an den üblichen Orten suchen |
| `--marker <stil>` | Kartenstil `braille` (Standard), `halfblock` oder `dot` |
| `--lang <de\|en>` | Sprache für diese Sitzung (Standard: die Wahl aus den Extras, sonst die Systemsprache) |
| `--allow-tor-without-vpn` | Configs sind da, Tor soll trotzdem ohne VPN laufen |
| `-c`, `--connect` | gleich nach dem Start verbinden |
| `-V`, `--version` | Version anzeigen |
| `--profile <name\|nr>` | mit einem gespeicherten Profil starten und verbinden, z. B. `--profile "Schweiz raus"` oder `--profile 1` |

Ein unbekanntes Profil bricht vor dem Start ab und listet die vorhandenen auf.

### Was kaskade sich merkt

Kleine Textdateien in `~/.config/kaskade/`. Unter `sudo` gehören sie trotzdem dir.

- **`ui.toml`:** Kartenstil (`m`), zuletzt genutzte Länder (auch gesperrte, `exclude`) und VPN-Server, gezogene Größen
  (`panel_breite`, `log_hoehe`, `profile_hoehe`, `land_hoehe`, `vpn_hoehe`; fehlt ein Wert, gilt der Standard)
  und die Extras (`bridges = "aus|obfs4|snowflake|meek|eigene"`, `auto_neu_verbinden = "an"`,
  `benachrichtigungen = "an"`, `neue_route_min = 0`, `http_proxy = "an"`, `programm = "…"` = zuletzt über Tor
  gestartetes Programm; `farben = "dunkel|hell|ohne"` und `sprache = "de|en"` nur, wenn in den Extras gewählt). Schlüssel und Werte bleiben auch bei englischer Oberfläche deutsch. `--marker` und
  `--lang` überschreiben Stil bzw. Sprache für einen Start. „Ohne VPN“ wird bewusst *nicht* gemerkt:
  Beim nächsten Start ist wieder ein VPN-Server vorgewählt, damit Tor nicht versehentlich ohne VPN startet.
- **`profiles.conf`:** ein Abschnitt pro Profil, auch von Hand bearbeitbar:

```ini
[Schweiz raus]
entry =
middle = se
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

## Android-App (Vorschau)

kaskade läuft auch auf Android-Handys, als VPN-App ohne Root, zum Beispiel unter GrapheneOS. Sie schickt
den Verkehr aller Apps durch Tor und bietet dieselbe Wahl von Entry-, Middle-, Exit- und gesperrten
Ländern, auf einer Weltkarte zum Antippen und Zoomen. Änderungen gelten sofort.

<p align="center">
  <img src="docs/screenshots/android/de/connected.png" width="24%" alt="Verbunden: Status-Ring, Live-Verkehr, Pfad auf der Karte und als Kaskade">
  <img src="docs/screenshots/android/de/connecting.png" width="24%" alt="Verbinden: Tors Fortschritt">
  <img src="docs/screenshots/android/de/countries.png" width="24%" alt="Exit-Länder wählen, auf der Karte und in der Liste mit Relay-Zahlen">
  <img src="docs/screenshots/android/de/log.png" width="24%" alt="Protokoll mit Teilen-Knopf">
</p>

```
Android:  Apps ➜ VPN-Schnittstelle ➜ hev-socks5-tunnel ➜ Tor (in der App) ➜ Entry ➜ Middle ➜ Exit
```

**Installieren:** `kaskade-android-arm64.apk` und die zugehörige `.sha256` aus dem
[neuesten Release](https://github.com/ynb-apt/kaskade/releases/latest) laden, Prüfsumme prüfen und die
APK auf dem Handy öffnen (einmalig die Installation aus Browser oder Dateimanager erlauben). Für
automatische Updates `https://github.com/ynb-apt/kaskade` in [Obtainium](https://obtainium.imranr.dev/)
eintragen. `gh attestation verify kaskade-android-arm64.apk --repo ynb-apt/kaskade` prüft, wo sie gebaut wurde.
Solange die App nur als Vorabversion erscheint, steht sie in der
[Release-Liste](https://github.com/ynb-apt/kaskade/releases) statt unter „neuester Release“; in Obtainium
dafür *Include prereleases* einschalten. Signiert ist jede Version mit demselben Schlüssel, Updates
überschreiben die App also ohne Datenverlust.

**Empfohlen:** In den Android-Einstellungen unter VPN kaskade als *durchgehend aktives VPN* einstellen und
*Verbindungen ohne VPN blockieren* einschalten. Dann verlässt nichts am Tor vorbei das Handy, auch nicht,
während Tor noch startet.

So funktioniert es:

- Tor läuft in der App: [tor-android](https://github.com/guardianproject/tor-android) vom Guardian
  Project, dieselbe Bibliothek wie in Orbot. Nur Tors eigene Verbindungen gehen am VPN vorbei.
- [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) verbindet die VPN-Schnittstelle mit
  Tors SOCKS-Port. DNS bleibt im Tunnel: Namen löst das Exit-Relay auf, `.onion`-Adressen funktionieren.
- IPv6 geht ebenfalls in den Tunnel. UDP außer DNS wird verworfen, weil Tor es nicht transportieren kann;
  die meisten Apps weichen auf TCP aus (QUIC → HTTPS), Sprach- und Videoanrufe über UDP gehen nicht.

Grenzen dieser ersten Version: noch kein WireGuard vor Tor und keine Bridges, nur 64-Bit-ARM (jedes
aktuelle Handy). Sie ist neu und viel weniger erprobt als [Orbot](https://orbot.app/) oder die Beta von
[Tor VPN](https://support.torproject.org/tor-vpn/) des Tor Project, verlass dich also nicht darauf, wenn
deine Sicherheit davon abhängt. Wie bei jedem VPN können Apps das Handy weiterhin auf anderen Wegen
erkennen (Konten, Geräte-IDs). Und feste Länder machen dich leichter von anderen Tor-Nutzern
unterscheidbar, siehe [oben](#datenschutz-hinweise-zur-länderwahl).

## Bedienung

Die Taste `?` zeigt alles in der TUI.

| Maus | Aktion |
|---|---|
| Klick auf Land | Rollen-Menü an der Klickstelle |
| Klick auf Chip (`DE ×`) | Land aus dieser Rolle entfernen; in der Zeile `Nie`: wieder zulassen |
| Maus über Land | voller Ländername auf der Karte, Info im Seitenpanel |
| Ziehen / Scrollrad | Karte verschieben / zoomen |
| Rand ziehen | Bereich vergrößern/verkleinern: Karte \| Seitenpanel, Oberkante Log, Grenzen im Seitenpanel. Der Rand unter der Maus leuchtet gelb |
| Doppelklick auf einen Rand | diese Grenze zurück auf Standard |
| Klick auf `○ Getrennt` / `● Verbunden` | verbinden / trennen |
| Klick auf ein Profil im Panel | Profil laden und verbinden |
| Klick auf Buttons, Log-Titel, VPN-Titel | Aktion, Log oder VPN ein-/ausklappen |
| in Dialogen: Klick auf Zeile, `✕`, daneben | wählen; löschen (zweimal) bzw. schließen; schließen |

| Taste | Aktion |
|---|---|
| `c` / `d` | verbinden (bzw. VPN-Wechsel übernehmen) / alles trennen |
| `1`–`9` | Profil laden und verbinden |
| `p` | Profile: laden (`Enter`, `1`–`9`), speichern (`s`), löschen (`Entf`, zweimal) |
| `/` | Land suchen |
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
| `s` / `v` | nächster VPN-Server über alle Anbieter (inkl. „ohne VPN“) / VPN-Liste aufklappen |
| `l` | Log ein-/ausklappen (Standard: 3 Zeilen) |
| `q` | Beenden: trennt Tor und VPN |

Das Fenster: oben die Statuszeile (`● Verbunden  Exit Schweiz  VPN ● NL (proton)  SOCKS 127.0.0.1:9250 · HTTP :9252  0:12:34  ↓ … ↑ …`,
bei Abbruch `⟳ Neu in 5 s`), links die Karte, rechts **Profile** (die ersten neun, aktives mit `●`),
**Tor-Rollen** (Chips, gesperrte Länder in der Zeile `Nie`, Hinweise),
**Land** (Relays/Guards/Exits und Anteil an der Exit-Kapazität des gehoverten oder gewählten Landes; fällt in kleinen Fenstern weg)
und **VPN** (eine Zeile, aufklappbar). Darunter die Live-Route, die Buttons und das Log.
Alle Grenzen dazwischen lassen sich mit der Maus verschieben. Tor-Rollen nimmt den Platz, der übrig bleibt.
Wird das Terminal kleiner, schrumpfen die Bereiche automatisch (Karte und Tor-Rollen behalten ihr Minimum).

## Datenschutz-Hinweise zur Länderwahl

kaskade zeigt diese Hinweise kurz im Rollen-Bereich an:

- **Entry-Länder festlegen ersetzt deine Guards.** Tor hält sonst über Monate dieselben wenigen, zufällig
  gewählten Guards. Feste Entry-Länder machen dich leichter wiedererkennbar (Fingerprinting) und verkleinern
  die Menge, in der du dich versteckst. Nur nutzen, wenn du genau weißt, warum.
- **Entry und Exit im selben Land:** Ein Beobachter in einem Land sieht dann Anfang und Ende deiner Verbindung.
  kaskade warnt bei gleicher Länderwahl und, für die Live-Route, wenn Guard und Exit in derselben /16 liegen.
- **Zu wenige Relays:** Unter 5 passenden Relays (z. B. Exits) pro Rolle warnt kaskade. Mit sehr wenigen
  Kandidaten baut Tor eventuell gar keinen Circuit.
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

Das VPN gilt **nur für Tor**. So funktioniert es:

- kaskade legt das WireGuard-Interface `kas0` an und schiebt es in einen eigenen Netz-Namespace
  `kaskade`. Dort ist `kas0` neben `lo` das einzige Interface und die einzige Route.
- Tor läuft in diesem Namespace. Ohne VPN hat er dort **gar keinen Weg ins Netz**: ein harter
  Kill Switch, ganz ohne Firewall-Regeln.
- SOCKS- und Control-Port bleiben trotzdem unter `127.0.0.1:9250`/`9251` erreichbar. Tor lauscht
  im Namespace auf Unix-Sockets, und kaskade leitet die gewohnten Ports dorthin weiter.
- Am restlichen System ändert sich nichts: keine Routing-Regeln, kein DNS, keine Firewall. Browser,
  Updates & Co. gehen weiter direkt raus.

```
~/.config/kaskade/
├── mullvad/
│   ├── de-fra-wg-001.conf
│   └── ch-zrh-wg-001.conf
└── proton/
    ├── NL-FREE-12.conf
    └── laptop.conf          ← Name egal, das Land steht in der Config
```

Jeder Unterordner ist ein Anbieter. Die Dateien enthalten deinen Private Key, deshalb
`chmod 600 ~/.config/kaskade/*/*.conf`.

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
5. Mit `sudo` starten (WireGuard braucht root, Tor läuft trotzdem als dein User):
   ```bash
   sudo ./target/release/kaskade
   ```
6. `v` klappt den VPN-Bereich auf, `s` wählt den Server, `c` verbindet.

Free-Konten erlauben **eine** gleichzeitige Verbindung. Läuft die Proton-App auf einem anderen
Gerät, kann der Server die Verbindung ablehnen.

### Mullvad

Account → WireGuard-Konfiguration → Linux → Server wählen, ZIP herunterladen und nach
`~/.config/kaskade/mullvad/` entpacken. Die Dateinamen passen bereits.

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

- **Keine Configs:** Tor startet mit `c` direkt. Statuszeile und Log sagen, dass Tor dann direkt über deinen ISP läuft. Dein ISP sieht, dass du Tor nutzt, aber nicht wohin.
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
  SOCKS-Host `127.0.0.1`, Port `9250`, SOCKS v5, „DNS über SOCKS v5“ anhaken
- **CLI-Programme:** `torsocks` bzw. `proxychains` auf Port 9250 einstellen

Ein normaler Firefox über Tor ist leicht zu fingerprinten. Für Anonymität den Tor Browser nehmen.

## Was als root läuft

- Ohne `sudo` läuft nichts als root; VPN und „Programm über Tor“ sind dann aus.
- Mit `sudo` läuft kaskade selbst als root, weil es das WireGuard-Interface, die Netz-Namespaces
  `kaskade`/`kaskade-app`, ein veth-Paar und nftables-Regeln für den Programm-Namespace anlegt.
  **Tor, der Tor Browser und mit `r` gestartete Programme laufen als dein User** (aus `SUDO_UID`).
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
- Wird das Terminal hart geschlossen, beendet sich Tor zwar, der Namespace mit dem VPN bleibt aber
  bestehen (ohne Wirkung aufs System). Der nächste Start räumt ihn ab, oder sofort:
  `sudo ip netns del kaskade`
- Desktop: nur Linux. Getestet sind Control-Port-Protokoll, Parser, Rollen-Steuerung gegen ein echtes Tor und die TUI,
  auch eine echte Sitzung mit Suche, Profil speichern/laden, `--profile`, Statuszeile und Trennen per Klick
  sowie Ränder ziehen mit echten Maus-Ereignissen samt Neustart. Ebenso echt getestet: HTTP-Proxy
  (CONNECT und `http://`), Geschwindigkeitstest, Five Eyes bis in Tors `ExcludeNodes`, Auto-Neuverbinden
  nach abgeschossenem Tor, HTTP-Proxy aus/an mit Tor-Neustart, Tor-Browser-Start (mit einem Platzhalter-Skript,
  das sich per Cookie am Control-Port anmeldet) und „Programm über Tor“ mit und ohne VPN in einem
  User-Namespace (DNS und `.onion` über Tor, TCP an den TransPort, UDP und IPv6 gesperrt, Andocken nach
  Neuverbinden, Aufräumen). Die eingebauten Bridges laufen echt: obfs4 (Tor fertig nach 10 s),
  Snowflake (25 s) und meek (67 s), jeweils mit bestätigtem Tor-Exit. WebTunnel ist nur mit
  Test-Programmen geprüft. Die Warnung bei alter Tor-Version ist gegen ein echtes Tor getestet,
  Benachrichtigungen (über `gdbus`) auf einem KDE-Desktop, aber noch nicht unter `sudo`.
  Das VPN nur für Tor (Namespace, Weiterleitung der Ports, Handshake, harter Kill Switch, Aufräumen,
  toter Server, Tor als User wie unter sudo, System unverändert) ist gegen einen lokalen
  WireGuard-Server getestet. Die frühere systemweite Variante lief mit einem Proton-Free-Server;
  die Namespace-Variante mit einem echten Proton-Server steht noch aus.

## Code-Überblick

| Datei | Inhalt |
|---|---|
| `main.rs` | Argumente, root/sudo-Erkennung, gemerkte Auswahl und Profile laden, Relay-Cache, Event-Loop |
| `app.rs` | Zustand, Tastatur, Maus, Rollen-Popup inkl. Hit-Test, Dialoge (Profile, Speichern, Suche, Extras, Programm), ziehbare Ränder, Kartenausschnitt |
| `store.rs` | `profiles.conf` und `ui.toml` (inkl. Extras) lesen und schreiben (tolerant gegenüber Handarbeit) |
| `ui.rs` | Rendering mit ratatui: Statuszeile, Karte, Seitenpanel, Dialoge (Overlays ohne Überlappung) |
| `selection.rs` | Rollen-Auswahl, `SETCONF`/torrc-Zeilen, Datenschutz-Warnungen |
| `relays.rs` | Streaming-Parser für `ns/all`, Länder-Statistik, Cache-Format |
| `worker.rs` | Hintergrund-Thread: VPN/Tor schalten, Auto-Neuverbinden, Routen-Timer, Relay-Daten, Status, IP-Check, Speedtest, Programme über Tor |
| `tor.rs` | Tor starten (direkt oder im VPN-Namespace), Control-Port-Client (Cookie-Auth, Streaming-Antworten, Circuits) |
| `vpn.rs` | Configs finden und prüfen (Land, Tunnel), VPN-Namespace auf- und abbauen, Handshake |
| `fwd.rs` | Weiterleitung `127.0.0.1:9250/9251` → Tors Unix-Sockets im Namespace, HTTP-Proxy (CONNECT + `http://`) → SOCKS |
| `bridges.rs` | eingebaute obfs4-/Snowflake-/meek-Bridges, `bridges.txt`, Transport-Programme (auch aus dem Tor Browser), passende `ClientTransportPlugin`-Zeilen |
| `notify.rs` | Desktop-Benachrichtigungen über `notify-send` oder `gdbus`, unter `sudo` als User |
| `theme.rs` | Farbschemata: färbt jedes fertige Bild hell oder farblos um, `NO_COLOR` |
| `browser.rs` | Tor Browser finden und mit kaskades Tor starten, Desktop-Umgebung für Programme unter `sudo` |
| `appnet.rs` | „Programm über Tor“: Namespace `kaskade-app`, veth, nftables-Regeln, Start als User |
| `countries.rs` | Ländertabelle (ISO-Code, deutscher und englischer Name, Koordinaten) + Ländercode aus Dateinamen |
| `i18n.rs` | Sprache der Oberfläche: `t!("Deutsch", "English")` bzw. `tf!(…)` stehen im Code direkt nebeneinander |
| `geo.rs` | Weltkarte als Linien: liest `assets/world.bin`, schneidet auf den Ausschnitt zu, Level of Detail |
| `screenshots.rs` | nur für Tests: Beispiel-Zustände in beiden Sprachen als HTML für `tools/screenshots.sh` (Relay-Zahlen aus `tools/demo-relays.tsv`) |
| `tools/ne_to_bin.py` | erzeugt `assets/world.bin` aus Natural-Earth-Shapefiles |
| `completions/`, `man/` | Vervollständigung für bash und zsh, Manpages auf Englisch und Deutsch (ein Test prüft, dass jede Option drinsteht) |
| `tools/deb.sh`, `tools/aur.sh` | Debian-Paket aus einer fertigen Binärdatei; `PKGBUILD` und `.SRCINFO` für das AUR-Paket `kaskade-tor-bin` |
| `android/` | Android-App in Kotlin (Jetpack Compose): `VpnService`, Tor über tor-android, hev-socks5-tunnel als Git-Submodul; die Ländertabelle erzeugt Gradle aus `countries.rs`, die Karte ist dieselbe `assets/world.bin` |

```bash
cargo test                          # 91 Unit- und Layout-Tests (140×45, 100×30, 80×24, inkl. Profile, Dialoge, Extras, Ränder ziehen, Englisch, Farbschemata)
cargo test -- --ignored --nocapture # Live-Tests: echtes tor inkl. SETCONF Entry/Middle/Exit, eingebaute Bridges, eine Desktop-Meldung, README-Bilder
tools/screenshots.sh                # Bilder und GIFs für beide READMEs neu erzeugen (braucht Chrome/Chromium und ffmpeg)
cargo clippy --all-targets -- -W clippy::incompatible_msrv   # braucht: sudo apt install rust-clippy
git submodule update --init --recursive && cd android
./gradlew testDebugUnitTest assembleDebug  # Android-App: Unit-Tests und APK (braucht JDK 17+, Android-SDK, NDK 28.2)
./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'  # Android-Bilder für beide READMEs, ohne Handy
```

Die Layout-Tests legen Text-Snapshots unter `target/snapshots/` ab. Neue Texte in der Oberfläche brauchen
beide Sprachen; ein Test rendert alle Ansichten auf Englisch und schlägt bei deutschen Wörtern an. GitHub Actions baut und testet
jeden Push mit Rust 1.85 und dem aktuellen stabilen Rust, samt crates.io-Paket, einer Probe-Installation des
Debian-Pakets und der Android-App (`.github/workflows/ci.yml`). Ein neuer Release auf GitHub baut die statischen
Binärdateien, Debian-Pakete und die signierte APK und bescheinigt ihre Herkunft (`.github/workflows/release.yml`).

## Lizenz

GPL-3.0-or-later, siehe [`LICENSE`](LICENSE). Die eingebauten Kartendaten sind Public Domain (siehe unten).

Die Android-App enthält außerdem [Tor](https://www.torproject.org/) über tor-android (BSD-3-Clause),
[hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) (MIT, mit lwIP unter BSD-3-Clause) und die
Schrift [Hack](https://sourcefoundry.org/hack/) (MIT und Bitstream Vera License); die Texte für Tunnel und
Schrift liegen in der APK unter `assets/licenses/`.

## Kartendaten

Küsten und Grenzen stammen aus [Natural Earth](https://www.naturalearthdata.com/) (1:50m, Public Domain):
`ne_50m_coastline` und `ne_50m_admin_0_boundary_lines_land`. `tools/ne_to_bin.py` vereinfacht sie auf etwa
2 km Genauigkeit und schreibt sie als `assets/world.bin` (168 KB), das in die Binary eingebaut wird.
Zur Laufzeit lädt kaskade nichts nach. Grenzverläufe in umstrittenen Gebieten folgen Natural Earth.
