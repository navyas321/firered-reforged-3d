"""Read-only facts for 0.9.0 "A real world" (Q3 a): FireRed's indoor maps, their warps, and every furniture or
fixture cell, grouped by metatile and behaviour.

Reads, never writes them (under --pokefirered, the original's source):
  data/maps/*/map.json, data/layouts/layouts.json, the layouts' map.bin (blockdata), src/data/tilesets/headers.h and
  metatiles.h (tileset -> metatile_attributes.bin), include/constants/metatile_behaviors.h and metatile_labels.h.
Scopes: every --scope LABEL=PATH names a tools/import_world.py whose NAMES dict lists the maps of that scope (for
example the release branch's and next's), plus "all" = every map of the original. Only MAP_TYPE_INDOOR maps count.
Writes one Markdown report (--out).

A cell is FURNITURE OR A FIXTURE when its behaviour is not MB_NORMAL (0) or its collision bits are set. That takes in
walls too: the original has no flag telling a wall from a bed or a table, so blocking cells with behaviour MB_NORMAL
are listed by metatile (tileset and id, with the original's label where metatile_labels.h names one), never named by
eye. A metatile word is id = word & 0x3FF, collision = (word >> 10) & 3, elevation = word >> 12; ids from 0x280 are
the secondary tileset's. Behaviour = attributes & 0x1FF.
Stdlib only, ASCII only.
"""
import argparse
import collections
import json
import pathlib
import re
import struct
import sys

PRIMARY_COUNT = 0x280


def names_in(import_world_text):
    """The map folder names in an import_world.py's NAMES dict."""
    start = import_world_text.index("NAMES = {")
    end = import_world_text.index("\n}", start)
    return re.findall(r"'(\w+)'\s*:", import_world_text[start:end])


def behaviour_names(text):
    out = {}
    for name, value in re.findall(r"#define\s+(MB_\w+)\s+(0x[0-9A-Fa-f]+|\d+)", text):
        out.setdefault(int(value, 0), name)
    return out


def metatile_labels(text):
    """{(tileset symbol, id): label} from metatile_labels.h (METATILE_<Tileset>_<Name>)."""
    out = {}
    for tileset, name, value in re.findall(r"#define\s+METATILE_([A-Za-z0-9]+?)_(\w+)\s+(0x[0-9A-Fa-f]+|\d+)", text):
        out[("gTileset_" + tileset, int(value, 0))] = name
    return out


def attribute_paths(headers, metatiles):
    """{tileset symbol: metatile_attributes.bin path}."""
    files = dict(re.findall(r"(gMetatileAttributes_\w+)\[\]\s*=\s*INCBIN_U32\(\"([^\"]+)\"\)", metatiles))
    out = {}
    for symbol, attrs in re.findall(r"const struct Tileset (gTileset_\w+)\s*=\s*\{.*?\.metatileAttributes\s*=\s*(\w+)",
                                    headers, re.S):
        if attrs in files:
            out[symbol] = files[attrs]
    return out


def cells(words, primary_attrs, secondary_attrs, primary, secondary):
    """Per cell: (tileset symbol, local id, behaviour, collision)."""
    out = []
    for w in words:
        mid = w & 0x3FF
        if mid < PRIMARY_COUNT:
            attrs, symbol, local = primary_attrs, primary, mid
        else:
            attrs, symbol, local = secondary_attrs, secondary, mid - PRIMARY_COUNT
        behaviour = attrs[local] & 0x1FF if local < len(attrs) else 0
        out.append((symbol, mid, behaviour, (w >> 10) & 3))
    return out


def is_fixture(cell):
    return cell[2] != 0 or cell[3] != 0


def room(root, folder, layouts, paths, cache):
    m = json.loads((root / "data/maps" / folder / "map.json").read_text(encoding="utf-8"))
    if m.get("map_type") != "MAP_TYPE_INDOOR":
        return None
    lay = layouts[m["layout"]]
    w, h = lay["width"], lay["height"]
    raw = (root / lay["blockdata_filepath"]).read_bytes()
    words = struct.unpack(f"<{w * h}H", raw[: w * h * 2])

    def attrs(symbol):
        if symbol not in cache:
            data = (root / paths[symbol]).read_bytes() if symbol in paths else b""
            cache[symbol] = struct.unpack(f"<{len(data) // 4}I", data)
        return cache[symbol]

    cs = cells(words, attrs(lay["primary_tileset"]), attrs(lay["secondary_tileset"]), lay["primary_tileset"],
               lay["secondary_tileset"])
    return {"folder": folder, "size": (w, h), "warps": [x["dest_map"] for x in m.get("warp_events", [])],
            "fixtures": collections.Counter(c[:3] for c in cs if is_fixture(c)),
            "blocking": collections.Counter(c[:3] for c in cs if c[3] != 0)}


def kind_name(key, behaviours, labels):
    symbol, mid, behaviour = key
    b = behaviours.get(behaviour, hex(behaviour))
    label = labels.get((symbol, mid)) or labels.get((symbol, mid - PRIMARY_COUNT))
    return b, label


