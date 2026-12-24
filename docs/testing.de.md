# kaskade mit echten Anbietern testen

[English](testing.md)

Einige Teile von kaskade sind nur durch automatische Tests abgedeckt, weil ein echter Test ein Konto bei einem
VPN-Anbieter, ein bestimmtes Gerät oder eine eigene Bridge braucht. Wenn du eins davon hast, helfen zehn Minuten
von dir viel. Bei jedem Punkt steht, was zu tun ist und woran du siehst, dass es geklappt hat. Nimm dir heraus,
was passt; ein Punkt reicht.

**So meldest du das Ergebnis:** eine [Diskussion](https://github.com/ynb-apt/kaskade/discussions) (auch „geht“
ist eine Nachricht) oder, wenn etwas schiefgeht, ein [Issue](https://github.com/ynb-apt/kaskade/issues/new/choose).
Leg den Diagnosebericht dazu; IP-Adressen, Schlüssel und Servernamen lässt er von selbst weg:

- Desktop: `sudo kaskade --doctor` (ohne VPN: `kaskade --doctor`)
- App: *Protokoll → Diagnosebericht → Kopieren*

## 1. App: WireGuard mit echtem Anbieter

Braucht ein Android-Handy und eine WireGuard-Config, z. B. von Proton VPN (der kostenlose Tarif reicht) oder Mullvad.

- [ ] In der App: *Extras → WireGuard → Config importieren*, die `.conf`-Datei wählen, zurück und *Verbinden*.
      ➜ Im Protokoll steht „WireGuard: Handshake mit … nach … ms“, danach kommt Tor auf 100 %, und beim Status steht
      „über WireGuard …“.
- [ ] <https://check.torproject.org> im Browser öffnen. ➜ Die Seite gratuliert: Der Browser nutzt Tor.
- [ ] Die Kontoseite des Anbieters ansehen. ➜ Sie zeigt die Verbindung als aktiv.
- [ ] Flugmodus für eine halbe Minute an und wieder aus. ➜ Seiten laden innerhalb einer Minute wieder, ohne dass
      du etwas antippst.
- [ ] Von WLAN auf mobile Daten wechseln. ➜ Dasselbe Ergebnis.
- [ ] Den Server absichtlich kaputt machen: eine Kopie der Config mit falschem Port im `Endpoint` importieren.
      ➜ „Der WireGuard-Server … antwortet nicht“, und nichts geht online. Tor darf nie stattdessen direkt verbinden.
- [ ] Die funktionierende Config wieder importieren und unter *Extras → Bridges* zusätzlich eine Bridge einschalten:
      Snowflake, dann obfs4. ➜ Im Protokoll steht erst der WireGuard-Handshake, dann die Bridge, und Tor kommt auf
      100 % (Snowflake kann eine Minute brauchen). Bridges bei stehender Verbindung aus- und einschalten.
      ➜ Die Verbindung kommt jedes Mal zurück.

## 2. App: Exit-Land für einzelne Apps

Braucht ein Android-Handy und zwei Browser, z. B. Firefox und Chrome. Kein Konto nötig.

- [ ] *Extras → Exit pro App*, einen der Browser antippen und die Schweiz wählen, zurück, *Verbinden*.
      ➜ Im Protokoll steht „Eigenes Exit-Land: 1 App“.
- [ ] In beiden Browsern <https://check.torproject.org> öffnen. ➜ Beide nutzen Tor, mit verschiedenen
      IP-Adressen. Im Protokoll steht „Exit für Apps in CH: …“, meist mit der Adresse des Browsers mit der Regel.
- [ ] Darin zehn Minuten weitersurfen. ➜ Im Protokoll steht ein neuer Exit, wieder in CH.
- [ ] Bei stehender Verbindung das Land der App ändern und zurückgehen. ➜ Neu geladen kommt die Seite aus dem
      neuen Land.
- [ ] Unter *Länder → Nie* genau dieses Land sperren. ➜ In *Exit pro App* steht es rot, und die App nimmt
      die normale Auswahl.
- [ ] Bekommt eine App keine Verbindung, sieh ins Protokoll. Steht dort „Android verrät nicht, zu welcher App sie
      gehört“, nenn uns bitte Handy und Android-Version.

## 3. Desktop: Proton VPN über WireGuard

Braucht Linux und eine Config von [account.protonvpn.com](https://account.protonvpn.com) (Plattform GNU/Linux) in
`~/.config/kaskade/proton/`, mit `chmod 600`.

- [ ] `sudo kaskade --doctor` ➜ „der Kernel kann WireGuard“, kein ✗.
- [ ] `sudo kaskade`, `v`, mit `s` den Server wählen, `c`. ➜ VPN und Tor werden grün, die Prüfung findet einen Exit.
- [ ] In einem zweiten Terminal: Tor darf nur *im* Namespace Verbindungen haben.
      ```bash
      sudo ip netns exec kaskade ss -tnp | grep '"tor"'
      ```
      zeigt Relays, und im normalen Netz gibt es keine:
      ```bash
      sudo ss -tnp | grep '"tor"'
      ```
      (Läuft bei dir Tor auch als Systemdienst, taucht es hier auf.)
- [ ] Der Kill-Switch: das VPN-Interface entfernen, während Tor läuft.
      ```bash
      sudo ip netns exec kaskade ip link del kas0
      ```
      ➜ kaskade meldet das innerhalb einer Sekunde, stoppt Tor und baut VPN und Tor neu auf.
- [ ] Den Rechner für fünf Minuten in den Standby. ➜ kaskade verbindet sich von selbst neu.
- [ ] Mit `q` beenden. ➜ `ip netns list` zeigt `kaskade` nicht mehr.

## 4. Desktop: Mullvad einrichten

Braucht ein Mullvad-Konto.

- [ ] `kaskade --setup-mullvad --countries de,ch` ➜ Configs in `~/.config/kaskade/mullvad/`, und die Kontoseite
      zeigt ein neues Gerät.
- [ ] Noch einmal ausführen. ➜ Es bleibt bei einem Gerät.
- [ ] `sudo kaskade`, einen Mullvad-Server wählen, `c`. ➜ Wie in Punkt 3.

## 5. Desktop: OpenVPN

Braucht eine `.ovpn`-Datei mit `dev tun` von einem beliebigen Anbieter, die Anmeldung in `auth.txt` daneben (`chmod 600`).

- [ ] `sudo kaskade`, den Server wählen, `c`. ➜ Verbunden innerhalb von 30 s; `/run/kaskade/openvpn.log` endet mit
      „Initialization Sequence Completed“.
- [ ] Ein falsches Passwort in `auth.txt` schreiben und neu verbinden. ➜ Eine verständliche Meldung, und Tor startet nicht.
- [ ] Kill-Switch und Beenden wie in Punkt 3.

## 6. Desktop: AmneziaWG

Braucht das AmneziaWG-Kernelmodul, `amneziawg-tools` und eine Config mit `Jc`, `S1`, `H1` … von einem AmneziaVPN-Server.

- [ ] `sudo kaskade --doctor` ➜ „der Kernel kann AmneziaWG“.
- [ ] Verbinden, Kill-Switch und Beenden wie in Punkt 3.

## 7. WebTunnel-Bridges

Bridges der Art *webtunnel* gibt es auf [bridges.torproject.org](https://bridges.torproject.org).

- [ ] App: *Extras → Bridges → Eigene*, die Zeilen einfügen, verbinden. ➜ Tor kommt auf 100 %.
- [ ] Desktop: die Zeilen in `~/.config/kaskade/bridges.txt` schreiben, dann `o` → Bridges → eigene, `c`.
      ➜ Dasselbe Ergebnis. `kaskade --doctor` sagt, ob ein Programm für WebTunnel installiert ist.

## 8. Benachrichtigungen unter sudo und der Systemdienst

- [ ] Mit `sudo kaskade` starten und in `o` die Benachrichtigungen einschalten. ➜ Der Desktop zeigt eine Probemeldung.
- [ ] Verbinden, dann `kas0` wie in Punkt 3 entfernen. ➜ Eine Benachrichtigung über den Kill-Switch und eine, wenn
      kaskade wieder verbunden ist.
- [ ] `sudo systemctl enable --now kaskade@$USER` ➜ `journalctl -u kaskade@$USER -f` zeigt die Verbindung.
- [ ] Den Rechner neu starten. ➜ Der Dienst verbindet sich wieder, ohne Anmeldung.
- [ ] `sudo systemctl disable --now kaskade@$USER` ➜ `ip netns list` zeigt `kaskade` nicht mehr.

## 9. macOS und Windows

Installiert wie in der [README](../README.de.md#macos-und-windows-nur-tor) beschrieben:

- [ ] `kaskade --doctor` ➜ Tor wird gefunden, startet und kennt die Länder.
- [ ] Mit einem gewählten Exit-Land verbinden. ➜ Die Prüfung findet einen Exit in diesem Land.
- [ ] In `o` eine eingebaute Bridge einschalten. ➜ Tor kommt auf 100 %.
- [ ] Mit `b` den Tor Browser öffnen. ➜ Er nutzt das Tor von kaskade.
- [ ] Das Fenster schließen, während kaskade verbunden ist. ➜ Kein `tor`-Prozess bleibt übrig.
