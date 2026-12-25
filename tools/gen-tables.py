#!/usr/bin/env python3
"""Generates the core's tables of names from a qmk_firmware checkout. Rerun after updating QMK.

    tools/gen-tables.py [--check] [path to qmk_firmware]     (default ~/git/qmk_firmware)

- crates/model/src/keycode_table.rs: every keycode name QMK defines and its 16-bit value, the mod names (MOD_LCTL, ...)
  that OSM(), MT() and LM() take, and QMK's keycode functions (LGUI(kc), MO(layer), LT(layer, kc), ...) as a base value
  plus where each argument goes. From quantum/keycodes.h, keymap_extras/keymap_us.h, quantum_keycodes.h and modifiers.h.
- crates/model/src/haptic_table.rs: the DRV2605L's effects, each at its number. From drivers/haptic/drv2605l.h.

--check writes nothing, and exits 1 if a table isn't what the headers make.
"""

import random
import re
import sys
from pathlib import Path

args = [a for a in sys.argv[1:] if a != "--check"]
check = "--check" in sys.argv[1:]
qmk = Path(args[0] if args else Path.home() / "git/qmk_firmware")
src = Path(__file__).resolve().parent.parent / "crates/model/src"

objects = {}  # name -> expression
functions = {}  # name -> (params, body)


def read_defines(path):
    for line in (qmk / path).read_text().splitlines():
        line = re.sub(r"//.*", "", line)
        m = re.match(r"#define\s+(\w+)\(([\w\s,]*)\)\s+(.+?)\s*$", line)
        if m:
            functions[m.group(1)] = ([p.strip() for p in m.group(2).split(",")], m.group(3))
            continue
        m = re.match(r"#define\s+(\w+)\s+(.+?)\s*$", line)
        if m:
            objects[m.group(1)] = m.group(2)


def read_enum(path):
    for line in (qmk / path).read_text().splitlines():
        m = re.match(r"\s*(\w+)\s*=\s*([^,/]+?)\s*,", line)
        if m:
            objects[m.group(1)] = m.group(2)


read_enum("quantum/keycodes.h")
read_enum("quantum/modifiers.h")
read_defines("quantum/modifiers.h")
read_defines("quantum/keymap_extras/keymap_us.h")
read_defines("quantum/quantum_keycodes.h")

TOKEN = re.compile(r"\s*(0[xX][0-9A-Fa-f]+|0[bB][01]+|\d+|\w+|<<|>>|.)")


def tokens(expr):
    return [t for t in TOKEN.findall(expr) if t.strip()]


def call_args(toks, i):
    """The arguments of the call whose first token after its bracket is toks[i], and where it ends."""
    out, level, cur = [], 0, []
    while i < len(toks):
        t = toks[i]
        if t == ")" and level == 0:
            break
        if t == "," and level == 0:
            out.append(cur)
            cur = []
        else:
            level += (t == "(") - (t == ")")
            cur.append(t)
        i += 1
    return out + [cur], i


def expand(toks, depth=0):
    """Expands macros until only numbers and operators are left, or None."""
    if depth > 20:
        return None
    out, i = [], 0
    while i < len(toks):
        t = toks[i]
        inner = None
        if t in functions and i + 1 < len(toks) and toks[i + 1] == "(":
            params, body = functions[t]
            given, i = call_args(toks, i + 2)
            if len(given) != len(params):
                return None
            filled = []
            for b in tokens(body):
                filled += ["(", *given[params.index(b)], ")"] if b in params else [b]
            inner = expand(filled, depth + 1)
        elif t in objects:
            inner = expand(tokens(objects[t]), depth + 1)
        elif re.fullmatch(r"0[xX][0-9A-Fa-f]+|0[bB][01]+|\d+|<<|>>|[|&~()+\-]", t):
            out.append(t)
            i += 1
            continue
        if inner is None:
            return None
        out += ["(", *inner, ")"]
        i += 1
    return out


def value(expr):
    toks = expand(tokens(expr))
    if toks is None:
        return None
    try:
        v = eval(" ".join(toks), {"__builtins__": {}})
    except Exception:
        return None
    return v if isinstance(v, int) and 0 <= v <= 0xFFFF else None


# every keycode name: QMK's enum and aliases, the US shifted symbols and quantum_keycodes.h's names (OS_LCTL, ...)
keycodes = {}
for name in objects:
    if name.startswith(("MOD_", "QMK_")) or name.endswith(("_MAX", "_MIN")):
        continue
    v = value(name)
    if v is not None:
        keycodes[name] = v
