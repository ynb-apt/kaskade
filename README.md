<h1 align="center">kaskade</h1>

<p align="center">
  <b>Tor with hand-picked entry, middle and exit countries, as a terminal UI with a world map.</b><br>
  Optionally behind WireGuard (Mullvad/Proton) · bridges · HTTP proxy · Tor Browser · any program over Tor ·
  <a href="#android-app-preview">Android app</a>
</p>

<p align="center">
  <a href="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ynb-apt/kaskade/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ynb-apt/kaskade"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust">
  <img alt="Linux and Android" src="https://img.shields.io/badge/platform-Linux%20%7C%20Android-informational?logo=linux&logoColor=white">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
</p>

<p align="center"><b>English</b> · <a href="README.de.md">Deutsch</a></p>

<p align="center">
  <img src="docs/demo.gif" width="100%"
       alt="Demo: search for Switzerland, set it as exit country, connect through a WireGuard VPN, then exclude the Five Eyes countries live">
</p>

kaskade runs its own Tor instance and lets you decide, per role, which countries Tor may use: click a
country on the map and choose **Entry**, **Middle**, **Exit** or **never**. Changes apply live, without
restarting Tor. It feels like a VPN app: pick a profile, connect, see where your traffic leaves the network.

```
Tor:             You ➜ [VPN (optional)] ➜ [Bridge] / Entry ➜ Middle ➜ Exit
                                         countries per role, some never
over Tor:        Tor Browser (b), SOCKS :9250, HTTP proxy :9252, "program over Tor" (r)
other programs:  You ➜ Internet (direct, the VPN only applies to Tor)
```

> [!NOTE]
> The interface speaks English and German and follows your system language (`LANG`).
> Switch it in Extras (`o` → `Language · Sprache`, remembered) or for one session with `--lang en`.

## Quick start

1. Start `kaskade` (with VPN: `sudo kaskade`).
2. Press `/`, type `switzerland`, press `Enter` twice: Switzerland is now the exit country.
   (Or click it on the map.)
