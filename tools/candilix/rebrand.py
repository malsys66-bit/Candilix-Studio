#!/usr/bin/env python3
# Copyright (C) 2026 DJ Candilix
# SPDX-License-Identifier: GPL-3.0-or-later
"""Turns the names people see from Lemon Studio into Candilix Studio. Only text in string literals is changed: comments,
copyright lines, plug-in identities (org.lemonstudio.*, which keep projects compatible) and the original project's web
addresses stay. Run once on a fresh copy of Lemon Studio, from the repository root:  python3 tools/candilix/rebrand.py"""
import pathlib, re, subprocess

PLUGINS = [("Lemon Drop", "Studio Visualiser"), ("Pulp Filter", "Studio Multi Filter")]
KEEP = re.compile(r"getlemonstudio|github\.com|org\.lemonstudio|The Lemon Studio contributors|ItsAlphaNeon")

def text(s):
    if KEEP.search(s):
        # Sentences holding both keep the address and still get the name
        parts = re.split(r"((?:https?://)\S+|(?:clap:|vst3:)?org\.lemonstudio\S*|The Lemon Studio contributors|ItsAlphaNeon\S*)", s)
        return "".join(p if i % 2 else text(p) for i, p in enumerate(parts)) if len(parts) > 1 else s
    if re.fullmatch(r"LemonStudio\w{5}!?", s) and len(s) == 16 or re.fullmatch(r"Lemon\w+\\0?.*", s):
        return s  # VST 3 class ids
    s = s.replace("Lemon Studio", "Candilix Studio").replace("LemonStudio", "CandilixStudio").replace("LemonKeys", "CandilixKeys")
    s = re.sub(r"(?<![\w])\.lemon\b(?!\.)", ".candilix", s) if not s.startswith("lemon-") else s
    s = re.sub(r"(?<=[\w)}{])\.lemon\b", ".candilix", s)
    for a, b in PLUGINS:
        s = s.replace(a, b)
    s = re.sub(r"\bLemon (?=[A-Z0-9])", "Studio ", s)
    return s

def literals(src, change):
    """Calls change() for the inside of every string literal that is not in a comment."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i); j = n if j < 0 else j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while depth and j < n:
                if src.startswith("/*", j): depth += 1; j += 2
                elif src.startswith("*/", j): depth -= 1; j += 2
                else: j += 1
        elif c == "'":
            m = re.compile(r"'(\\(x..|u\{[^}]*\}|.)|[^\\'])'").match(src, i)
            j = m.end() if m else i + 1
        elif (m := re.compile(r'b?r(#*)"').match(src, i)) and not (i and (src[i-1].isalnum() or src[i-1] == "_")):
            e = src.index('"' + m.group(1), m.end()); j = e + 1 + len(m.group(1))
            out.append(src[i:m.end()] + change(src[m.end():e]) + src[e:j]); i = j; continue
        elif c == '"':
            j = i + 1
            while src[j] != '"': j += 2 if src[j] == "\\" else 1
            out.append('"' + change(src[i+1:j]) + '"'); i = j + 1; continue
        else:
            j = i + 1
        out.append(src[i:j]); i = j
    return "".join(out)

files = subprocess.check_output(["git", "ls-files", "*.rs"], text=True).split("\n")[:-1]
# Plain words that are plug-in names only in these files
ONLY = {
    "Citrus": ("Studio FM Six", ("plugins/citrus/", "crates/os-session/src/citrus.rs", "crates/os-app/src/help_links.rs", "tools/bundle-plugins")),
    "Smith": ("Studio Additive", ("plugins/smith/", "crates/os-session/src/smith.rs", "crates/os-app/src/help_links.rs", "tools/bundle-plugins")),
    "Tesla": ("Studio Wave Editor", ("plugins/tesla/", "crates/os-session/src/plugins.rs", "crates/lemonstudio/src/frames/", "crates/os-app/src/help_links.rs", "crates/os-app/src/project_plugins_ui.rs", "tools/bundle-plugins")),
    "Press": ("Studio Maximiser", ("plugins/press/", "crates/os-session/src/plugins.rs", "crates/os-app/src/help_links.rs", "tools/bundle-plugins")),
}
changed = 0
for f in files:
    if f.startswith("tools/watermark"): continue
    p = pathlib.Path(f); src = p.read_text(encoding="utf-8")
    def change(s, f=f):
        t = text(s)
        for word, (name, where) in ONLY.items():
            if f.startswith(where) and not KEEP.search(s): t = re.sub(rf"\b{word}\b(?!/)", name, t)
            elif f.startswith(where) and word in s: t = re.sub(rf"(?<![\w.]){word}\b(?=[\t/]|$)", name, t)
        return t
    new = literals(src, change)
    if new != src: p.write_text(new, encoding="utf-8"); changed += 1
print(changed, "files changed")
P = pathlib.Path("crates/os-session/factory-presets")
for d in sorted(P.iterdir()):
    if not d.is_dir(): continue
    n = {"Press": "Studio Maximiser", "Pulp Filter": "Studio Multi Filter", "Lemon Drop": "Studio Visualiser"}.get(d.name, d.name.replace("Lemon ", "Studio "))
    if n != d.name: subprocess.check_call(["git", "mv", str(d), str(P / n)])

# Factory presets name their plug-in on the second line
for p in P.rglob("*.ospreset"):
    b = p.read_bytes(); head, line, rest = b.split(b"\n", 2)
    name, tail = line[len(b"plugin="):].split(b"\t", 1)
    new = {b"Press": b"Studio Maximiser", b"Pulp Filter": b"Studio Multi Filter", b"Lemon Drop": b"Studio Visualiser"}.get(name, name.replace(b"Lemon ", b"Studio "))
    if new != name: p.write_bytes(b"\n".join([head, b"plugin=" + new + b"\t" + tail, rest]))
