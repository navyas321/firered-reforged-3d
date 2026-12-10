"""Print the kinds of the fixture metatiles of some rooms, grouped (0.18.0: the Pokemon Tower and the Rocket Hideout).

usage: python tools/room_kind_groups.py [--letsgo <RomFS root>] Map [Map ...]    (default: the Tower's and the Hideout's floors)

For each map: every blocked or behaviour-bearing metatile (the cells the room builder reads as fixtures), grouped by
kind from room-kinds.json, with its tileset, ids and cell counts; a metatile with no row or an "unclear" one is
printed as GAP. With --letsgo and a map's room in rooms.json, each kind also shows the parts of that Let's Go room
whose names have one of the kind's words (the pieces the room importer will find for it). Read-only, stdlib only
(the part names need the Let's Go importer's modules).
"""
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data  # noqa: E402
PRIMARY_COUNT = 0x280
DEFAULT = ["PokemonTower_%dF" % i for i in range(1, 8)] + ["RocketHideout_B%dF" % i for i in range(1, 5)]


def groups(world_map, table):
    by = {}
    for row in table["rows"]:
        for i in row["ids"]:
            by[(row["tileset"], int(i, 16))] = row["kind"]
    w = len(world_map["tiles"][0])
    out = collections.defaultdict(collections.Counter)
    for i, v in enumerate(world_map["cells"]):
        mid = v & 0x3FF
        if world_map["behaviors"][i] == 0 and (v >> 10) & 3 == 0:
            continue
        ts = world_map["tilesets"][1 if mid >= PRIMARY_COUNT else 0]
        k = "counter" if world_map["behaviors"][i] == 0x80 else by.get((ts, mid))   # MB_COUNTER names a counter (rooms.rs cell_kind)
        if k is None or table["kinds"][k]["class"] == "unclear":
            k = "GAP"
        out[k][(ts, mid)] += 1
    return out


def main(argv):
    letsgo = None
    if argv[:1] == ["--letsgo"]:
        letsgo, argv = argv[1], argv[2:]
    names = argv or DEFAULT
    table = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))
    world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
    rooms = {r["map"]: r for r in json.load(open(os.path.join(PROTO, "rooms.json"), encoding="utf-8"))["rooms"]}
    total = collections.Counter()
    for name in names:
        g = groups(world[name], table)
        print("%s  (%s)" % (name, rooms.get(name, {}).get("letsgo", "no room row")))
        model = None
        if letsgo and name in rooms:
            sys.path.insert(0, os.path.join(HERE, "letsgo"))
            import import_letsgo_rooms as R
            model = R.Model(letsgo, rooms[name]["letsgo"])
            parts = [model.name(i) for i in range(len(model.m["bones"]))]
        for kind in sorted(g):
            cells = sum(g[kind].values())
            total[kind] += cells
            ids = " ".join("%s:%03x x%d" % (ts.split("/")[1][:6], mid, n) for (ts, mid), n in sorted(g[kind].items()))
            print("  %-14s %5d cells  %s" % (kind, cells, ids))
            if model is not None and kind != "GAP":
                words = table["kinds"][kind].get("letsgo", [])
                hit = sorted({p for p in parts for w in words if w in p.lower()})
                if words:
                    print("  %-14s %5s        Let's Go parts: %s" % ("", "", ", ".join(hit) if hit else "none in this room (a sister room's)"))
    print("all: " + ", ".join("%s %d" % kv for kv in sorted(total.items())))
    return 1 if total["GAP"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
