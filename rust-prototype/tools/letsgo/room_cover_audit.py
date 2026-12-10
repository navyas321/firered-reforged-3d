"""The audit of 0.17.2 "no invisible walls in rooms": per built room, its bare blocking cells, and every way up.

usage: python -I room_cover_audit.py <the room import's rooms folder (holds rooms.json and the piece files)> [--only Room,Room] [--md out.md]

Reads rooms.json and the piece files the room import wrote, rooms.json / room-plans.json / room-kinds.json / data/world.json of the
repository, and prints (as markdown) one row per room with bare blocking cells (count, kinds, cells), the kinds named, and one
row per way up: its height against what it leads to, the share of its blocked cells its own geometry stands over, and whether it is
whole. The measure is room_cover.py's. Pictures and tables stay local; the table goes in the pull request.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import game_data, room_cover  # noqa: E402

WALL_HIGH = 2.8        # rooms.rs WALL_HIGH: what a way up leads to
REACH = 0.9            # a staircase reaches when it stands at least this share of WALL_HIGH (Red's 1F stairs: 2.546 of 2.8)
WAYS_UP = ("stairs up", "escalator up", "stairs", "stairs down", "escalator down")


def load(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def audit(assets, proto=PROTO, only=None):
    rooms_dir = assets
    manifest = load(os.path.join(rooms_dir, "rooms.json"))["rooms"]
    plans = load(os.path.join(proto, "room-plans.json"))["rooms"]
    kinds = load(os.path.join(proto, "room-kinds.json"))["kinds"]
    world = {m["source"]: m for m in load(game_data.data_file("world.json", proto))["maps"]}
    bare_rows, way_rows = [], []
    for name in sorted(manifest):
        if only and name not in only:
            continue
        entry = manifest[name]
        if "pieces" not in entry or name not in plans or name not in world:
            continue
        bare = room_cover.bare_cells(world[name], plans[name], entry, kinds, rooms_dir)
        bare_rows.append((name, bare))
        blocked = room_cover.blocked_cells(world[name])
        cache = {}
        for p in plans[name]:
            if p["kind"] not in WAYS_UP:
                continue
            art = entry["pieces"].get(p["kind"], {})
            cover = room_cover.piece_cover(entry, p, "structure", rooms_dir, cache, blocked) if "path" in art else None
            cells = [tuple(c) for c in p["cells"] if tuple(c) in blocked]
            share = (sum(cover.values()) / len(cells)) if cover and cells else 0.0
            height = art["size"][1] if "size" in art else 0.0
            way_rows.append((name, p["kind"], art.get("source", "none"), height, share, len(cells)))
    return bare_rows, way_rows


def render(bare_rows, way_rows):
    out = ["| room | bare blocking cells | kinds | cells (x,z: share stood over) |", "|---|---|---|---|"]
    total = 0
    for name, bare in sorted(bare_rows, key=lambda r: -len(r[1])):
        if not bare:
            continue
        total += len(bare)
        ks = sorted({k for k, _ in bare.values()})
        cs = ", ".join("(%d,%d: %.2f)" % (c[0], c[1], v[1]) for c, v in sorted(bare.items())[:12]) + (" ..." if len(bare) > 12 else "")
        out.append("| %s | %d | %s | %s |" % (name, len(bare), ", ".join(ks), cs))
    clean = sum(1 for _, b in bare_rows if not b)
    out.append("")
    out.append("%d rooms measured, %d with no bare blocking cell, %d bare blocking cells in all." % (len(bare_rows), clean, total))
    out += ["", "| room | way | part | height (m) | reaches (of %.1f) | share of its blocked cells stood over | whole |" % WALL_HIGH, "|---|---|---|---|---|---|---|"]
    for name, kind, src, height, share, n in way_rows:
        down = "down" in kind   # a way down is a shaft the floor drops into: nothing stands to reach or to be whole
        reaches = "n/a (shaft)" if down else "escalator" if "escalator" in kind else ("yes" if height >= REACH * WALL_HIGH else "NO")
        whole = "n/a (shaft)" if down else "yes" if share >= 0.5 else "NO (treads or body missing)"
        out.append("| %s | %s | %s | %.2f | %s | %.2f of %d cells | %s |" % (name, kind, src.split(":")[-1], height, reaches, share, n, whole))
    return "\n".join(out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("assets")
    ap.add_argument("--only", default="")
    ap.add_argument("--md")
    a = ap.parse_args()
    b, w = audit(a.assets, only=set(x for x in a.only.split(",") if x))
    text = render(b, w)
    if a.md:
        with open(a.md, "w", encoding="utf-8", newline="\n") as f:
            f.write(text + "\n")
    print(text)