3. `c` connects. The status line then shows `● Connected  Exit Switzerland  …  0:00:12  ↓ 1.2 MB/s ↑ 40 kB/s`.
4. `b` starts Tor Browser through kaskade's Tor. Point other programs at SOCKS `127.0.0.1:9250` or the
   HTTP proxy `127.0.0.1:9252`, or start them over Tor with `r` (see [below](#using-programs-over-tor)).
5. Like the combination? `p`, `s`, type a name, `Enter`. From now on `1` loads and connects it with one key.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/menu.png" alt="Role menu after clicking Germany: use as entry, middle or exit, never use"></td>
    <td width="50%"><img src="docs/screenshots/extras.png" alt="Extras dialog: Tor Browser, program over Tor, speed test, block countries, bridges, auto-reconnect, notifications, route timer, HTTP proxy, colors, language"></td>
  </tr>
  <tr>
    <td align="center">Click a country, choose its role</td>
    <td align="center">Extras (<code>o</code>)</td>
  </tr>
</table>

<sub>All images show example data (`tools/screenshots.sh`); IP addresses are from documentation ranges (RFC 5737).</sub>

## Installation

### Debian and Ubuntu package

The `.deb` contains the static binary, both man pages and tab completion; `apt` installs `tor` along with it:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb.sha256
sha256sum -c kaskade-x86_64-linux.deb.sha256
sudo apt install ./kaskade-x86_64-linux.deb
```

For 64-bit ARM (e.g. Raspberry Pi 4/5) replace `x86_64` with `aarch64`. There is no apt repository, so
updates are not automatic: install the `.deb` of a new release the same way. The optional tools for VPN,
bridges and Tor Browser are listed [below](#runtime-dependencies-debianubuntu).

### Prebuilt binary

Static binaries (musl) for Linux x86_64 and aarch64, no dependencies besides the tools below:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz.sha256
sha256sum -c kaskade-x86_64-linux.tar.gz.sha256
tar xzf kaskade-x86_64-linux.tar.gz
sudo install -m 755 kaskade-*-x86_64-linux/kaskade /usr/local/bin/
```

For 64-bit ARM (e.g. Raspberry Pi 4/5) replace `x86_64` with `aarch64`.
The archive also contains the man page and tab completion, see [below](#man-page-and-tab-completion).

### With cargo

```bash
cargo install --locked kaskade
```

Needs Rust 1.85 or newer and installs only the binary, to `~/.cargo/bin`. For `sudo kaskade` call it as
`sudo ~/.cargo/bin/kaskade`, or copy it to `/usr/local/bin`.

### Runtime dependencies (Debian/Ubuntu)

```bash
sudo apt install tor                         # required
sudo apt install wireguard-tools             # only for the VPN
sudo apt install nftables                    # only for "program over Tor"
sudo apt install obfs4proxy snowflake-client # only for bridges (obfs4 and meek, Snowflake)
sudo apt install torbrowser-launcher         # only for Tor Browser (run torbrowser-launcher once)
sudo apt install libnotify-bin               # optional, for notifications (else gdbus is used, usually there)
sudo systemctl disable --now tor             # optional, the system Tor is not needed
```

`MiddleNodes` exists since Tor 0.4.3. If your Tor does not know it
(`tor --list-torrc-options | grep MiddleNodes`), the middle role is greyed out and the log says why.

### From source

Needs Rust 1.85 or newer (Debian 13: `sudo apt install cargo`).

```bash
git clone https://github.com/ynb-apt/kaskade.git
cd kaskade
cargo build --release
./target/release/kaskade
```

### Man page and tab completion

The Debian package installs both. Otherwise, from the unpacked archive or the source folder:

```bash
sudo install -Dm644 man/kaskade.1 /usr/local/share/man/man1/kaskade.1
sudo install -Dm644 man/de/kaskade.1 /usr/local/share/man/de/man1/kaskade.1
sudo install -Dm644 completions/kaskade.bash /usr/local/share/bash-completion/completions/kaskade
sudo install -Dm644 completions/_kaskade /usr/local/share/zsh/site-functions/_kaskade
```

`man kaskade` then works (in German with a German `LANG`). Bash and zsh complete options, map styles,
languages and the names of your saved profiles (`kaskade --profile <Tab>`); open a new shell first.

### Verifying a download

GitHub Actions builds every release file from the tagged source, and for each archive and Debian package
GitHub signs a build attestation (Sigstore). With the [GitHub CLI](https://cli.github.com) you can check
that a file comes from this repository's release workflow and was not changed afterwards:

```bash
gh attestation verify kaskade-x86_64-linux.deb --repo ynb-apt/kaskade
```

The output names the workflow and the commit that built the file. Releases from 1.2.1 on have attestations.
`gh attestation` needs GitHub CLI 2.49 or newer; Debian 13 ships 2.46, newer versions are at
[cli.github.com](https://cli.github.com).

## Android app (preview)

kaskade also runs on Android phones, as a VPN app without root, e.g. on GrapheneOS. It sends the
traffic of all apps through Tor and has the same choice of entry, middle, exit and "never" countries,
on a world map you can tap and zoom. Changes apply live.

<p align="center">
  <img src="docs/screenshots/android/connected.png" width="24%" alt="Connected: status ring, live traffic, path on the map and as a cascade">
  <img src="docs/screenshots/android/connecting.png" width="24%" alt="Connecting: Tor bootstrap progress">
  <img src="docs/screenshots/android/countries.png" width="24%" alt="Choosing exit countries on the map and in the list with relay counts">
  <img src="docs/screenshots/android/log.png" width="24%" alt="Log with share button">
</p>

```
Android:  apps ➜ VPN interface ➜ hev-socks5-tunnel ➜ Tor (inside the app) ➜ Entry ➜ Middle ➜ Exit
```

**Install:** download `kaskade-android-arm64.apk` and its `.sha256` from the
[latest release](https://github.com/ynb-apt/kaskade/releases/latest), check the checksum and open the APK
on the phone (allow installing from your browser or file manager once). For automatic updates add
`https://github.com/ynb-apt/kaskade` to [Obtainium](https://obtainium.imranr.dev/).
`gh attestation verify kaskade-android-arm64.apk --repo ynb-apt/kaskade` checks where it was built.
While the app only comes as a pre-release, it is in the [list of releases](https://github.com/ynb-apt/kaskade/releases)
rather than under "latest release"; in Obtainium, turn on *Include prereleases* for it. Every version is
signed with the same key, so updates replace the app without losing its settings.

**Recommended:** in Android's settings under VPN, set kaskade as *always-on VPN* and turn on *Block
connections without VPN*. Then nothing leaves the phone outside Tor, also while Tor is still starting.

How it works:

- Tor runs inside the app: [tor-android](https://github.com/guardianproject/tor-android) from the
  Guardian Project, the same library Orbot uses. Its own connections are the only ones that bypass the VPN.
- [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) connects the VPN interface to Tor's
  SOCKS port. DNS stays in the tunnel: names are resolved by the exit relay, `.onion` addresses work.
- IPv6 is captured as well. UDP other than DNS is dropped because Tor cannot carry it; most apps fall back
  to TCP (QUIC → HTTPS), voice and video calls over UDP do not work.

Limitations of this first version: no WireGuard in front of Tor and no bridges yet, only 64-bit ARM
(every current phone). It is new and much less tested than [Orbot](https://orbot.app/) or the Tor
Project's own [Tor VPN](https://support.torproject.org/tor-vpn/) beta, so do not rely on it if your
safety depends on it. As with every VPN, apps can still identify the phone by other means (accounts,
device IDs). And fixed countries make you easier to tell apart from other Tor users, see
[above](#privacy-notes-on-choosing-countries).

## Usage

```bash
kaskade          # Tor only, no root needed
sudo kaskade     # with VPN (WireGuard and network namespaces need root)
```

For the VPN start it **with `sudo`** (not from a root shell): only then does Tor still run as your user.
Without root the VPN section is greyed out.

| Option | Effect |
|---|---|
| `--configs <dir>` | WireGuard configs (default: `~/.config/kaskade`) |
| `--socks-port <port>` | Tor SOCKS port (default: 9250) |
| `--control-port <port>` | Tor control port (default: 9251) |
| `--http-port <port>` | HTTP proxy (default: SOCKS port + 2, i.e. 9252; can be turned off in Extras) |
| `--tor-browser <dir>` | look for Tor Browser there instead of the usual places |
| `--marker <style>` | map style `braille` (default), `halfblock` or `dot` |
| `--lang <de\|en>` | interface language for this session (default: the choice from Extras, else the system language) |
| `--allow-tor-without-vpn` | configs exist, but Tor may run without VPN |
| `-c`, `--connect` | connect right after start |
| `--profile <name\|no>` | start with a saved profile and connect, e.g. `--profile 1` |
| `-V`, `--version` | print the version |

### Keys

`?` shows all of this inside the TUI.

| Key | Action |
|---|---|
| `c` / `d` | connect (or apply a VPN change) / disconnect everything |
| `1`–`9` | load profile and connect |
| `p` | profiles: load (`Enter`, `1`–`9`), save (`s`), delete (`Del`, twice) |
| `/` | search a country (English or German name, ISO code, `holland`, `england`, …) |
| `o` | Extras (Tor Browser, program over Tor, speed, exclude countries, bridges, …) |
| `b` / `r` / `t` | start Tor Browser / start a program over Tor / speed test |
| `Tab` / `Shift+Tab` | next / previous relay country (sorted by relay count) |
| `Enter` / `Space` | role menu for the country |
| in the menu `↑↓` `Enter`, `e` `m` `x`, `n`, `r`, `Esc` | choose; toggle entry/middle/exit; never use; remove; cancel |
| `Del` | remove the country from all roles |
| `a` | all roles back to automatic |
| arrows, `+` `-` | pan / zoom the map |
| `0` / `w` | Europe / world view |
| `m` | map style Braille → HalfBlock → Dot |
| `n` / `i` | new Tor route / check exit and IP now |
| `s` / `v` | next VPN server across all providers (incl. "no VPN") / expand VPN list |
| `l` | collapse/expand the log |
| `q` | quit: disconnects Tor and VPN |

| Mouse | Action |
|---|---|
| click a country | role menu right at the click |
| click a chip (`DE ×`) | remove the country from that role; in the `Never` row: allow it again |
| hover a country | full name on the map, details in the side panel |
| drag / scroll wheel | pan / zoom the map |
| drag a border | resize map, side panel, log or panel sections (saved); double-click resets |
| click `○ Disconnected` / `● Connected` | connect / disconnect |
| click a profile | load profile and connect |

## Features

- **Roles per country:** clicking a country opens a menu at the click position:
  `As entry (guard)` · `As middle` · `As exit` · `Never use` · `Remove`.
  Several countries per role work, e.g. exit = {DE, NL, CH}. No choice means automatic.
  If a country has no relays for a role, the entry is greyed out and says why.
- **Live, no restart:** every change is a single
  `SETCONF EntryNodes=… MiddleNodes=… ExitNodes=… ExcludeNodes=… StrictNodes=…` on the control port.
  kaskade then closes existing circuits for normal traffic (`GENERAL` and conflux) and sends
  `SIGNAL NEWNYM`. Without closing them, Tor would keep using old circuits for a while. Running
  downloads break on a change, onion services don't.
- **Automatic check:** after connecting, after every role change and after `n`, kaskade asks
  `check.torproject.org` through the SOCKS port and looks up the exit IP's country in Tor's own GeoIP
  database: `✓ over Tor, exit … (Switzerland) matches the selection`.
  A mismatch shows a red `✗`. `i` checks again and also shows your IP without Tor.
- **Real relay data:** after bootstrapping kaskade reads the consensus (`GETINFO ns/all` + `ip-to-country`)
  and counts relays, guards, exits and consensus bandwidth per country. The side panel shows each country's
  share of Tor's exit capacity and the fastest exit countries. Cached in `~/.cache/kaskade/relays.tsv`.
- **Profiles:** save a combination of countries (plus VPN server, bridges and route timer) under a name.
  The first nine are in the side panel and load with `1`–`9`, including connecting. Stored in
  `~/.config/kaskade/profiles.conf`. Bridges are only stored when they are on, so loading a profile never
  turns them off behind your back.
- **Status like a VPN app:** `● Connected` / `◐ Connecting 45%` / `○ Disconnected` (clickable), with real exit
  country, VPN, SOCKS address, connection time and current data rate over Tor.
- **Map:** coastlines and borders as lines (Natural Earth 1:50m), Braille, HalfBlock or Dot style. The live
  route is drawn as arcs with direction arrows (Guard → Middle → Exit), hops outside the view as arrows at
  the edge.
- **VPN optional and only for Tor:** without configs Tor connects directly. With configs the order is
  "VPN first, then Tor", and Tor runs in its own network namespace whose only way out is the VPN
  (hard kill switch). All other programs stay direct.
- **Own Tor instance** (SOCKS `127.0.0.1:9250`, HTTP proxy `127.0.0.1:9252`), running as your user, never
  as root, and exiting together with kaskade.
- **Remembers your last choice:** countries, VPN server, map style, layout and Extras are back on next start.
- **English and German:** interface, log and error messages in both languages, country names and number
  formats included. Search finds countries by their English and German names.
- **Notifications:** a desktop message when the connection drops, the VPN fails (kill switch), the exit is
  in the wrong country, and when everything is back. Sent with `notify-send` or, if that is missing, `gdbus`;
  under `sudo` as your user. Can be turned off in Extras.
- **Tor version check:** after connecting, kaskade asks Tor whether the network still recommends its version
  and warns in the log if it is old or obsolete.
- **Light terminals and `NO_COLOR`:** Extras → Colors switches between dark, light and no colors.
  Without a choice, kaskade follows [`NO_COLOR`](https://no-color.org).

<p align="center"><img src="docs/screenshots/light.png" width="80%" alt="kaskade in the light color scheme"></p>

## Extras (`o`)

One dialog for everything beyond "choose countries and connect". `↑↓` selects, `Enter` or click starts
or toggles, `←→` steps values. Settings are stored in `~/.config/kaskade/ui.toml`.

| Row | Key | What it does |
|---|---|---|
| Start Tor Browser | `b` | starts your Tor Browser with kaskade's Tor instead of its own ([details](#using-programs-over-tor)) |
| Run a program over Tor … | `r` | asks for a command (e.g. `thunderbird`) and runs it in a network that only knows Tor (needs `sudo`) |
| Test speed | `t` | downloads for 10 s over the current route; Mbit/s in the route title, time to first byte in the log |
| Block countries | | exclude countries: off → Five Eyes → Nine Eyes → Fourteen Eyes → off |
| Bridges | | off → obfs4 → Snowflake → meek → custom (`bridges.txt`); restarts Tor |
| Auto-reconnect | | on by default: after a Tor or VPN failure, retry after 5, 10, 20, 40, then every 60 s |
| Notifications | | on by default: desktop message on drops, VPN failure, a wrong exit and when the connection is back; turning it on sends a test message |
| New route every | | off / 10 / 30 / 60 min, like `n`; open connections stay |
| HTTP proxy | | on (default) / off; restarts Tor |
| Colors | | dark / light / no colors; without a choice `NO_COLOR` applies |
| Language · Sprache | | English / Deutsch, switches at once and is remembered |

**Excluding countries** sets `ExcludeNodes` with `StrictNodes 1`: Tor then uses no relays there, in no role,
not even for internal circuits. Five Eyes = US, GB, CA, AU, NZ; Nine Eyes adds DK, FR, NL, NO; Fourteen Eyes
adds DE, BE, IT, ES, SE. Tor then also excludes relays with unknown country (`GeoIPExcludeUnknown auto`).
If less than 50 % of exit capacity remains, kaskade warns. Single countries are excluded via the role menu.

**Bridges** hide that you use Tor and help against censorship. The built-in obfs4, Snowflake and meek bridges
are the same as in Tor Browser. meek goes through a CDN: slow, but the last resort when obfs4 and Snowflake are
blocked (needs `obfs4proxy`). Own bridges (e.g. from <https://bridges.torproject.org>) go line by line into
`~/.config/kaskade/bridges.txt`. With bridges, the bridge is the first hop, so entry countries don't apply.

**WebTunnel** bridges look like ordinary HTTPS. There are no built-in ones: the Tor Project hands them out
one by one so censors cannot collect them as a list. Get some at <https://bridges.torproject.org> (choose
WebTunnel), put them into `bridges.txt` and pick Bridges → custom. They need `webtunnel-client`
(`sudo apt install webtunnel`, Debian 14 and newer) or `lyrebird`; kaskade also uses the `lyrebird` that comes
with Tor Browser, for every transport.

**Speed test** downloads from `speed.cloudflare.com` (fallback: `fsn1-speed.hetzner.com`) through the SOCKS
port, i.e. over the same route as your programs.

## Privacy notes on choosing countries

> [!IMPORTANT]
> The Tor Project generally advises against restricting relay countries: a smaller choice of relays makes
> you easier to single out. kaskade is meant for people who know why they want it, for example to keep
> relays in certain countries out of their circuits, for geo-testing, or to learn how Tor routes traffic.
> It is **not** more anonymous than plain Tor Browser.

kaskade shows these warnings in the roles panel:

- **Fixing entry countries replaces your guards.** Tor otherwise keeps the same few randomly chosen guards
  for months. Fixed entry countries make you easier to recognise and shrink the crowd you hide in.
- **Entry and exit in the same country:** an observer in that country sees both ends of your connection.
  kaskade warns about the same country and, for the live route, about guard and exit in the same /16.
- **Too few relays:** with fewer than 5 matching relays per role kaskade warns; with very few, Tor may not
  build a circuit at all.
- A fixed exit country is good for geo-unblocking, not for maximum anonymity.
- **Excluding countries is no protection from intelligence services as such.** Traffic can still cross
  their networks (submarine cables, transit); it only keeps relays there out of your route.

## VPN setup (optional)

With a VPN your ISP only sees a connection to the VPN server, not that you use Tor, and the Tor guard sees
the VPN server's IP instead of yours: **You → VPN → Guard → Middle → Exit**.

The VPN applies **only to Tor**:

- kaskade creates the WireGuard interface `kas0` and moves it into its own network namespace `kaskade`,
  where it is the only interface besides `lo` and the only route.
- Tor runs in that namespace. Without the VPN it has **no way out at all**: a hard kill switch without any
  firewall rules.
- SOCKS and control port stay reachable at `127.0.0.1:9250`/`9251`: Tor listens on Unix sockets in the
  namespace, kaskade forwards the usual ports.
- Nothing else on your system changes: no routing rules, no DNS, no firewall.

```
~/.config/kaskade/
├── mullvad/
│   ├── de-fra-wg-001.conf
│   └── ch-zrh-wg-001.conf
└── proton/
    ├── NL-FREE-12.conf
    └── laptop.conf          ← any name, the country is read from the config
```

Each subfolder is a provider. The files contain your private key: `chmod 600 ~/.config/kaskade/*/*.conf`.

**Proton VPN** (works with the free plan): sign in at <https://account.protonvpn.com> → **Downloads** →
**WireGuard configuration**, enter a name, platform **GNU/Linux**, pick a server, **Create**, **Download**.
Repeat for more servers (one config per server). Move the files to `~/.config/kaskade/proton/`.
Free plans allow **one** simultaneous connection.

**Mullvad:** Account → WireGuard configuration → Linux → choose servers, download the ZIP and unpack it to
`~/.config/kaskade/mullvad/`.

Then `sudo kaskade`, `v` expands the VPN section, `s` picks a server, `c` connects.

kaskade checks each config: the server's country (Proton server name, file name, or Tor's GeoIP), a full
tunnel (`AllowedIPs = 0.0.0.0/0`), and a real **handshake**: it waits up to 10 s for the first one and
otherwise tears the VPN down and does not start Tor. While connected it checks every 15 s that the server
still answers. `Table`, `PreUp`/`PostUp` are ignored (kaskade does not use wg-quick); `DNS` only applies
inside the namespace.

## Using programs over Tor

- **Tor Browser** (recommended, because of its fingerprinting protection): `b`. kaskade finds it in the
  torbrowser-launcher folder, `~/tor-browser*`, `~/Downloads/tor-browser*`, `~/Desktop` and
  `/opt/tor-browser`, or where `--tor-browser` points. It runs as your user with `TOR_SKIP_LAUNCH=1` and
  gets SOCKS port, control port and cookie from kaskade, so it uses your country choice and the VPN.
- **HTTP proxy** `127.0.0.1:9252` for programs without SOCKS (apt, git, many libraries):
  `https_proxy=http://127.0.0.1:9252 curl https://check.torproject.org/api/ip`. Hostnames go to Tor, so DNS
  goes over Tor too.
- **Program over Tor** (`r`, needs `sudo`): runs any program (e.g. `thunderbird`) as your user in its own
  network namespace `kaskade-app` whose only way out is Tor: TCP goes to Tor's `TransPort`, DNS to Tor's
  `DNSPort` (including `.onion`), everything else (UDP, IPv6) is blocked. The program needs no proxy settings.
- **curl:** `curl --socks5-hostname 127.0.0.1:9250 https://check.torproject.org/api/ip`
- **CLI tools:** `torsocks` or `proxychains` on port 9250.

A normal Firefox over Tor is easy to fingerprint. For anonymity use Tor Browser.

## What runs as root

- Without `sudo` nothing runs as root, and the VPN and "program over Tor" are disabled.
- With `sudo`, kaskade itself runs as root because it creates the WireGuard interface, the network
  namespaces `kaskade`/`kaskade-app`, a veth pair and nftables rules for the app namespace.
  **Tor, Tor Browser and programs started with `r` run as your user** (taken from `SUDO_UID`).
- Besides the namespaces themselves (managed with `ip netns`), it writes only to `/run/kaskade`,
  `/etc/netns/kaskade*` and your `~/.config/kaskade` / `~/.cache/kaskade` (still owned by you).
  System routing and DNS stay untouched; the only firewall rules are kaskade's own nftables tables
  `kaskadeapp` for "program over Tor". Namespaces and interfaces are removed on exit; leftovers
  from a crash are cleaned up on the next start (or `sudo ip netns del kaskade`).

## Honest limitations

- The **VPN only applies to Tor.** Programs without proxy settings go out directly, even with VPN.
- **Program over Tor:** if the same program is already running, the new call often just hands over to the
  running instance, which is *not* over Tor (Firefox, Chromium, many messengers). Close it first or use a
  separate profile. The program still sees your files and your session's D-Bus.
- Countries come from Tor's own GeoIP database, which can be wrong for single relays.
- Desktop: Linux only. Tested against a real Tor (control protocol, roles, `ExcludeNodes`, HTTP proxy, speed test,
  auto-reconnect, program over Tor in a user namespace, the built-in obfs4, Snowflake and meek bridges, the
  version check) and a local WireGuard server; notifications on a KDE desktop. Not yet tested: the namespace
  VPN against a real Proton server, WebTunnel bridges, notifications under `sudo`; reports welcome.

## Development

| File | Contents |
|---|---|
| `main.rs` | arguments, root/sudo detection, saved state and profiles, relay cache, event loop |
| `app.rs` | state, keyboard, mouse, role popup, dialogs, draggable borders, map view |
| `ui.rs` | rendering with ratatui: status line, map, side panel, dialogs |
| `worker.rs` | background thread: VPN/Tor, auto-reconnect, route timer, relay data, checks, speed test |
| `tor.rs` | starting Tor (direct or in the VPN namespace), control port client |
| `vpn.rs` | finding and checking configs, VPN namespace, handshake |
| `fwd.rs` | port forwarding to Tor's Unix sockets, HTTP proxy → SOCKS |
| `appnet.rs` | "program over Tor": namespace `kaskade-app`, veth, nftables, start as user |
| `selection.rs`, `relays.rs`, `store.rs` | role selection and warnings, consensus parser, config files |
| `bridges.rs`, `browser.rs` | built-in bridges, finding transports and Tor Browser, starting Tor Browser |
| `notify.rs`, `theme.rs` | desktop notifications (notify-send or gdbus), color schemes (dark, light, none) |
| `countries.rs`, `geo.rs` | country table (German and English names), world map lines from `assets/world.bin` |
| `i18n.rs` | interface language: `t!("Deutsch", "English")` next to each other in the code |
| `screenshots.rs` | test-only: example states in both languages as HTML for `tools/screenshots.sh` |
| `completions/`, `man/` | bash and zsh completion, man pages in English and German |
| `tools/deb.sh`, `tools/aur.sh` | Debian package from a built binary; `PKGBUILD` and `.SRCINFO` for the AUR package `kaskade-tor-bin` |
| `android/` | Android app in Kotlin (Jetpack Compose): `VpnService`, Tor via tor-android, hev-socks5-tunnel as a git submodule; the country table is generated from `countries.rs`, the map is the same `assets/world.bin` |

```bash
cargo test                          # 91 unit and layout tests (140×45, 100×30, 80×24, both languages, all color schemes)
cargo test -- --ignored --nocapture # live tests: real tor, built-in bridges, a desktop notification, README images
cargo clippy --all-targets -- -W clippy::incompatible_msrv
tools/screenshots.sh                # regenerate README images in both languages (needs Chrome/Chromium and ffmpeg)
git submodule update --init --recursive && cd android
./gradlew testDebugUnitTest assembleDebug  # Android app: unit tests and APK (needs JDK 17+, Android SDK, NDK 28.2)
./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'  # Android images for both READMEs, without a phone
```

GitHub Actions builds and tests every push with Rust 1.85 and current stable, including the crates.io
package, an install of the Debian package and the Android app. Publishing a GitHub release builds the static
binaries, Debian packages and the signed APK and attests them (`.github/workflows/release.yml`). Code comments are in German, the interface
is English and German (new texts need both); issues and pull requests in English or German are welcome.

## License

GPL-3.0-or-later, see [`LICENSE`](LICENSE). The built-in map data is public domain.

The Android app also contains [Tor](https://www.torproject.org/) through tor-android (BSD-3-Clause),
[hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) (MIT, with lwIP under BSD-3-Clause) and the
[Hack](https://sourcefoundry.org/hack/) font (MIT and Bitstream Vera License); the texts for the tunnel and the
font are inside the APK under `assets/licenses/`.

## Map data

Coastlines and borders come from [Natural Earth](https://www.naturalearthdata.com/) (1:50m, public domain),
simplified to about 2 km by `tools/ne_to_bin.py` and embedded as `assets/world.bin`. kaskade downloads nothing
at runtime for the map. Borders in disputed areas follow Natural Earth.
