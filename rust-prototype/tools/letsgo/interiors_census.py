"""Read-only census of Let's Go's interiors (Q3 b): the room models in the owner's files and the furniture pieces in
them, counted by kind. Names and counts only; nothing is copied out.

usage: python interiors_census.py --romfs <Let's Go RomFS root> --out <report.md>

Reads <romfs>/bin/field/model/<folder>/*.gfbmdl, one model per room floor (t001r0101_00 = t001r01's first), for every
folder whose name is a room's: t<nnn>r<nn>, pc, fs, gym, champ, g (gates), u, d, and the r<nnn>/s<nnn> forms. Area,
forest, park, test and buildmodel folders are outdoor or not rooms and are left out (listed by count).
A FURNITURE PIECE is a bone whose name starts "bm_" (Let's Go's own prefix for a placed model: bm_tv011, bm_table03,
bm_chair02_1). Its MODEL is the name without a trailing "_<n>" copy number (bm_chair02); its KIND is the model without
"bm_" and its trailing digits (chair). Kinds are Let's Go's own words, not translated or merged.
"""
import argparse
import collections
import os
import pathlib
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

ROOM = re.compile(r"^[trs]\d{3}(r\d+|pc\d+|fs\d+|gym|champ|g\d+|u\d+|d\d+)$")


def piece_model(bone):
    """bm_chair02_1 -> bm_chair02; bm_tv011 -> bm_tv011 (no copy suffix: the digits are its number)."""
    return re.sub(r"_\d+$", "", bone)


def piece_kind(model):
    return re.sub(r"\d+$", "", model[3:]).rstrip("_") or model[3:]


def room_kind(folder):
    m = ROOM.match(folder)
    return re.sub(r"\d+", "", m.group(1)) if m else None


def census(rooms):
    """rooms: {(folder, model file): [bone names]} -> per-kind counts."""
    pieces, models, where = collections.Counter(), collections.defaultdict(set), collections.defaultdict(set)
    for (folder, _), bones in rooms.items():
        for b in bones:
            if not b.startswith("bm_"):
                continue
            model = piece_model(b)
            k = piece_kind(model)
            pieces[k] += 1
            models[k].add(model)
            where[k].add(folder)
    return pieces, models, where


def report(rooms, skipped, how):
    pieces, models, where = census(rooms)
    folders = sorted({f for f, _ in rooms})
    by_room_kind = collections.Counter(room_kind(f) for f in folders)
    out = ["# Let's Go's interiors: room models and the furniture in them (Q3 b)", "", how, "",
           f"Room folders: {len(folders)}; room models (floors): {len(rooms)}; furniture pieces: {sum(pieces.values())};"
           f" distinct piece models: {sum(len(v) for v in models.values())}; kinds: {len(pieces)}."
           f" Folders left out (not rooms): {len(skipped)} ({', '.join(sorted(skipped))}).", "",
           "| Room folder form | Folders |", "|---|---|"]
    out += [f"| {k} | {n} |" for k, n in sorted(by_room_kind.items())]
    out += ["", "## Furniture by kind, most pieces first", "", "| Kind | Pieces | Models | Rooms | Models' names |",
            "|---|---|---|---|---|"]
    for k, n in sorted(pieces.items(), key=lambda kv: (-kv[1], kv[0])):
        out.append(f"| {k} | {n} | {len(models[k])} | {len(where[k])} | {', '.join(sorted(models[k]))} |")
    out += ["", "## Each room model", "", "| Folder | Model | Pieces |", "|---|---|---|"]
    for (f, name), bones in sorted(rooms.items()):
        out.append(f"| {f} | {name} | {sum(1 for b in bones if b.startswith('bm_'))} |")
    return "\n".join(out) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--romfs", required=True, type=pathlib.Path)
    ap.add_argument("--out", required=True, type=pathlib.Path)
    a = ap.parse_args(argv)
    import gfbmdl
    base = a.romfs / "bin" / "field" / "model"
    rooms, skipped = {}, []
    for folder in sorted(p.name for p in base.iterdir() if p.is_dir()):
        if not ROOM.match(folder):
            skipped.append(folder)
            continue
        for f in sorted((base / folder).glob("*.gfbmdl")):
            rooms[(folder, f.stem)] = [b["name"] for b in gfbmdl.load(f.read_bytes())["bones"]]
    how = ("Made by `tools/letsgo/interiors_census.py --romfs <Let's Go RomFS root> --out <this file>` with the"
           " Let's Go venv's Python (read-only; names and counts only). " + " ".join(__doc__.split("\n\n")[2].split()))
    a.out.write_text(report(rooms, skipped, how), encoding="utf-8")
    print(f"{len(rooms)} room models in {len({f for f, _ in rooms})} folders; report {a.out}")


if __name__ == "__main__":
    sys.exit(main())
