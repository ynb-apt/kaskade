#!/usr/bin/env python3
"""Vergleicht zwei APKs Byte für Byte, nur die Signatur darf sich unterscheiden.

  tools/apk-compare.py veröffentlicht.apk selbst-gebaut.apk

So lässt sich prüfen, ob eine veröffentlichte APK wirklich aus dem Quelltext im Repo stammt (siehe
tools/android-reproduce.sh). F-Droid arbeitet genauso: Es baut die App selbst und übernimmt die
Signatur des Entwicklers nur, wenn sonst alles gleich ist. Braucht nur Python, keine Pakete.
"""

import struct
import sys
import zipfile

MAGIC = b"APK Sig Block 42"


def split(path):
    """Teile der APK: Einträge, Inhaltsverzeichnis und Ende (ohne Signatur und ohne deren Verschiebung)."""
    data = open(path, "rb").read()
    end = data.rfind(b"PK\x05\x06")
    if end < 0:
        sys.exit(f"{path} ist keine APK")
    size, start = struct.unpack_from("<II", data, end + 12)
    entries = data[:start]
    signed = data[start - 16:start] == MAGIC
    if signed:
        # Der Signaturblock steht vor dem Inhaltsverzeichnis, seine Länge vorn und hinten.
        block = struct.unpack_from("<Q", data, start - 24)[0] + 8
        entries = data[:start - block]
    # Beim Signieren wird vor dem Block mit Nullen aufgefüllt, und das Ende nennt die neue Stelle.
    tail = data[end:end + 16] + data[end + 20:]
    return entries.rstrip(b"\0"), data[start:start + size], tail, signed


def files(path, entries):
    """Name → (Prüfsumme, Größe, alle Bytes der Datei in der APK samt Kopf)."""
    with zipfile.ZipFile(path) as z:
        infos = sorted(z.infolist(), key=lambda i: i.header_offset)
    ends = [i.header_offset for i in infos[1:]] + [len(entries)]
    return {i.filename: (i.CRC, i.file_size, entries[i.header_offset:end]) for i, end in zip(infos, ends)}


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.strip())
    a, b = sys.argv[1:]
    one, two = split(a), split(b)
    for path, part in ((a, one), (b, two)):
        print(f"{path}: {'signiert' if part[3] else 'ohne Signatur'}")
    if one[:3] == two[:3]:
        print("Identisch bis auf die Signatur.")
        return
    left, right = files(a, one[0]), files(b, two[0])
    for name in sorted(left.keys() | right.keys()):
        if name not in right:
            print(f"  nur in der ersten:  {name}")
        elif name not in left:
            print(f"  nur in der zweiten: {name}")
        elif left[name][:2] != right[name][:2]:
            print(f"  anderer Inhalt:     {name} ({left[name][1]} und {right[name][1]} Bytes)")
        elif left[name] != right[name]:
            print(f"  andere Bytes:       {name} (anders gepackt oder beschädigt)")
    if list(left) != list(right) and left.keys() == right.keys():
        print("  Die Reihenfolge der Dateien ist anders.")
    if one[0] == two[0]:
        print("  Nur das Inhaltsverzeichnis ist anders.")
    sys.exit("Die APKs sind verschieden.")


if __name__ == "__main__":
    main()