mods = {n: value(n) for n in objects if re.fullmatch(r"MOD_(L|R)(CTL|SFT|ALT|GUI)|MOD_HYPR|MOD_MEH", n)}


def model_of(name, params):
    """A function as (base, [(kind, mask, shift)]): base | ((arg & mask) << shift) for each argument. Worked out by
    setting one bit at a time, then checked against random arguments; None for one that doesn't fit that shape."""

    def call(values):
        return value(f"{name}({', '.join(str(v) for v in values)})")

    base = call([0] * len(params))
    if base is None:
        return None
    model = []
    for k, param in enumerate(params):
        mask, shift = 0, None
        for b in range(16):
            values = [0] * len(params)
            values[k] = 1 << b
            result = call(values)
            if result is None:
                return None
            changed = result & ~base
            if changed == 0:
                continue
            s = changed.bit_length() - 1 - b
            if changed & (changed - 1) or s < 0 or (shift is not None and s != shift):
                return None
            mask, shift = mask | 1 << b, s
        if shift is None:
            return None
        model.append(({"kc": "Keycode", "layer": "Layer", "mod": "Mods"}.get(param, "Number"), mask, shift))
    rng = random.Random(name)
    for _ in range(64):
        values = [rng.randrange(0x10000) for _ in params]
        predicted = base
        for v, (_, mask, shift) in zip(values, model):
            predicted |= (v & mask) << shift
        if predicted != call(values):
            return None
    return base, model


funcs = {}
for name, (params, _) in functions.items():
    if not name.startswith("QK_") and all(re.fullmatch(r"\w+", p) for p in params):
        found = model_of(name, params)
        if found:
            funcs[name] = found

FROM = "// Generated by tools/gen-tables.py from qmk_firmware's {}; don't edit.\n"

lines = [
    FROM.format("quantum/keycodes.h, keymap_us.h, quantum_keycodes.h and\n// modifiers.h"),
    "use crate::keycode::{Arg, Function};",
    "",
    "/// Every keycode name, sorted.",
    "pub const KEYCODES: &[(&str, u16)] = &[",
]
lines += [f'    ("{n}", 0x{v:04X}),' for n, v in sorted(keycodes.items())]
lines += ["];", "", "pub const MODS: &[(&str, u16)] = &["]
lines += [f'    ("{n}", 0x{v:02X}),' for n, v in sorted(mods.items())]
lines += ["];", "", "/// Every keycode function, sorted by name.", "pub const FUNCTIONS: &[Function] = &["]
for n, (base, model) in sorted(funcs.items()):
    given = ", ".join(f"(Arg::{k}, 0x{m:04X}, {s})" for k, m, s in model)
    lines.append(f'    Function {{ name: "{n}", base: 0x{base:04X}, args: &[{given}] }},')
lines += ["];", ""]
keycode_table = "\n".join(lines)

# the effects take no explicit values, so each is its place in the enum
header = (qmk / "drivers/haptic/drv2605l.h").read_text()
body = re.search(r"typedef enum\s*\w*\s*\{([^}]*DRV2605L_EFFECT_CLEAR_SEQUENCE[^}]*)\}", header)
members = [m.strip() for m in re.sub(r"//.*", "", body.group(1)).split(",") if m.strip()] if body else []
if not members or any("=" in m for m in members) or members[-1] != "DRV2605L_EFFECT_COUNT":
    sys.exit("drv2605l.h: the effects enum wasn't found, isn't numbered by place, or doesn't end with its count")
effects = [m.removeprefix("DRV2605L_EFFECT_") for m in members[:-1]]
lines = [
    FROM.format("drivers/haptic/drv2605l.h"),
    "/// The haptic chip's effects by their names in drv2605l.h without `DRV2605L_EFFECT_`, each at its number. 0,",
    "/// `CLEAR_SEQUENCE`, plays nothing: a setup calls it `OFF`.",
    f"pub const EFFECTS: [&str; {len(effects)}] = [",
]
lines += [f'    "{e}",' for e in effects] + ["];", ""]
haptic_table = "\n".join(lines)

stale = []
for name, text in (("keycode_table.rs", keycode_table), ("haptic_table.rs", haptic_table)):
    path = src / name
    if (path.read_text() if path.exists() else None) != text:
        stale.append(name)
        if not check:
            path.write_text(text)
what = f"{len(keycodes)} keycodes, {len(mods)} mods, {len(funcs)} functions, {len(effects)} haptic effects"
if check:
    print(f"{', '.join(stale)}: out of date, run tools/gen-tables.py" if stale else f"up to date: {what}")
    sys.exit(1 if stale else 0)
print(f"{'wrote ' + ', '.join(stale) if stale else 'nothing to change'}: {what}")
