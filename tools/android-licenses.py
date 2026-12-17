#!/usr/bin/env python3
"""Lizenzen der Bibliotheken in der Android-App zusammenstellen.

Schreibt android/app/src/main/assets/licenses.txt, das die App unter „Lizenzen“ zeigt. Die Texte
kommen aus Dateien, die schon auf dem Rechner liegen, es wird nichts heruntergeladen:

- hev-socks5-tunnel und seine Bibliotheken: LICENSE-Dateien im Submodul,
- Tor, OpenSSL, libevent, zlib, zstd, Lyrebird (obfs4) und Snowflake: die copyright-Dateien der
  Debian-Pakete unter /usr/share/doc (gleiche Upstream-Projekte, Lizenz unverändert),
- die Go-Module in IPtProxy: ihre Namen aus der Bibliothek im Gradle-Cache,
- die Rust-Crates in wgsocks (WireGuard): `cargo tree` und die Lizenzdateien im Cargo-Cache.

Aufruf nach einem Update von tor-android, IPtProxy oder den Crates von wgsocks:
  python3 tools/android-licenses.py
"""

import os
import pathlib
import re
import shutil
import subprocess
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "android/app/src/main/assets/licenses.txt"
HEV = ROOT / "android/app/src/main/jni/hev-socks5-tunnel"
WGSOCKS = ROOT / "android/wgsocks"
DOC = pathlib.Path("/usr/share/doc")

RULE = "=" * 72

# (Name, Lizenz, Quelle, Datei mit dem Lizenztext)
PARTS = [
    ("Tor", "BSD-3-Clause", "https://gitlab.torproject.org/tpo/core/tor", DOC / "tor/copyright"),
    ("tor-android, jtorctl (Guardian Project)", "BSD-3-Clause", "https://github.com/guardianproject/tor-android", None),
    ("OpenSSL", "Apache-2.0", "https://github.com/openssl/openssl", DOC / "openssl/copyright"),
    ("libevent", "BSD-3-Clause", "https://github.com/libevent/libevent", DOC / "libevent-2.1-7t64/copyright"),
    ("zlib", "Zlib", "https://zlib.net", DOC / "zlib1g/copyright"),
    ("Zstandard", "BSD-3-Clause OR GPL-2.0", "https://github.com/facebook/zstd", DOC / "libzstd1/copyright"),
    ("hev-socks5-tunnel", "MIT", "https://github.com/heiher/hev-socks5-tunnel", HEV / "LICENSE"),
    ("hev-task-system", "MIT", "https://github.com/heiher/hev-task-system", HEV / "third-part/hev-task-system/LICENSE"),
    ("yaml (hev)", "MIT", "https://github.com/heiher/yaml", HEV / "third-part/yaml/LICENSE"),
    ("lwIP", "BSD-3-Clause", "https://savannah.nongnu.org/projects/lwip/", HEV / "third-part/lwip/LICENSE"),
    ("IPtProxy", "MIT", "https://github.com/tladesignz/IPtProxy", None),
    ("Lyrebird (obfs4, meek_lite, webtunnel)", "BSD-2-Clause", "https://gitlab.torproject.org/tpo/anti-censorship/pluggable-transports/lyrebird", DOC / "obfs4proxy/copyright"),
    ("Snowflake", "BSD-3-Clause", "https://gitlab.torproject.org/tpo/anti-censorship/pluggable-transports/snowflake", DOC / "snowflake-client/copyright"),
    ("Jetpack Compose, AndroidX", "Apache-2.0", "https://developer.android.com/jetpack/androidx", None),
    ("Kotlin-Standardbibliothek, kotlinx.coroutines", "Apache-2.0", "https://github.com/JetBrains/kotlin", None),
    ("Hack (Schrift)", "MIT, Bitstream Vera License", "https://github.com/source-foundry/Hack", None),
    ("Natural Earth (Weltkarte)", "Public Domain", "https://www.naturalearthdata.com", None),
    ("Apache License 2.0 (OpenSSL, AndroidX, Kotlin)", "Apache-2.0", "https://www.apache.org/licenses/LICENSE-2.0", pathlib.Path("/usr/share/common-licenses/Apache-2.0")),
]


def go_modules() -> list[str]:
    """Module, die in libgojni.so aus IPtProxy stecken (nach Pfad, ohne Version)."""
    aars = sorted(pathlib.Path.home().glob(".gradle/caches/modules-2/files-2.1/com.netzarchitekten/IPtProxy/*/*/IPtProxy-*.aar"))
    if not aars:
        sys.exit("IPtProxy nicht im Gradle-Cache: erst einmal ./gradlew assembleDebug in android/")
    with zipfile.ZipFile(aars[-1]) as z:
        data = z.read("jni/arm64-v8a/libgojni.so")
    mods = set()
    for m in re.finditer(rb"(?<![A-Za-z0-9.])((?:github\.com|gitlab\.com|gitlab\.torproject\.org|golang\.org|google\.golang\.org|filippo\.io)/[A-Za-z0-9_.\-/]+?)@v\d", data):
        path = m.group(1).decode()
        parts = path.split("/")
        # Bei gitlab.torproject.org und gitlab.com sind die Projekte tiefer verschachtelt.
        keep = 5 if parts[0] == "gitlab.torproject.org" else 3
        mods.add("/".join(parts[:keep]).removesuffix(".git"))
    return sorted(mods)


