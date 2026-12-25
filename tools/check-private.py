#!/usr/bin/env python3
"""Looks for anything of the user's own in the files that git has, or would add: this repo is public.

    tools/check-private.py

What to look for comes from the old app's folder, ~/Documents/qmk-hid-host: the names, texts, apps and sites in the
layers and app layers of every board and backup, the boards' serials, and this computer's name. Prints each one that it
finds, and where. Names are often ordinary words or public apps, so those are for a person to judge; it exits 1 only for
something that's never right here.
"""

import json
import re
import socket
import subprocess
import sys
from pathlib import Path

repo = Path(__file__).resolve().parent.parent
data = Path.home() / "Documents/qmk-hid-host"
if not data.exists():
    sys.exit(f"{data} isn't there, so there's nothing to look for")

NEVER, JUDGE = {}, {}  # what to look for, and what it is


def add(where, what, text):
    if isinstance(text, str) and len(text.strip()) >= 4:
        where.setdefault(text.strip(), what)


def read(path):
    try:
        found = json.loads(path.read_text())
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def entries(value):
    return value.items() if isinstance(value, dict) else []


def add_app_layer(name, layer):
    add(JUDGE, "an app layer", name)
    add(JUDGE, "an app layer's label", layer.get("label"))
    add(NEVER, "a shortcuts page", layer.get("shortcutsUrl"))
    for match in layer.get("match", []):
        for kind, value in match.items():
            add(NEVER if kind == "domain" else JUDGE, f"a match, {kind}", value)
    for slot in layer.get("slots", {}).values():
        add(JUDGE, "an encoder's label", slot.get("label"))


template = read(data / "layers-factory.json")
for path in data.rglob("*"):
    if not path.is_file() or not re.search(r"(layers|profiles)(-history)?\.json", f"{path.parent.name}/{path.name}"):
        continue
    file = read(path)
    for name, keycode in entries(file.get("keycodes")):
        if name in template.get("keycodes", {}):
            continue
        add(JUDGE, "a keycode", name)
        add(JUDGE, "a keycode's detail", keycode.get("detail"))
        for text in [keycode.get("text"), *(step.get("text") for step in keycode.get("steps") or [])]:
            add(NEVER, "what a keycode types", text)
    for name in file.get("animations", {}):
        if name not in template.get("animations", {}):
            add(JUDGE, "an animation", name)
    for value in (file.get("homeBase") or {}).values():
        add(NEVER, "a computer", value)
    for name, layer in entries(file.get("profiles")):
        add_app_layer(name, layer)
    if "history" in f"{path.parent.name}/{path.name}":
        for name, older in file.items():
            for one in older if isinstance(older, list) else []:
                add_app_layer(name, one.get("profile", {}))


def add_serials(value, field=""):
    for key, inside in entries(value):
        add_serials(inside, key)
        if re.fullmatch(r"[0-9A-Fa-f]{12,}", key):
            add(NEVER, "a board's serial", key)
    for inside in value if isinstance(value, list) else []:
        add_serials(inside, field)
    if isinstance(value, str) and re.fullmatch(r"[0-9A-Fa-f]{12,}", value):
        add(NEVER, "a board's serial", value)


for path in data.glob("*.json"):
    add_serials(read(path))
for path in data.rglob("*"):
    if path.is_dir() and re.fullmatch(r"[0-9A-Fa-f]{12,}", path.name):
        add(NEVER, "a board's serial", path.name)
add(NEVER, "this computer", socket.gethostname().split(".")[0])
email = subprocess.run(["git", "config", "user.email"], cwd=repo, capture_output=True, text=True).stdout
add(NEVER, "an email address", email)

listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard"], cwd=repo, capture_output=True, text=True, check=True)
files = {}
for name in listed.stdout.splitlines():
    try:
        files[name] = (repo / name).read_text()
    except (UnicodeDecodeError, OSError):
        print(f"not read: {name}")

bad = 0
for things, verdict in [(NEVER, "NOT ALLOWED"), (JUDGE, "look at")]:
    for text, what in sorted(things.items(), key=lambda thing: (thing[1], thing[0])):
        word = re.compile(rf"(?<![A-Za-z0-9_]){re.escape(text)}(?![A-Za-z0-9_])", re.I if things is NEVER else 0)
        at = [name for name, contents in files.items() if word.search(contents)]
        if at:
            bad += things is NEVER
            more = f" and {len(at) - 4} more" if len(at) > 4 else ""
            print(f"{verdict}: {text[:50]!r}, {what}, in {', '.join(at[:4])}{more}")
print(f"{len(NEVER) + len(JUDGE)} things looked for in {len(files)} files, {bad} not allowed")
sys.exit(bad > 0)
