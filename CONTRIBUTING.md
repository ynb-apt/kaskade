# Contributing to kaskade

Thanks for wanting to help! English and German are both welcome everywhere: in issues, discussions and pull
requests.

## Questions, ideas and bugs

- **Questions and ideas:** [Discussions](https://github.com/ynb-apt/kaskade/discussions), so that the
  issues stay a list of things to fix.
- **Bugs:** [open an issue](https://github.com/ynb-apt/kaskade/issues/new/choose) with the diagnostic report:
  `kaskade --doctor` on the desktop, *Log → Diagnostic report* in the app. It leaves out IP addresses, keys
  and server names by itself. Before you post any other log, remove your IP address, WireGuard keys
  (`PrivateKey`), bridge lines you got privately and anything else that points to you.
- **Security problems:** never in public, please report them privately as described in
  [SECURITY.md](SECURITY.md).

## Helping without code

- **Testing:** some parts need an account with a VPN provider or a certain device, so nobody has tried them
  for real yet. [docs/testing.md](docs/testing.md) lists them with steps to follow.
- **Translating:** German and English are written by hand. Spanish, French and (only in the app) Persian are
  machine-made and need the eye of a native speaker. A single corrected sentence already helps; if you do not
  use Git, just write it in a [discussion](https://github.com/ynb-apt/kaskade/discussions).
  - Desktop: `lang/es.po` and `lang/fr.po`, with [Poedit](https://poedit.net) or any text editor. The English
    text (`msgid`) is the key and stays as it is, and so do placeholders such as `{}` or `{n}`. The text of
    `--help` is in `lang/help.<code>.txt`. `tools/lang.py --check` finds mistakes, and `cargo test` checks that
    every text fits into the window.
  - App: `android/app/src/main/res/values-<code>/strings.xml`; placeholders such as `%1$s` stay. The texts for
    F-Droid are in `fastlane/metadata/android/`.
  - New language: the first lines of `tools/lang.py` say how to add one to the desktop version. The app needs
    a folder `values-<code>` and entries in `locales_config.xml` and `build.gradle.kts`; a test reminds you.

## Before you write code

- For anything bigger than a small fix, open an issue or a discussion first, so that nobody spends an
  evening on something that does not fit.
- kaskade is a tool for anonymity. Changes that make kaskade users easier to tell apart from other Tor
  users, or that send anything outside Tor, need a very good reason. The
  [privacy notes](README.md#privacy-notes-on-choosing-countries) explain the trade-offs of choosing
  countries.
- Small, focused pull requests are much easier to review than large ones.

## Building and testing

Desktop (Rust 1.85 or newer):

```bash
cargo test
cargo clippy --all-targets -- -D warnings -W clippy::incompatible_msrv
```

Android app (JDK 17 or newer, Android SDK, NDK 28.2, rustup):

```bash
git submodule update --init --recursive
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cd android && ./gradlew testDebugUnitTest lintDebug assembleDebug
```

The [Development](README.md#development) section of the README lists all source files, the live tests
and how the README images are made.

## What every change needs

- **Tests** for the new behaviour (`cargo test`; for the app under `android/app/src/test`).
- **Clippy** stays clean, and no new crates without a good reason.
- **German and English** for new interface texts: `t!("Deutsch", "English")` in Rust, `values/` and
  `values-de/` in the app. If you do not speak German, write the English text and say so in the pull
  request; it will be translated. For the other languages, `tools/lang.py` adds new texts to `lang/*.po`, where
  they may stay empty (kaskade then shows the English text); in the app, put the English text into the other
  `values-*` folders.
- **Both READMEs:** `README.md` (English) and `README.de.md` (German) have the same structure; change both.
  English only is fine, the German part can be done in the review.
- **New images** after changes to the interface: `tools/screenshots.sh` for the desktop and
  `./gradlew testDebugUnitTest -Pscreenshots --tests '*ScreenshotTest*'` for the app. They use example
  data only, never real relay names or IP addresses.

Code comments and commit messages in this repository are in German. English is fine in your pull request.

## License

By contributing you agree that your contribution is published under the
[GPL-3.0-or-later](LICENSE), like the rest of kaskade.

---

**Deutsch:** Fragen und Ideen gehören in die
[Discussions](https://github.com/ynb-apt/kaskade/discussions), Fehler in ein
[Issue](https://github.com/ynb-apt/kaskade/issues/new/choose) mit dem Diagnosebericht (`kaskade --doctor`, in der
App *Protokoll → Diagnosebericht*; aus anderen Logs vorher IP-Adresse, Schlüssel und private Bridges entfernen),
Sicherheitslücken privat wie in [SECURITY.md](SECURITY.md)
beschrieben. Größere Änderungen bitte erst in einem Issue oder einer Diskussion absprechen. Zu jeder Änderung
gehören Tests, ein sauberes Clippy, neue Texte auf Deutsch und Englisch, beide READMEs und bei Änderungen an der
Oberfläche neue Bilder. Ohne Programmieren hilfst du mit Tests ([docs/testing.de.md](docs/testing.de.md)) und
Korrekturen an den maschinell übersetzten Sprachen Spanisch, Französisch und Persisch (`lang/*.po` für den Desktop,
`values-*/strings.xml` für die App). Beiträge stehen wie das ganze Projekt unter der GPL-3.0-or-later.
