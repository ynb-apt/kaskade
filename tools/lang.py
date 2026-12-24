#!/usr/bin/env python3
"""Gleicht die Sprachdateien der Desktop-Version (lang/*.po) mit dem Code ab.

  tools/lang.py           neue Texte leer eintragen, verschwundene entfernen
  tools/lang.py --check   nur prüfen (für die CI): Dateien aktuell? Platzhalter vollständig?

Deutsch und Englisch stehen im Code (src/i18n.rs erklärt t!, tf! und tr!), der englische Text ist der
Schlüssel. Neue Sprache: eine leere Datei lang/<code>.po anlegen, dieses Programm starten, übersetzen
(Poedit und andere gettext-Werkzeuge öffnen die Datei), dann die Sprache in src/i18n.rs eintragen und
lang/help.<code>.txt für --help schreiben.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STRING = r'"(?:[^"\\]|\\.)*"'
RAW = re.compile(r'r(#*)"')
CHAR = re.compile(r"'(\\.[^']*|[^\\'])'")
CLOSE = {"(": ")", "[": "]", "{": "}"}
# Die Makros selbst und die Bilder für das README (nur Deutsch und Englisch).
NOT_TRANSLATED = ("i18n.rs", "screenshots.rs")


def skip(s, i):
    """Ende einer Zeichenkette, eines Zeichens oder Kommentars ab i, sonst None."""
    word = i > 0 and (s[i - 1].isalnum() or s[i - 1] == "_")
    if s.startswith("//", i):
        return s.index("\n", i)
    if s[i] == '"':
        return i + re.match(STRING, s[i:], re.S).end()
    if s[i] == "r" and not word and (m := RAW.match(s, i)):
        return s.index('"' + m[1], m.end()) + 1 + len(m[1])
    if s[i] == "'":
        m = CHAR.match(s, i)
        return m.end() if m else i + 1  # sonst eine Lebensdauer wie 'static
    return None


def arguments(s, i):
    """Argumente eines Makros ab der Klammer bei i: (Texte, Namen nach dem Semikolon)."""
    stack, start, parts = [CLOSE[s[i]]], i + 1, [[]]
    i += 1
    while True:
        if (j := skip(s, i)) is not None:
            i = j
            continue
        c = s[i]
        if c in CLOSE:
            stack.append(CLOSE[c])
        elif c == stack[-1] or (c in ",;" and len(stack) == 1):
            if c == stack[-1]:
                stack.pop()
            if len(stack) == (0 if c not in ",;" else 1):
                if arg := s[start:i].strip():
                    parts[-1].append(arg)
                start = i + 1
                if c == ";":
                    parts.append([])
                if not stack:
                    return parts[0], parts[1] if len(parts) > 1 else []
        i += 1


def unquote(literal):
    """Inhalt eines Rust-Textes; ein \\ am Zeilenende verbindet die Zeilen."""
    s = re.sub(r"\\\n\s*", "", literal[1:-1])
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m[1], m[1]), s)


def holes(text):
    return sorted(re.findall(r"\{(\w*)\}", text.replace("{{", "").replace("}}", "")))


def from_code():
    """Englischer Text → (deutsche Texte, Dateien), in der Reihenfolge im Code; dazu Fehler."""
    texts, errors = {}, []

    def add(de, en, name):
        if en:
            entry = texts.setdefault(en, ([], []))
            for value, known in ((de, entry[0]), (name, entry[1])):
                if value not in known:
                    known.append(value)

    files = sorted((ROOT / "src").glob("*.rs"), key=lambda p: (p.name != "ui.rs", p.name))
    for path in files:
        if path.name in NOT_TRANSLATED:
            continue
        s, name = path.read_text(), f"src/{path.name}"
        end = s.find("#[cfg(test)]\nmod tests")
        i, end = 0, len(s) if end < 0 else end
        while i < end:
            if (j := skip(s, i)) is not None:
                i = j
                continue
            m = re.compile(r"\b(t|tf|tr)!([(\[])").match(s, i)
            if not m:
                i += 1
                continue
            args, names = arguments(s, m.end() - 1)
            i = m.end()  # Aufrufe im Aufruf auch finden
            if len(args) < 2 or not all(re.fullmatch(STRING, a, re.S) for a in args[:2]):
                continue
            de, en = map(unquote, args[:2])
            line = f"{name}:{s.count(chr(10), 0, m.start()) + 1}"
            if m[1] == "tf":
                named = {h for h in holes(en) if h}
                if holes(de) != holes(en):
                    errors.append(f"{line}: Deutsch und Englisch haben verschiedene Platzhalter")
                if named != set(names):
                    errors.append(f"{line}: hinter dem Semikolon fehlt oder steht zu viel: {sorted(named ^ set(names))}")
            add(de, en, name)
    countries = (ROOT / "src/countries.rs").read_text()
    for de, en in re.findall(rf'^    c!\("..", ({STRING}), ({STRING}),', countries, re.M):
        add(unquote(de), unquote(en), "src/countries.rs")
    return texts, errors


def quote(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


def read(path):
    """Kopf der Datei und Text → (Übersetzung, unsicher)."""
    head, found = "", {}
    for n, block in enumerate(re.split(r"\n\s*\n", path.read_text().strip() + "\n")):
        fields, key = {"msgid": "", "msgstr": ""}, None
        for line in block.splitlines():
            if m := re.match(rf"(msgid|msgstr)\s+({STRING})", line):
                key = m[1]
                fields[key] = unquote(m[2])
            elif key and line.startswith('"'):
                fields[key] += unquote(line)
        if n == 0 and not fields["msgid"]:
            head = block.strip()
        elif fields["msgid"]:
            found[fields["msgid"]] = (fields["msgstr"], bool(re.search(r"^#,.*fuzzy", block, re.M)))
    return head, found


def write(code, head, found, texts):
    head = head or f'# kaskade: {code}. Schlüssel ist der englische Text aus dem Code.\nmsgid ""\nmsgstr ""\n' + "\n".join(
        quote(line + "\n") for line in (f"Language: {code}", "MIME-Version: 1.0", "Content-Type: text/plain; charset=UTF-8", "Content-Transfer-Encoding: 8bit")
    )
    blocks = [head]
    for en, (german, files) in texts.items():
        text, fuzzy = found.get(en, ("", False))
        notes = [f"#. Deutsch: {quote(de)}" for de in german] + [f"#: {' '.join(files)}"] + ["#, fuzzy"] * fuzzy
        blocks.append("\n".join([*notes, f"msgid {quote(en)}", f"msgstr {quote(text)}"]))
    return "\n\n".join(blocks) + "\n"


def main():
    check = "--check" in sys.argv[1:]
    texts, errors = from_code()
    for path in sorted((ROOT / "lang").glob("*.po")):
        code, name = path.stem, f"lang/{path.name}"
        head, found = read(path)
        new = write(code, head, found, texts)
        if check and new != path.read_text():
            errors.append(f"{name} passt nicht zum Code: tools/lang.py ausführen")
        elif not check:
            path.write_text(new)
        for en, (text, _) in found.items():
            if en in texts and text and holes(text) != holes(en):
                errors.append(f"{name}: andere Platzhalter als im Original: {quote(text)}")
        done = sum(1 for en in texts if found.get(en, ("", True))[0] and not found[en][1])
        print(f"{name}: {done} von {len(texts)} Texten übersetzt")
    for e in errors:
        print("Fehler:", e, file=sys.stderr)
    sys.exit(bool(errors))


if __name__ == "__main__":
    main()
