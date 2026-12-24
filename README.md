<h1 align="center">kaskade</h1>

<p align="center">
  <b>Tor with hand-picked entry, middle and exit countries.</b><br>
  A terminal UI with a world map for Linux, macOS and Windows, and a VPN app for Android.
</p>

<p align="center">
  <a href="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ynb-apt/kaskade/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/ynb-apt/kaskade/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/ynb-apt/kaskade"></a>
  <a href="https://crates.io/crates/kaskade"><img alt="crates.io" src="https://img.shields.io/crates/v/kaskade?logo=rust"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust">
  <img alt="Linux, macOS, Windows and Android" src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20Android-informational">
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

- **Countries per role:** several per role, or "never" for single countries and whole groups such as the
  Five Eyes. kaskade checks the real exit country after every change, shows how much choice your countries leave
  Tor, and warns about choices that hurt anonymity.
- **A VPN in front of Tor (optional):** WireGuard, AmneziaWG or OpenVPN, e.g. Mullvad (set up with one
  command) or Proton, in its own network namespace with a hard kill switch. The rest of your system stays
  untouched.
- **Everything around it:** bridges (obfs4, Snowflake, meek, WebTunnel), an HTTP proxy, Tor Browser with your
  country choice, and any program over Tor in a network that only knows Tor.
