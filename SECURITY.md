# Security policy

kaskade starts Tor, handles WireGuard keys and, under `sudo`, creates network namespaces and firewall rules.
Reports about security problems are very welcome.

## Reporting a vulnerability

Please report it **privately** through GitHub:
[Report a vulnerability](https://github.com/ynb-apt/kaskade/security/advisories/new)
(tab *Security* → *Report a vulnerability*). Please do not open a public issue for it. English and German
are both fine.

Helpful to include:

- the version (`kaskade --version`, or the version at the top of the Android app),
- how to reproduce the problem,
- what an attacker could gain, e.g. traffic leaving outside Tor or the VPN, or code running as root.

Remove private keys, your IP address and other personal data from logs before you attach them.

## Supported versions

Fixes go into the newest release, for the desktop version and the Android app. Older versions do not get
separate fixes.

## Scope

- **In scope:** kaskade itself (the desktop version in `src/`, the Android app in `android/`), the
  release workflow and the published files.
- **Out of scope:** bugs in Tor, tor-android, hev-socks5-tunnel or WireGuard themselves; please report those
  to their projects. If kaskade uses one of them in an unsafe way, that is in scope.

---

**Deutsch:** Sicherheitslücken bitte nicht in einem öffentlichen Issue melden, sondern privat über
[Report a vulnerability](https://github.com/ynb-apt/kaskade/security/advisories/new). Deutsch und Englisch
sind beide willkommen. Bitte Version, Schritte zum Nachstellen und die möglichen Folgen angeben, und private
Schlüssel, die eigene IP-Adresse und andere persönliche Daten vorher aus Logs entfernen.