def report(scopes, rooms, behaviours, labels, how):
    out = ["# Rooms: FireRed's indoor maps, their warps and their furniture (Q3 a)", "", how, ""]
    out += ["| Scope | Maps in scope | Indoor maps | Cells | Furniture or fixture cells | Of them blocking |"
            " Distinct metatiles among them |", "|---|---|---|---|---|---|---|"]
    for label, folders in scopes.items():
        rs = [rooms[f] for f in folders if rooms.get(f)]
        fx, bl = collections.Counter(), collections.Counter()
        for r in rs:
            fx.update(r["fixtures"])
            bl.update(r["blocking"])
        out.append(f"| {label} | {len(folders)} | {len(rs)} | {sum(r['size'][0] * r['size'][1] for r in rs)} |"
                   f" {sum(fx.values())} | {sum(bl.values())} | {len(fx)} |")
    for label, folders in scopes.items():
        rs = [rooms[f] for f in folders if rooms.get(f)]
        by_b, blocking_b = collections.Counter(), collections.Counter()
        maps_b = collections.defaultdict(set)
        for r in rs:
            for key, n in r["fixtures"].items():
                b = behaviours.get(key[2], hex(key[2]))
                by_b[b] += n
                blocking_b[b] += r["blocking"][key]
                maps_b[b].add(r["folder"])
        out += ["", f"## {label}: furniture and fixtures by behaviour", "",
                "Blocking = the cell's collision bits are set; walkable = not (a behaviour on a floor, such as MB_CAVE"
                " or a warp arrow).", "",
                "| Behaviour | Cells | Blocking | Walkable | Maps |", "|---|---|---|---|---|"]
        for b, n in by_b.most_common():
            out.append(f"| {b} | {n} | {blocking_b[b]} | {n - blocking_b[b]} | {len(maps_b[b])} |")
    out += ["", "## Every distinct furniture or fixture metatile (all indoor maps), most cells first", "",
            "| Tileset | Metatile | Behaviour | Original's label | Cells | Blocking cells | Maps |", "|---|---|---|---|---|---|---|"]
    allk, allb, allm = collections.Counter(), collections.Counter(), collections.defaultdict(set)
    for r in rooms.values():
        if not r:
            continue
        allk.update(r["fixtures"])
        allb.update(r["blocking"])
        for key in r["fixtures"]:
            allm[key].add(r["folder"])
    for key, n in sorted(allk.items(), key=lambda kv: (-kv[1], kv[0])):
        b, label = kind_name(key, behaviours, labels)
        out.append(f"| {key[0].replace('gTileset_', '')} | {key[1]:#05x} | {b} | {label or '-'} | {n} | {allb[key]} |"
                   f" {len(allm[key])} |")
    out += ["", "## Each indoor map (scope \"all\")", "", "| Map | Size | Warps to | Furniture or fixture cells |",
            "|---|---|---|---|"]
    for f in sorted(k for k, r in rooms.items() if r):
        r = rooms[f]
        out.append(f"| {f} | {r['size'][0]}x{r['size'][1]} | {', '.join(x.replace('MAP_', '') for x in r['warps']) or '-'}"
                   f" | {sum(r['fixtures'].values())} |")
    return "\n".join(out) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--pokefirered", required=True, type=pathlib.Path)
    ap.add_argument("--scope", action="append", default=[], help="LABEL=path/to/import_world.py")
    ap.add_argument("--out", required=True, type=pathlib.Path)
    a = ap.parse_args(argv)
    root = a.pokefirered
    rd = lambda p: (root / p).read_text(encoding="utf-8")
    layouts = {x["id"]: x for x in json.loads(rd("data/layouts/layouts.json"))["layouts"] if "id" in x}
    paths = attribute_paths(rd("src/data/tilesets/headers.h"), rd("src/data/tilesets/metatiles.h"))
    folders = sorted(p.parent.name for p in (root / "data/maps").glob("*/map.json"))
    cache = {}
    rooms = {f: room(root, f, layouts, paths, cache) for f in folders}
    scopes = {}
    for s in a.scope:
        label, path = s.split("=", 1)
        scopes[label] = names_in(pathlib.Path(path).read_text(encoding="utf-8"))
    scopes["all"] = folders
    how = ("Made by `tools/rooms_facts.py --pokefirered <the original's source> " +
           " ".join(f"--scope {s.split('=', 1)[0]}=<its tools/import_world.py>" for s in a.scope) +
           " --out <this file>` (read-only, stdlib). " + __doc__.split("\n\n")[2].replace("\n", " "))
    a.out.write_text(report(scopes, rooms, behaviour_names(rd("include/constants/metatile_behaviors.h")),
                            metatile_labels(rd("include/constants/metatile_labels.h")), how), encoding="utf-8")
    print(f"{sum(1 for r in rooms.values() if r)} indoor maps; report {a.out}")


if __name__ == "__main__":
    sys.exit(main())