- **[Android app](#android-app-preview) (preview):** sends all apps through Tor, with the same country choice,
  bridges and WireGuard in front of Tor, no root needed. From kaskade's own F-Droid repository or with Obtainium.
- English, German, Spanish and French (the app also Persian), static Linux binaries, builds for macOS and Windows
  (Tor only), Debian and RPM packages, signed and attested releases, APKs you can rebuild yourself.

```
Tor:             You ➜ [VPN (optional)] ➜ [Bridge] / Entry ➜ Middle ➜ Exit
                                         countries per role, some never
over Tor:        Tor Browser (b), SOCKS :9250, HTTP proxy :9252, "program over Tor" (r)
other programs:  You ➜ Internet (direct, the VPN only applies to Tor)
```

**Contents:** [Quick start](#quick-start) · [Installation](#installation) · [Android app](#android-app-preview) ·
[Usage](#usage) · [Features](#features) · [Extras](#extras-o) · [Privacy notes](#privacy-notes-on-choosing-countries) ·
[VPN setup](#vpn-setup-optional) · [Programs over Tor](#using-programs-over-tor) · [Root](#what-runs-as-root) ·
[Limitations](#honest-limitations) · [Security](#security) · [Development](#development) · [License](#license)

## Quick start

1. Start `kaskade` (with VPN: `sudo kaskade`) after [installing it](#installation).
2. Press `/`, type `switzerland`, press `Enter` twice: Switzerland is now the exit country.
   (Or click it on the map.)
3. `c` connects. The status line then shows `● Connected  Exit Switzerland  …  0:00:12  ↓ 1.2 MB/s ↑ 40 kB/s`.
4. `b` starts Tor Browser through kaskade's Tor. Point other programs at SOCKS `127.0.0.1:9250` or the
   HTTP proxy `127.0.0.1:9252`, or start them over Tor with `r` (see [below](#using-programs-over-tor)).
5. Like the combination? `p`, `s`, type a name, `Enter`. From now on `1` loads and connects it with one key.

> [!NOTE]
> The interface speaks English, German, Spanish and French and follows your system language (`LANG`).
> Switch it in Extras (`o` → `Language · Sprache`, remembered) or for one session with `--lang en`.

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

The desktop version runs on Linux (x86_64 and 64-bit ARM); on [macOS and Windows](#macos-and-windows-tor-only) it runs
Tor only, without the VPN. For phones see the [Android app](#android-app-preview).

### Debian and Ubuntu package

Install the `.deb` of the newest release:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.deb.sha256
sha256sum -c kaskade-x86_64-linux.deb.sha256
sudo apt install ./kaskade-x86_64-linux.deb
```

The package contains the static binary, both man pages, tab completion and the systemd units (not enabled);
`apt` installs `tor` along with it. For an update, install the `.deb` of the new release the same way. For
64-bit ARM (e.g. Raspberry Pi 4/5) replace `x86_64` with `aarch64`. The optional tools for VPN, bridges and
Tor Browser are listed [below](#runtime-dependencies-debianubuntu).

### RPM package (Fedora, openSUSE)

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.rpm
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.rpm.sha256
sha256sum -c kaskade-x86_64-linux.rpm.sha256
sudo dnf install ./kaskade-x86_64-linux.rpm
```

Same contents as the Debian package; `dnf` installs `tor` along with it (RHEL, Alma and Rocky Linux: from
EPEL). On openSUSE: `sudo zypper install --allow-unsigned-rpm ./kaskade-x86_64-linux.rpm`. For 64-bit ARM
replace `x86_64` with `aarch64`. There is no dnf repository: install the RPM of a new release the same way.

### Prebuilt binary

Static binaries (musl) for Linux x86_64 and aarch64, no dependencies besides the tools below:

```bash
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-x86_64-linux.tar.gz.sha256
sha256sum -c kaskade-x86_64-linux.tar.gz.sha256
tar xzf kaskade-x86_64-linux.tar.gz
sudo install -m 755 kaskade-*-x86_64-linux/kaskade /usr/local/bin/
```

For 64-bit ARM replace `x86_64` with `aarch64`. The archive also contains the man pages and tab completion,
see [below](#man-page-and-tab-completion).

### With cargo

```bash
cargo install --locked kaskade
```

Needs Rust 1.85 or newer and installs only the binary, to `~/.cargo/bin`. For `sudo kaskade` call it as
`sudo ~/.cargo/bin/kaskade`, or copy it to `/usr/local/bin`.

### From source

Needs Rust 1.85 or newer (Debian 13: `sudo apt install cargo git`).

```bash
git clone https://github.com/ynb-apt/kaskade.git
cd kaskade
cargo build --release
./target/release/kaskade
```

### macOS and Windows (Tor only)

There kaskade does everything that needs nothing but Tor: countries per role, blocked countries, bridges,
the HTTP proxy, Tor Browser, speed test, connections, profiles and the headless mode. The VPN in front of
Tor, "program over Tor" and notifications need Linux (network namespaces, D-Bus); VPN configs in the config
folder are ignored with a note. No `sudo` needed.

**macOS** (one binary for Apple chips and Intel):

```bash
brew install tor
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-macos.tar.gz
curl -LO https://github.com/ynb-apt/kaskade/releases/latest/download/kaskade-macos.tar.gz.sha256
shasum -a 256 -c kaskade-macos.tar.gz.sha256
tar xzf kaskade-macos.tar.gz
sudo install -m 755 kaskade-*-macos/kaskade /usr/local/bin/
```

The binary is not signed by Apple: downloaded with a browser instead of `curl`, macOS only starts it after
`xattr -d com.apple.quarantine kaskade`. `cargo install --locked kaskade` works as well. Bridges use
`lyrebird` from Tor Browser in `/Applications`.

**Windows** (x86_64, Windows 10 or 11; the map looks best in Windows Terminal):

1. Download the *Tor Expert Bundle* for Windows from [torproject.org/download/tor](https://www.torproject.org/download/tor/)
   and unpack it into a folder without spaces, e.g. in a terminal: `mkdir C:\Tor` and
   `tar -xzf tor-expert-bundle-windows-x86_64-<version>.tar.gz -C C:\Tor`.
2. Download `kaskade-x86_64-windows.zip` from the [latest release](https://github.com/ynb-apt/kaskade/releases/latest)
   and put `kaskade.exe` into `C:\Tor\tor`, next to `tor.exe`.
3. Start `C:\Tor\tor\kaskade.exe` in a terminal.

kaskade finds Tor there, its GeoIP files for the countries (`C:\Tor\data`) and the bridge programs
(`C:\Tor\tor\pluggable_transports`; Tor cannot start them from a path with spaces). Settings are kept in
`%USERPROFILE%\.config\kaskade`, Tor's data in `%TEMP%\kaskade`. The binary is not signed, so SmartScreen
may warn on the first start. Closing the window stops Tor as well.

### Runtime dependencies (Debian/Ubuntu)

```bash
sudo apt install tor                         # required
sudo apt install wireguard-tools             # only for the VPN
sudo apt install openvpn                     # only for OpenVPN configs
sudo apt install nftables                    # only for "program over Tor"
sudo apt install obfs4proxy snowflake-client # only for bridges (obfs4 and meek, Snowflake)
sudo apt install torbrowser-launcher         # only for Tor Browser (run torbrowser-launcher once)
sudo apt install libnotify-bin               # optional, for notifications (else gdbus is used, usually there)
sudo systemctl disable --now tor             # optional, the system Tor is not needed
```

`MiddleNodes` exists since Tor 0.4.3. If your Tor does not know it
(`tor --list-torrc-options | grep MiddleNodes`), the middle role is greyed out and the log says why.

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

GitHub Actions builds every release file from the tagged source, and for each archive, Debian and RPM package
and the Android APK GitHub signs a build attestation (Sigstore). With the [GitHub CLI](https://cli.github.com)
you can check that a file comes from this repository's release workflow and was not changed afterwards:

```bash
gh attestation verify kaskade-x86_64-linux.deb --repo ynb-apt/kaskade
```

The output names the workflow and the commit that built the file. Releases from 1.2.1 on have attestations.
`gh attestation` needs GitHub CLI 2.49 or newer; Debian 13 ships 2.46, newer versions are at
[cli.github.com](https://cli.github.com).

## Android app (preview)

kaskade also runs on Android phones, as a VPN app without root, e.g. on GrapheneOS. It sends the traffic of
all apps through Tor and has the same choice of entry, middle, exit and "never" countries, on a world map you
can tap and zoom. Changes apply live. Bridges, WireGuard in front of Tor, rules for single apps and profiles
are there as well.

<p align="center">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/1_connected.png" width="24%" alt="Connected: status ring, live traffic, path on the map and as a cascade">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/6_connecting.png" width="24%" alt="Connecting: Tor bootstrap progress">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/2_countries.png" width="24%" alt="Choosing exit countries on the map and in the list with relay counts">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/7_log.png" width="24%" alt="Log with the button for the diagnostic report">
</p>
<p align="center">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/4_bridges.png" width="24%" alt="Bridges: obfs4, Snowflake, meek or your own">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/8_wireguard.png" width="24%" alt="WireGuard before Tor with an imported config">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/5_apps.png" width="24%" alt="Excluding single apps from Tor">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/3_profiles.png" width="24%" alt="Profiles, shared with the desktop version">
</p>

```
Android:         apps ➜ VPN interface ➜ hev-socks5-tunnel ➜ Tor (inside the app) ➜ [Bridge] / Entry ➜ Middle ➜ Exit
with WireGuard:  apps ➜ VPN interface ➜ hev-socks5-tunnel ➜ Tor ➜ wgsocks ➜ WireGuard server ➜ [Bridge] / Entry ➜ Middle ➜ Exit
```

### Install

Needs Android 10 or newer. No root and no Google Play services. There is one APK per processor:
`kaskade-android-arm64.apk` for every current phone, `kaskade-android-armv7.apk` for older 32-bit phones and
`kaskade-android-x86_64.apk` for Chromebooks and emulators.

- **With F-Droid** or another F-Droid client such as Droid-ify (brings updates of the regular releases):
  **[Add the kaskade repository](https://fdroid.link/#https://ynb-apt.github.io/kaskade/fdroid/repo?fingerprint=CA9EFFA0C571ED5764A0C3F99BB915A41D75519436CEF008C9D84B885657CC97)**
  opens a page with an *Add to F-Droid* button on the phone and a QR code to scan with F-Droid on a computer. By
  hand, add this address in F-Droid under *Settings → Repositories*; with the fingerprint at its end, F-Droid checks
  that the repository really is kaskade's:

  ```
  https://ynb-apt.github.io/kaskade/fdroid/repo?fingerprint=CA9EFFA0C571ED5764A0C3F99BB915A41D75519436CEF008C9D84B885657CC97
  ```

  The repository holds the same APKs as the releases: for 1.4.0 only the one for arm64, from 1.5.0 on all three.
- **With [Obtainium](https://obtainium.imranr.dev/)** (brings updates):
  **[Add kaskade to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22io.github.ynb_apt.kaskade%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Fynb-apt%2Fkaskade%22%2C%22author%22%3A%22ynb-apt%22%2C%22name%22%3A%22kaskade%22%2C%22additionalSettings%22%3A%22%7B%5C%22includePrereleases%5C%22%3Atrue%7D%22%7D)**
  opens Obtainium with kaskade already set up, pre-releases included. By hand: add
  `https://github.com/ynb-apt/kaskade`; with *Include prereleases* new versions arrive while they are still being tested.
- **Directly:** download the APK for your phone and its `.sha256` from the
  [newest release](https://github.com/ynb-apt/kaskade/releases/latest), check the checksum and open the APK on the
  phone (allow installing from your browser or file manager once).

Every version is signed with the same key, whichever way you install it, so updates replace the app and keep its
settings. To check the signature, for example with [AppVerifier](https://github.com/soupslurpr/AppVerifier),
compare the SHA-256 of the signing certificate:

```
io.github.ynb_apt.kaskade
E1:1F:6D:E0:7C:DA:1B:74:9B:D5:8B:EC:7D:BC:A8:D4:CB:14:E6:3E:3C:98:FF:47:62:F7:C6:C6:D3:52:0D:46
```

`gh attestation verify kaskade-android-arm64.apk --repo ynb-apt/kaskade` checks where the APK was built. From 1.5.0
on you can also rebuild the APKs yourself: `tools/android-reproduce.sh v1.5.0` builds the app from the source of that
version and compares it with the release byte by byte; only the signature may differ. After every release, a second
machine on GitHub does the same.

> [!TIP]
> In Android's settings under VPN, set kaskade as *always-on VPN* and turn on *Block connections without
> VPN*. Then nothing leaves the phone outside Tor, also while Tor is still starting.

### What the app does

- **Status at a glance:** a ring in the role colors that fills while Tor starts, the exit country with its
  flag, and live download and upload rates with a graph of the last minute.
- **Your path:** the current circuit on the world map and as a cascade You → Entry → Middle → Exit → Internet,
  with nickname, IP address and country of each relay.
- **Countries per role:** tap them on the map or pick them from a searchable list with relay counts per role.
  Presets exclude the Five, Nine or Fourteen Eyes. With fewer than 5 matching relays the app warns, and
  *Choice* `●●○○○` shows how much of Tor's capacity fits your countries, as in the [desktop version](#features).
- **New identity** in the app and in the notification, which also has *Disconnect*; a **quick settings tile**
  connects and disconnects.
- **Exit check** through check.torproject.org after connecting and after every change, with a warning if the
  exit is not in one of your exit countries.
- **Bridges** where Tor is blocked: the built-in obfs4, Snowflake and meek bridges of the desktop version, or
  your own lines, e.g. WebTunnel from [bridges.torproject.org](https://bridges.torproject.org).
- **WireGuard before Tor:** import a WireGuard config from your VPN provider (Proton VPN, Mullvad, …). Tor then
  connects through it: your network only sees WireGuard, the provider sees Tor but not what you do. Together with
  a bridge, the provider does not see Tor either. The config stays inside the app and is never part of a backup.
- **Apps:** exclude single apps from Tor (e.g. banking apps that block Tor), or send only chosen apps through it.
- **Exit country per app (experimental):** let a single app leave Tor in a country of its own, e.g. the browser in
  Switzerland and everything else as usual ([limits](#limitations)).
- **Profiles** in the format of the desktop version's `profiles.conf`: share them to the computer or paste them
  from there.
- **Log** of what kaskade and Tor are doing, with relay names and countries but never your IP address or the
  sites you visit. A crash shows up there on the next start.
- **Diagnostic report** (*Log → Diagnostic report*): checks permissions, country choice, bridges and WireGuard
  without any network connection. The report has no IP addresses, keys, or names of servers, relays and apps, so
  you can paste it into an issue.
- English, German, Spanish, French and Persian, following the system language (or the per-app language in
  Android's settings). Spanish, French and Persian are machine-made, [corrections](CONTRIBUTING.md#helping-without-code)
  are welcome. The licenses of all bundled libraries are in the app.

### How it works

- Tor runs inside the app: [tor-android](https://github.com/guardianproject/tor-android) from the
  Guardian Project, the same library Orbot uses. Its own connections are the only ones that bypass the VPN.
- [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) connects the VPN interface to Tor's
  SOCKS port. DNS stays in the tunnel: names are resolved by the exit relay, `.onion` addresses work.
- For apps with an exit country of their own, kaskade asks Android which app a connection belongs to and tells the
  same Tor to leave through one certain exit relay in that country. Guards, middle countries, bridges and WireGuard
  stay as they are.
- IPv6 is captured as well. UDP other than DNS is dropped because Tor cannot carry it; most apps fall back
  to TCP (QUIC → HTTPS), voice and video calls over UDP do not work.
- Bridges run inside the app through [IPtProxy](https://github.com/tladesignz/IPtProxy) (Lyrebird and
  Snowflake, as in Tor Browser).
- Android allows only one VPN at a time, so WireGuard runs inside the app too: `wgsocks` (`android/wgsocks`, in
  Rust) is WireGuard in user space ([boringtun](https://github.com/cloudflare/boringtun)) with its own TCP/IP
  stack ([smoltcp](https://github.com/smoltcp-rs/smoltcp)) and a SOCKS5 proxy in front, which Tor uses as
  `Socks5Proxy`; with bridges, the bridge connections go through it instead. Host names are resolved inside the
  tunnel. Without a handshake Tor does not start at all, so it never connects directly by mistake, and
  the proxy needs a random password, so other apps on the phone cannot use the tunnel.

### Limitations

The app is new and much less tested than [Orbot](https://orbot.app/) or the Tor Project's own
[Tor VPN](https://support.torproject.org/tor-vpn/) beta, so do not rely on it if your safety depends on it.

- **WireGuard**, with and without bridges, is so far tested on a computer against WireGuard on Linux and the real
  Tor network, not yet on a phone with a real provider. Plain WireGuard only (no AmneziaWG, no OpenVPN).
- **The exit country per app** is experimental and has not been tried on a phone either. All apps with the same
  country share one exit relay, which changes every ten minutes; these connections are often slower, because some
  take a detour over a fourth relay. If Tor has no fitting exit in that country, the app gets no connection
  instead of one from another country. Connections to bare IPv6 addresses are refused; apps then use IPv4.
- As with every VPN, apps can still identify the phone by other means (accounts, device IDs). And fixed
  countries make you easier to tell apart from other Tor users, see the
  [privacy notes](#privacy-notes-on-choosing-countries).

You have a phone, a VPN provider and ten minutes? [docs/testing.md](docs/testing.md) lists what nobody has tried yet.

## Usage

```bash
kaskade          # Tor only, no root needed
sudo kaskade     # with VPN (the VPN and network namespaces need root)
```

For the VPN start it **with `sudo`** (not from a root shell): only then does Tor still run as your user.
Without root the VPN section is greyed out.

| Option | Effect |
|---|---|
| `--configs <dir>` | VPN configs (default: `~/.config/kaskade`), see [VPN setup](#vpn-setup-optional) |
| `--socks-port <port>` | Tor SOCKS port (default: 9250) |
| `--control-port <port>` | Tor control port (default: 9251) |
| `--http-port <port>` | HTTP proxy (default: SOCKS port + 2, i.e. 9252; can be turned off in Extras) |
| `--tor-browser <dir>` | look for Tor Browser there instead of the usual places |
| `--marker <style>` | map style `braille` (default), `halfblock` or `dot` |
| `--lang <de\|en\|es\|fr>` | interface language for this session (default: the choice from Extras, else the system language) |
| `--allow-tor-without-vpn` | configs exist, but Tor may run without VPN |
| `-c`, `--connect` | connect right after start |
| `--profile <name\|no>` | start with a saved profile and connect, e.g. `--profile "Swiss exit"` or `--profile 1` |
| `--entry`, `--middle`, `--exit <de,nl,…>` | start with these countries per role instead of the last choice; roles not given are automatic |
| `--exclude <de,nl,…>` | never use these countries |
| `--headless` | run without a window, e.g. as a service, see [Without a window](#without-a-window-headless) |
| `--user <name>` | started as root: Tor and your files belong to this user, as under `sudo` (for the service) |
| `--setup-mullvad` | set up Mullvad and exit, see [Mullvad](#mullvad) |
| `--countries <de,ch,…>` | with `--setup-mullvad`: only these countries (default: all) |
| `--per-country <n>` | with `--setup-mullvad`: servers per country (default: 2, `0` = all) |
| `--doctor` | check Tor, bridges, VPN and permissions and print a report for a bug report (no IP addresses, keys or names; no network connection), with a VPN: `sudo kaskade --doctor` |
| `-V`, `--version` | print the version |

An unknown profile stops before the start and lists the existing ones.

### The window

At the top the status line (`● Connected  Exit Switzerland  VPN ● NL (proton)  SOCKS 127.0.0.1:9250 · HTTP :9252  0:12:34  ↓ … ↑ …`,
after a drop `⟳ Retry in 5 s`), on the left the map, on the right **Profiles** (the first nine, the active one
with `●`), **Tor roles** (chips, excluded countries in the `Never` row, how much choice is left in the `Choice`
row, hints), **Country** (relays, guards, exits and share of exit capacity of the hovered or chosen country) and
**VPN** (one line, expandable). Below
them the live route, the buttons and the log. Every border between them can be dragged with the mouse; in a
smaller terminal the sections shrink on their own.

### Keys and mouse

`?` shows all of this inside the TUI.

| Key | Action |
|---|---|
| `c` / `d` | connect (or apply a VPN change) / disconnect everything |
| `1`–`9` | load profile and connect |
| `p` | profiles: load (`Enter`, `1`–`9`), save (`s`), delete (`Del`, twice) |
| `/` | search a country (name in your language, in English or German, ISO code, `holland`, `england`, …) |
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
| `h` | connections: circuits, destinations, relay details, route history |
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
| click the route | connections (like `h`) |

### What kaskade remembers

Small text files in `~/.config/kaskade/`, owned by you even under `sudo`:

- **`ui.toml`:** map style, the last countries (including excluded ones) and VPN server, the dragged sizes and
  the Extras. Keys and values are German, also with the English interface. "No VPN" is deliberately *not*
  remembered, so Tor never starts without the VPN by accident.
- **`profiles.conf`:** one section per profile, fine to edit by hand:

```ini
[Swiss exit]
entry =
middle =
exit = ch, at
exclude = us, gb, ca, au, nz
vpn = proton/NL-FREE-12
bridges = snowflake
neue_route_min = 10
```

`vpn = aus` means without VPN; without the line the profile leaves the VPN as it is. The same holds for
`bridges` (only stored when bridges were on) and `neue_route_min` (route timer, `0` = off). Countries are
ISO codes (`uk` works too); unknown lines are ignored.

- **`bridges.txt`** (only for Bridges → custom): one bridge per line, as from bridges.torproject.org.

Relay counts are cached in `~/.cache/kaskade/relays.tsv`, so the map is right from the next start on.

### Without a window (headless)

For a server, a Raspberry Pi or a service in the background: `kaskade --headless` connects at once and
writes its log to standard output. Behind it is the same logic as in the TUI (auto-reconnect, route
timer, exit check, VPN watchdog), just without the window.

```bash
kaskade --headless --exit ch,at --exclude ru      # Tor only
sudo kaskade --headless --profile "Swiss exit"    # with VPN
```

The countries come from `--profile`, from `--entry`/`--middle`/`--exit`/`--exclude` or from the last choice
in the TUI, the VPN server from the profile or the last choice. `SIGTERM` or `Ctrl+C` disconnects Tor and
the VPN cleanly, `SIGUSR1` asks for a new route. A start that cannot work (Tor missing, VPN configs
without root, no VPN server chosen) ends right away with exit status 2.

The Debian and AUR packages bring two systemd units (for other installs they are in [`systemd/`](systemd)):

```bash
sudo systemctl enable --now kaskade@$USER   # with VPN; Tor and your files stay yours
systemctl --user enable --now kaskade       # Tor only, no root
journalctl -u kaskade@$USER -f              # the log, with priorities
sudo systemctl kill -s USR1 kaskade@$USER   # new route
```

The user service only runs while you are logged in, unless you run `loginctl enable-linger $USER` once.
For other options, change `ExecStart` with `sudo systemctl edit kaskade@$USER`; installed with cargo, the
path is `~/.cargo/bin/kaskade`.

The SOCKS and HTTP ports only listen on `127.0.0.1`. To use them from another device, tunnel them over SSH
instead of opening them to the network:

```bash
ssh -N -L 9250:127.0.0.1:9250 pi@raspberrypi   # on the other device, then SOCKS 127.0.0.1:9250
```

Without a window kaskade does not log routes: otherwise your guard would stay in the journal.

## Features

- **Roles per country:** clicking a country opens a menu at the click position:
  `As entry (guard)` · `As middle` · `As exit` · `Never use` · `Remove`.
  Several countries per role work, e.g. exit = {DE, NL, CH}. No choice means automatic.
  "Never use" excludes the country from every role (`ExcludeNodes`) and shows it as a red `×` on the map.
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
  share of Tor's exit capacity and the fastest exit countries.
- **How much choice is left:** `Choice ●●○○○ 1 in 120 routes` shows how many of the routes Tor would normally take
  still fit your countries, and each role shows its share of Tor's capacity. The fewer are left, the easier you
  are to tell apart; kaskade then names the role that narrows it most. A rough measure: relay families,
  neighbouring networks and Tor's exact weights are not part of it.
- **Connections (`h`):** which destination runs over which circuit (with Tor Browser also the website that
  opened it), each circuit's age, and its relays in detail: country, IP, flags, share of the network's
  bandwidth weight, family size, exit ports and fingerprint. A second tab lists the routes of this session.
  Nothing of this is written to disk.
- **Profiles:** save a combination of countries (plus VPN server, bridges and route timer) under a name.
  The first nine are in the side panel and load with `1`–`9`, including connecting. Bridges are only stored
  when they are on, so loading a profile never turns them off behind your back.
- **Country search:** `/` and a few letters: the name in your language, in English or German, ISO code or everyday
  names (`holland`, `england`, `america`), accents optional. `Enter` opens the role menu with exit preselected.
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
- **English, German, Spanish and French:** interface, log and error messages, country names and number formats
  included. Spanish and French are machine-made, [corrections](CONTRIBUTING.md#helping-without-code) are welcome.
- **Diagnostic report:** `kaskade --doctor` checks Tor, bridges, VPN configs, permissions and ports, and says what
  is wrong. It makes no network connection, and the report leaves out IP addresses, keys and names, so you can
  paste it into an issue.
- **Notifications:** a desktop message when the connection drops, the VPN fails (kill switch), the exit is
  in the wrong country, and when everything is back. Sent with `notify-send` or, if that is missing, `gdbus`;
  under `sudo` as your user. Can be turned off in Extras.
- **Tor version check:** after connecting, kaskade asks Tor whether the network still recommends its version
  and warns in the log if it is old or obsolete.
- **Light terminals and `NO_COLOR`:** Extras → Colors switches between dark, light and no colors.
  Without a choice, kaskade follows [`NO_COLOR`](https://no-color.org).
- **Without a window:** `--headless` for servers and the Raspberry Pi, with systemd units
  ([details](#without-a-window-headless)).
- **Man page and tab completion** for bash and zsh, including the names of your profiles
  ([installation](#man-page-and-tab-completion)).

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
| Language · Sprache | | Deutsch / English / Español / Français, switches at once and is remembered |

**Excluding countries** sets `ExcludeNodes` with `StrictNodes 1`: Tor then uses no relays there, in no role,
not even for internal circuits. Five Eyes = US, GB, CA, AU, NZ; Nine Eyes adds DK, FR, NL, NO; Fourteen Eyes
adds DE, BE, IT, ES, SE. Tor then also excludes relays with unknown country (`GeoIPExcludeUnknown auto`).
If less than 50 % of exit capacity remains, kaskade warns. Single countries are excluded via the role menu.

**Bridges** hide that you use Tor and help against censorship. The built-in obfs4, Snowflake and meek bridges
are the same as in Tor Browser. meek goes through a CDN: slow, but the last resort when obfs4 and Snowflake are
blocked (needs `obfs4proxy`). Own bridges (e.g. from <https://bridges.torproject.org>) go line by line into
`~/.config/kaskade/bridges.txt`. With bridges, the bridge is the first hop, so entry countries don't apply.
Bridges and the VPN work together (the bridge connection goes through the VPN).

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
  build a circuit at all. The `Choice` row warns earlier, as soon as few of Tor's usual routes are left.
- A fixed exit country is good for geo-unblocking, not for maximum anonymity.
- `StrictNodes 1` is set as soon as a role is fixed or a country excluded. It mainly affects `ExcludeNodes`:
  Tor then avoids excluded countries even where an onion service or a directory fetch would otherwise need
  them, which can make single connections fail.
- **Excluding countries is no protection from intelligence services as such.** Traffic can still cross
  their networks (submarine cables, transit); it only keeps relays there out of your route.

## VPN setup (optional)

With a VPN your ISP only sees a connection to the VPN server, not that you use Tor, and the Tor guard sees
the VPN server's IP instead of yours: **You → VPN → Guard → Middle → Exit**.

The VPN applies **only to Tor**:

- kaskade creates the VPN interface `kas0` and moves it into its own network namespace `kaskade`,
  where it is the only interface besides `lo` and the only route.
- Tor runs in that namespace. Without the VPN it has **no way out at all**: a hard kill switch without any
  firewall rules.
- SOCKS and control port stay reachable at `127.0.0.1:9250`/`9251`: Tor listens on Unix sockets in the
  namespace, kaskade forwards the usual ports.
- Nothing else on your system changes: no routing rules, no DNS, no firewall.

kaskade tells three kinds of configs apart by their content:

| Type | Files | Needs | For |
|---|---|---|---|
| WireGuard | `*.conf` | `wireguard-tools` | the usual case: fast and simple (Mullvad, Proton, most providers) |
| AmneziaWG | `*.conf` with `Jc`, `S1`, `H1` … | AmneziaWG kernel module, `amneziawg-tools` | networks that detect and block WireGuard |
| OpenVPN | `*.ovpn` | `openvpn` | providers without WireGuard configs |

```
~/.config/kaskade/
├── mullvad/
│   ├── de-fra-wg-001.conf
│   └── ch-zrh-wg-001.conf
├── proton/
│   ├── NL-FREE-12.conf
│   └── laptop.conf          ← any name, the country is read from the config
└── work/
    ├── se-sto.ovpn          ← OpenVPN
    └── auth.txt             ← its login: user name and password, one line each
```

Each subfolder is a provider. The files contain your private key or login: `chmod 600 ~/.config/kaskade/*/*`.

### Proton VPN (works with the free plan)

1. Sign in at <https://account.protonvpn.com> → **Downloads** → **WireGuard configuration**.
2. Enter a name (e.g. `kaskade`), platform **GNU/Linux**, pick a server. Free plans only offer the free servers.
3. **Create**, then **Download**. Repeat for more servers: one config per server, two or three are usually enough.
4. Move the files into place:
   ```bash
   mkdir -p ~/.config/kaskade/proton
   mv ~/Downloads/*.conf ~/.config/kaskade/proton/
   chmod 600 ~/.config/kaskade/proton/*.conf
   ```
5. `sudo kaskade`, then `v` expands the VPN section, `s` picks a server, `c` connects.

Free plans allow **one** simultaneous connection. If the Proton app runs on another device, the server may
refuse the connection.

### Mullvad

The quickest way is one command (no `sudo` needed):

```bash
kaskade --setup-mullvad
```

kaskade asks for your account number (hidden while you type), creates a WireGuard key, registers it with
Mullvad and writes one config per server to `~/.config/kaskade/mullvad/`: two per country by default, spread
over different cities. `--countries de,ch,se` limits the countries, `--per-country 0` takes every server.
Run it again to refresh the list: kaskade keeps the key, so Mullvad does not count another device, and it
only replaces configs it wrote itself. The account number goes straight to `api.mullvad.net` (directly, not
over Tor) and is not stored.

By hand: Account → WireGuard configuration → Linux → choose servers, download the ZIP and unpack it to
`~/.config/kaskade/mullvad/`. The file names already fit.

### Other providers

Every provider with WireGuard configs for Linux works the same way: one folder per provider, one `.conf`
per server, `chmod 600`. If the `Endpoint` is a host name rather than an IP, start the file name with the
country code (e.g. `us-tx1.conf`), otherwise kaskade cannot tell the country. Where to get the configs
(as of December 2026):

- **IVPN:** there is no generator, you create the key yourself.
  `umask 077; wg genkey > ivpn.key; wg pubkey < ivpn.key` prints the public key. Add it under
  Client Area → VPN Accounts → WireGuard → Key Management → Add New Key; IVPN then shows your address.
  Write the config with that address and a server's key and host from IVPN's server list:
  ```ini
  [Interface]
  PrivateKey = <contents of ivpn.key>
  Address = <your address from IVPN>
  DNS = 172.16.0.1

  [Peer]
  PublicKey = <the server's key>
  Endpoint = us-tx1.wg.ivpn.net:2049
  AllowedIPs = 0.0.0.0/0, ::/0
  ```
- **AirVPN:** Client Area → Config Generator, choose WireGuard and Linux. Every active connection counts
  toward your plan's limit.
- **Windscribe:** My Account → Config Generator, choose WireGuard.
- **Only OpenVPN configs?** See the next section.

### OpenVPN and AmneziaWG

**OpenVPN** is for providers without WireGuard configs. Put their `.ovpn` files into a provider folder as
above. If a config asks for a login (`auth-user-pass`), write user name and password into `auth.txt` next to
it, one line each, and `chmod 600` it. kaskade starts `openvpn` itself:

- with a cleaned copy of the config: commands and plugins (`up`, `down`, `plugin` …) are dropped because they
  would run as root, and so is everything kaskade sets up itself (device, routes, DNS, logging);
- OpenVPN stays in the normal network, where its connection to the server lives. Its tun device `kas0`
  moves into the namespace as soon as it exists, so the kill switch is the same as with WireGuard;
- kaskade waits up to 30 s for the connection, then checks every 15 s that data still comes from the
  server. OpenVPN's log is in `/run/kaskade/openvpn.log`.

Only `dev tun` configs work, not `tap`.

**AmneziaWG** is WireGuard with obfuscation for networks that detect and block WireGuard. kaskade recognises
such configs by `Jc`, `S1`, `H1` and the like and uses `awg` instead of `wg`. It needs the AmneziaWG kernel
module (e.g. package `amneziawg` from the Amnezia PPA, `amneziawg-dkms` on Fedora) and `amneziawg-tools`.
The userspace version `amneziawg-go` is not supported.

Both are new in 1.4.0 and so far only covered by unit tests, not tried against real servers. Reports are
welcome.

### What kaskade checks

- **The server's country:** from Proton's server name in the config, then the file name, then Tor's GeoIP.
- **A full tunnel:** configs without `AllowedIPs = 0.0.0.0/0` are skipped, since Tor needs to reach every relay.
- **A real handshake:** WireGuard reports success even if the server never answers, so kaskade waits up to
  10 s for the first handshake and otherwise tears the VPN down and does not start Tor. While connected it
  checks every 15 s that the server still answers.
- **Not used:** `Table` and `PreUp`/`PostUp` (kaskade does not use wg-quick). `DNS` only applies inside the
  namespace. Without `PersistentKeepalive` kaskade sets 25 s.

### Behavior

- **No configs:** `c` starts Tor directly; your ISP then sees that you use Tor, but not where to.
- **Configs present:** `c` connects the VPN first, then Tor. Without `sudo` the VPN section is grey and `c`
  says what to do (start with `sudo` or use `--allow-tor-without-vpn`).
- **Kill switch:** if `kas0` disappears, Tor has no route anymore. kaskade notices within a second, stops Tor
  and cleans up. With auto-reconnect (default) it then rebuilds VPN and Tor, also when the server has not
  answered for 3 minutes (e.g. after standby).
- **Without VPN on purpose:** pick "no VPN" with `s` (or a profile with `vpn = aus`) for this session.
- **Switching the VPN while Tor runs:** pick a server with `s`, then `c` (button `⇄ Switch VPN`): kaskade
  stops Tor, rebuilds the VPN and starts Tor again.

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
  Its output goes to `/run/kaskade/apps.log`.
- **curl:** `curl --socks5-hostname 127.0.0.1:9250 https://check.torproject.org/api/ip`
- **Firefox** (for trying it out): Settings → Network settings → Manual proxy configuration, SOCKS host
  `127.0.0.1`, port `9250`, SOCKS v5, tick "Proxy DNS when using SOCKS v5".
- **CLI tools:** `torsocks` or `proxychains` on port 9250.

A normal Firefox over Tor is easy to fingerprint. For anonymity use Tor Browser.

## What runs as root

- Without `sudo` nothing runs as root, and the VPN and "program over Tor" are disabled.
- With `sudo`, kaskade itself runs as root because it creates the VPN interface, the network
  namespaces `kaskade`/`kaskade-app`, a veth pair and nftables rules for the app namespace.
  **Tor, Tor Browser and programs started with `r` run as your user** (taken from `SUDO_UID`).
- The service `kaskade@<user>` runs kaskade as root just like `sudo` does; Tor runs as the user after the `@`.
- With an OpenVPN config, `openvpn` runs as root as well (as when you start it yourself), plus a short
  script by kaskade that moves its device into the namespace. Commands from the config are not run.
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
- Closing the terminal disconnects cleanly. If kaskade is killed hard (`kill -9`, a crash), Tor still exits,
  but the namespace with the VPN stays (without effect on the system). The next start removes it, or right
  away: `sudo ip netns del kaskade`.
- On **macOS and Windows** kaskade runs Tor only. Both are built and unit-tested on GitHub Actions, including
  a start up to the check for Tor, but nobody has tried them by hand yet.
- The full desktop version is Linux only. It is tested against a real Tor (control protocol, roles, `ExcludeNodes`,
  HTTP proxy, speed test, auto-reconnect, program over Tor in a user namespace, the built-in obfs4, Snowflake
  and meek bridges, the version check) and a local WireGuard server; notifications on a KDE desktop.
  Not yet tested: the namespace VPN against a real Proton server, OpenVPN and AmneziaWG against real
  servers, the Mullvad setup with a real account, WebTunnel bridges, notifications under `sudo`, the system
  service `kaskade@` (the headless mode itself is tested, without VPN).
  If you have one of these accounts or devices, [docs/testing.md](docs/testing.md) says what to try and how to
  report it.
- Spanish and French, and Persian in the app, are machine-made and have not been read by native speakers yet.
- The Android app is a preview, see its [limitations](#limitations).

## Security

Please report security problems privately through
[GitHub's vulnerability reporting](https://github.com/ynb-apt/kaskade/security/advisories/new), not in a
public issue. Details in [`SECURITY.md`](SECURITY.md).

## Development

| File | Contents |
|---|---|
| `main.rs` | arguments, root/sudo detection, saved state and profiles, relay cache, event loop |
| `headless.rs`, `signals.rs` | running without a window (log to stdout or the journal), clean exit on signals (Ctrl+C on Windows) |
| `sys.rs` | Unix-only calls (file owner and modes, starting Tor as the sudo user), no-ops on Windows |
| `app.rs` | state, keyboard, mouse, role popup, dialogs, draggable borders, map view |
| `ui.rs` | rendering with ratatui: status line, map, side panel, dialogs |
| `worker.rs` | background thread: VPN/Tor, auto-reconnect, route timer, relay data, checks, speed test |
| `tor.rs` | starting Tor (direct or in the VPN namespace), control port client |
| `vpn.rs` | finding and checking configs (WireGuard, AmneziaWG, OpenVPN), VPN namespace, handshake |
| `mullvad.rs` | `--setup-mullvad`: register a key and write configs through Mullvad's API |
| `insight.rs` | connections view: circuits with their destinations, relay details, Tor's time format |
| `fwd.rs` | port forwarding to Tor's Unix sockets, HTTP proxy → SOCKS |
| `appnet.rs` | "program over Tor": namespace `kaskade-app`, veth, nftables, start as user |
| `selection.rs`, `relays.rs`, `store.rs` | role selection and warnings, consensus parser, config files |
| `spread.rs` | how much choice the countries leave Tor (the `Choice` row) |
| `doctor.rs` | `--doctor`: checks and the report without private data |
| `bridges.rs`, `browser.rs` | built-in bridges, finding transports and Tor Browser, starting Tor Browser |
| `notify.rs`, `theme.rs` | desktop notifications (notify-send or gdbus), color schemes (dark, light, none) |
| `countries.rs`, `geo.rs` | country table (German and English names), world map lines from `assets/world.bin` |
| `i18n.rs`, `lang/` | interface language: `t!("Deutsch", "English")` next to each other in the code, all other languages as gettext files `lang/*.po`; `tools/lang.py` keeps them in step with the code |
| `screenshots.rs` | test-only: example states in both languages as HTML for `tools/screenshots.sh` |
| `completions/`, `man/` | bash and zsh completion, man pages in English and German |
| `systemd/` | units for the headless mode: system service with VPN, user service with Tor only |
| `tools/deb.sh`, `tools/rpm.sh` | Debian and RPM package from a built binary |
| `tools/apt-repo.sh` | signed apt repository for GitHub Pages; the release workflow builds it only once the secret `APT_GPG_PRIVATE_KEY` exists (how to create the key is in the script) |
| `tools/fdroid-repo.sh` | F-Droid repository for GitHub Pages from the APKs of a release (signing key: see the script) |
| `tools/aur.sh` | `PKGBUILD` and `.SRCINFO` for an AUR package `kaskade-tor-bin` |
| `tools/ne_to_bin.py` | builds `assets/world.bin` from the Natural Earth shapefiles |
| `tools/redact-cases.tsv` | examples of what a diagnostic report must hide, tested on the desktop and in the app |

The Android app lives in `android/` (Kotlin, Jetpack Compose); hev-socks5-tunnel is a git submodule, the
country table is generated from `countries.rs` and the map is the same `assets/world.bin`:

| File | Contents |
|---|---|
| `KaskadeVpnService.kt` | the VPN: Tor (TorService from tor-android) and the tunnel, circuits, traffic, notification |
| `TorConfig.kt`, `Selection.kt` | torrc and tunnel config, country choice, presets and warnings |
| `Bridges.kt`, `Apps.kt` | bridges (built-in lines from `bridges.rs`, transports through IPtProxy), app rules |
| `WireGuard.kt` | checking WireGuard configs, starting and watching `wgsocks` |
| `ExitCheck.kt`, `Profiles.kt` | exit check through check.torproject.org, `profiles.conf` like the desktop version |
| `KaskadeTileService.kt` | quick settings tile |
| `Relays.kt`, `Countries.kt`, `WorldMap.kt` | relay counts from the consensus, country table, map lines |
| `Tunnel.kt` | JNI bridge to hev-socks5-tunnel |
| `AppExits.kt`, `jni/app-exits.c` | exit country per app: which app a connection belongs to, choosing the exit relay |
| `Spread.kt` | how much choice the countries leave Tor, as on the desktop |
| `Diagnosis.kt`, `Redact.kt` | diagnostic report, hiding IP addresses, keys and names |
| `Store.kt`, `EventLog.kt`, `VpnState.kt` | saved choice and relay cache, in-app log and crash report, shared state |
| `ui/` | Compose screens (main, countries, extras, log), the map and the theme in the colors of the TUI |
| `android/wgsocks/` | WireGuard for Tor (Rust): boringtun, smoltcp and a SOCKS5 server, built by Gradle with cargo |
| `tools/android-licenses.py` | collects the licenses of all bundled libraries into `assets/licenses.txt` |
| `tools/android-reproduce.sh`, `tools/apk-compare.py` | rebuild the APKs of a release and compare them with the published ones |

```bash
cargo test                          # 145 unit and layout tests (140×45, 100×30, 80×24, all languages, all color schemes)
cargo test -- --ignored --nocapture # live tests: real tor, built-in bridges, a desktop notification, README images
cargo clippy --all-targets -- -W clippy::incompatible_msrv
tools/screenshots.sh                # regenerate README images in both languages (needs Chrome/Chromium and ffmpeg)
git submodule update --init --recursive && cd android
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android  # for wgsocks
./gradlew testDebugUnitTest lintDebug assembleDebug                  # Android app: unit tests, lint and APKs (JDK 17+, Android SDK, NDK 28.2, rustup)
./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'  # Android images for both READMEs, without a phone (-Pscreenshots=/folder: all views in all languages)
cd wgsocks && cargo test -- --include-ignored                       # wgsocks, end to end against kernel WireGuard (needs wg and unshare, no root)
```

GitHub Actions builds and tests every push with Rust 1.85 and current stable, including the crates.io
package, an install of the Debian package, macOS, Windows, the Android app and `wgsocks` against kernel
WireGuard (`.github/workflows/ci.yml`).
Publishing a GitHub release builds the static Linux binaries, Debian and RPM packages, the macOS and Windows
binaries and the signed APKs and attests them; a regular release, including one that started as a pre-release,
also updates the signed F-Droid repository on GitHub Pages. The APKs are then built a second time on another machine
and compared (`.github/workflows/release.yml`). Code
comments are in German, new interface texts are needed in English and German. Issues and pull requests in
English or German are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md); questions and ideas go to the
[Discussions](https://github.com/ynb-apt/kaskade/discussions).

## License

GPL-3.0-or-later, see [`LICENSE`](LICENSE). The built-in map data is public domain.

The Android app also contains [Tor](https://www.torproject.org/) through tor-android (BSD-3-Clause),
[hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) (MIT, with lwIP under BSD-3-Clause),
IPtProxy (MIT) with Lyrebird and Snowflake (BSD), boringtun (BSD-3-Clause), smoltcp (0BSD) and other Rust
crates, and the [Hack](https://sourcefoundry.org/hack/) font (MIT and Bitstream Vera License). All license
texts are in the app under *Licenses* (`android/app/src/main/assets/licenses.txt`).

## Map data

Coastlines and borders come from [Natural Earth](https://www.naturalearthdata.com/) (1:50m, public domain),
simplified to about 2 km by `tools/ne_to_bin.py` and embedded as `assets/world.bin`. kaskade downloads nothing
at runtime for the map. Borders in disputed areas follow Natural Earth.
