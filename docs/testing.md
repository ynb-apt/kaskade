# Testing kaskade with real providers

[Deutsch](testing.de.md)

Some parts of kaskade are only covered by automated tests, because a real test needs an account with a VPN
provider, a certain device or a bridge of your own. If you have one of them, ten minutes of yours help a lot.
Every point below says what to do and how you can tell that it worked. Pick whatever fits; one point is enough.

**How to report:** open a [discussion](https://github.com/ynb-apt/kaskade/discussions) ("it works" is news,
too) or, if something fails, an [issue](https://github.com/ynb-apt/kaskade/issues/new/choose). Add the
diagnostic report; it leaves out IP addresses, keys and server names by itself:

- Desktop: `sudo kaskade --doctor` (without a VPN: `kaskade --doctor`)
- App: *Log → Diagnostic report → Copy*

## 1. App: WireGuard with a real provider

Needs an Android phone and a WireGuard config, e.g. from Proton VPN (the free plan is enough) or Mullvad.

- [ ] In the app: *Extras → WireGuard → Import config*, choose the `.conf` file, go back and tap *Connect*.
      ➜ The log shows "WireGuard: handshake with … after … ms", then Tor reaches 100 %, and the status says
      "via WireGuard …".
- [ ] Open <https://check.torproject.org> in a browser. ➜ The page congratulates you: the browser uses Tor.
- [ ] Look at your provider's account page. ➜ It shows the connection as active.
- [ ] Turn on airplane mode for half a minute, then off again. ➜ Pages load again within a minute, without
      tapping anything.
- [ ] Switch from Wi-Fi to mobile data. ➜ Same result.
- [ ] Break the server on purpose: import a copy of the config with a wrong port in `Endpoint`. ➜ "The WireGuard
      server … does not answer", and nothing goes online. Tor must never connect directly instead.
- [ ] Import the working config again and also turn on a bridge under *Extras → Bridges*: Snowflake, then
      obfs4. ➜ The log shows the WireGuard handshake first and then the bridge, and Tor reaches 100 % (Snowflake
      can take a minute). Switch bridges off and on while connected. ➜ The connection comes back each time.

## 2. App: exit country for single apps

Needs an Android phone and two browsers, e.g. Firefox and Chrome. No account needed.

- [ ] *Extras → Exit per app*, tap one of the browsers and choose Switzerland, go back, *Connect*.
      ➜ The log shows "Exit country of its own: 1 app".
- [ ] Open <https://check.torproject.org> in both browsers. ➜ Both use Tor, with different IP addresses. The log
      shows "Exit for apps in CH: …", usually with the address of the browser that has the rule.
- [ ] Keep browsing in it for ten minutes. ➜ The log shows a new exit, again in CH.
- [ ] While connected, change the country of the app and go back. ➜ After a reload, the page comes from the
      new country.
- [ ] Exclude exactly this country under *Countries → Never*. ➜ *Exit per app* shows it in red, and the app
      uses the normal selection.
- [ ] If an app gets no connection, look at the log. If it says "Android does not say which app it belongs to",
      please tell us your phone and Android version.

## 3. Desktop: Proton VPN over WireGuard

Needs Linux and a config from [account.protonvpn.com](https://account.protonvpn.com) (platform GNU/Linux) in
`~/.config/kaskade/proton/`, with `chmod 600`.

- [ ] `sudo kaskade --doctor` ➜ "the kernel supports WireGuard", no ✗.
- [ ] `sudo kaskade`, `v`, `s` to pick the server, `c`. ➜ VPN and Tor turn green, the check finds an exit.
- [ ] In a second terminal, Tor must only have connections *inside* the namespace:
      ```bash
      sudo ip netns exec kaskade ss -tnp | grep '"tor"'
      ```
      lists relays, and in the normal network there are none:
      ```bash
      sudo ss -tnp | grep '"tor"'
      ```
      (If you also run Tor as a system service, it shows up here.)
- [ ] The kill switch: remove the VPN interface while Tor is running.
      ```bash
      sudo ip netns exec kaskade ip link del kas0
      ```
      ➜ kaskade reports it within a second, stops Tor and builds up the VPN and Tor again.
- [ ] Suspend the computer for five minutes. ➜ kaskade reconnects by itself.
- [ ] Quit with `q`. ➜ `ip netns list` no longer shows `kaskade`.

## 4. Desktop: Mullvad setup

Needs a Mullvad account.

- [ ] `kaskade --setup-mullvad --countries de,ch` ➜ configs in `~/.config/kaskade/mullvad/`, and the account
      page lists one new device.
- [ ] Run it again. ➜ Still only one device.
- [ ] `sudo kaskade`, pick a Mullvad server, `c`. ➜ As in point 3.

## 5. Desktop: OpenVPN

Needs an `.ovpn` file with `dev tun` from any provider, its login in `auth.txt` next to it (`chmod 600`).

- [ ] `sudo kaskade`, pick the server, `c`. ➜ Connected within 30 s; `/run/kaskade/openvpn.log` ends with
      "Initialization Sequence Completed".
- [ ] Put a wrong password into `auth.txt` and connect again. ➜ An understandable message, and Tor does not start.
- [ ] The kill switch and quitting as in point 3.

## 6. Desktop: AmneziaWG

Needs the AmneziaWG kernel module, `amneziawg-tools` and a config with `Jc`, `S1`, `H1` … from an AmneziaVPN server.

- [ ] `sudo kaskade --doctor` ➜ "the kernel supports AmneziaWG".
- [ ] Connect, kill switch and quitting as in point 3.

## 7. WebTunnel bridges

Get bridges of the type *webtunnel* at [bridges.torproject.org](https://bridges.torproject.org).

- [ ] App: *Extras → Bridges → Custom*, paste the lines, connect. ➜ Tor reaches 100 %.
- [ ] Desktop: put the lines into `~/.config/kaskade/bridges.txt`, then `o` → bridges → custom, `c`.
      ➜ Same result. `kaskade --doctor` says whether a program for WebTunnel is installed.

## 8. Notifications under sudo and the system service

- [ ] Start with `sudo kaskade` and turn on notifications in `o`. ➜ Your desktop shows a test message.
- [ ] Connect, then remove `kas0` as in point 3. ➜ A notification about the kill switch, and one when
      kaskade is connected again.
- [ ] `sudo systemctl enable --now kaskade@$USER` ➜ `journalctl -u kaskade@$USER -f` shows the connection.
- [ ] Restart the computer. ➜ The service connects again without a login.
- [ ] `sudo systemctl disable --now kaskade@$USER` ➜ `ip netns list` no longer shows `kaskade`.

## 9. macOS and Windows

Installed as described in the [README](../README.md#macos-and-windows-tor-only):

- [ ] `kaskade --doctor` ➜ Tor is found, starts, and knows the countries.
- [ ] Connect with a chosen exit country. ➜ The check finds an exit in that country.
- [ ] Turn on a built-in bridge in `o`. ➜ Tor reaches 100 %.
- [ ] Open Tor Browser with `b`. ➜ It uses kaskade's Tor.
- [ ] Close the window while connected. ➜ No `tor` process is left.