def rust_crates() -> list[tuple[str, str, pathlib.Path | None]]:
    """Crates in wgsocks für Android: („Name Version“, Lizenz, Ordner im Cargo-Cache).

    Ohne Proc-Makros und Build-Abhängigkeiten, die laufen nur beim Bauen.
    """
    cargo = os.environ.get("CARGO") or shutil.which("cargo", path=str(pathlib.Path.home() / ".cargo/bin")) or "cargo"
    out = subprocess.run(
        [cargo, "tree", "--offline", "--locked", "--target", "aarch64-linux-android",
         "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}|{l}"],
        cwd=WGSOCKS, capture_output=True, text=True, check=True,
    ).stdout
    home = pathlib.Path(os.environ.get("CARGO_HOME", pathlib.Path.home() / ".cargo"))
    crates = {}
    for line in out.splitlines():
        spec, _, lic = line.removesuffix(" (*)").partition("|")
        parts = spec.split()
        # wgsocks selbst (ein Pfad statt einer Version aus dem Register) gehört zu kaskade.
        if len(parts) != 2:
            continue
        name, version = parts[0], parts[1].removeprefix("v")
        dirs = sorted(home.glob(f"registry/src/*/{name}-{version}"))
        crates[f"{name} {version}"] = (lic.strip() or "?", dirs[0] if dirs else None)
    if not crates:
        sys.exit("keine Crates gefunden: erst einmal in android/ ./gradlew buildWgsocks")
    return [(k, lic, d) for k, (lic, d) in sorted(crates.items())]


# Für Crates ohne Lizenzdatei im Paket (boringtun): der Standardtext, dazu die Copyright-Zeilen
# aus ihren Quelldateien.
BSD_3_CLAUSE = """Redistribution and use in source and binary forms, with or without modification, are permitted
provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions
   and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of
   conditions and the following disclaimer in the documentation and/or other materials provided
   with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to
   endorse or promote products derived from this software without specific prior written
   permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""


def copyright_lines(d: pathlib.Path) -> list[str]:
    found = set()
    for src in d.rglob("*.rs"):
        for m in re.finditer(r"^\s*//\s*(Copyright .+)$", src.read_text(errors="replace"), re.M):
            found.add(m.group(1).strip())
    return sorted(found)


def is_apache(text: str) -> bool:
    head = text[:600]
    return "Apache License" in head and "Version 2.0" in head


def crate_license(lic: str, d: pathlib.Path | None) -> str:
    """Lizenztexte eines Crates; bei „MIT OR Apache-2.0“ der MIT-Text (Apache steht oben ganz)."""
    if d is None:
        sys.exit(f"Crate nicht im Cargo-Cache ({lic}): erst einmal in android/ ./gradlew buildWgsocks")
    files = sorted(p for p in d.iterdir() if p.is_file() and re.match(r"(?i)(licen[cs]e|copying|unlicense)", p.name))
    if " OR " in lic or "/" in lic:
        mit = [p for p in files if "mit" in p.name.lower()]
        files = mit or files
    texts = [p.read_text(errors="replace").strip() for p in files]
    if not texts and lic == "BSD-3-Clause":
        holders = copyright_lines(d)
        if not holders:
            sys.exit(f"{d.name}: keine Lizenzdatei und kein Copyright in den Quellen")
        return "\n".join(holders) + "\n\n" + BSD_3_CLAUSE
    texts = [t for t in texts if not is_apache(t)]
    if texts:
        return "\n\n".join(texts)
    if files and all(s.strip() in ("Apache-2.0", "MIT", "OR", "AND", "(", ")") for s in re.split(r"([()]|\s+)", lic) if s.strip()):
        return f"{lic}: Text siehe Apache License 2.0 unten / see Apache License 2.0 below."
    sys.exit(f"{d.name}: kein Lizenztext gefunden ({lic})")


def main() -> None:
    out = [
        "kaskade für Android: Lizenzen / Licenses",
        RULE,
        "",
        "kaskade selbst steht unter der GPL-3.0-or-later: https://github.com/ynb-apt/kaskade",
        "kaskade itself is licensed under GPL-3.0-or-later.",
        "",
        "Enthaltene Bibliotheken / Bundled libraries:",
        "",
    ]
    for name, lic, url, _ in PARTS:
        out.append(f"- {name}: {lic}")
        out.append(f"  {url}")
    out += [
        "",
        "Go-Module in IPtProxy (Lizenzen siehe deren Quellcode) /",
        "Go modules bundled in IPtProxy (see their sources for licenses):",
        "",
    ]
    out += [f"- {m}" for m in go_modules()]
    crates = rust_crates()
    out += [
        "",
        "Rust-Crates in wgsocks (WireGuard vor Tor), Lizenztexte unten /",
        "Rust crates bundled in wgsocks (WireGuard before Tor), license texts below:",
        "",
    ]
    out += [f"- {name}: {lic}" for name, lic, _ in crates]
    for name, lic, d in crates:
        out += ["", "", RULE, name, RULE, "", crate_license(lic, d)]
    for name, _, _, path in PARTS:
        if path is None:
            continue
        if not path.exists():
            sys.exit(f"fehlt: {path}")
        out += ["", "", RULE, name, RULE, "", path.read_text(errors="replace").rstrip()]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    text = "\n".join(out) + "\n"
    OUT.write_text(text)
    print(f"{OUT.relative_to(ROOT)}: {text.count(chr(10))} Zeilen")


if __name__ == "__main__":
    main()
