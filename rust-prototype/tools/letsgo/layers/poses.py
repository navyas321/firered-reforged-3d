"""How a cut tree stands on its cell (D-1743). The tree is Let's Go's, 2.22 cells by 1.75: on one of Let's Go's own cut tree placements it takes
that turn and place; else, beside a cell Let's Go shuts to its east or west, it is turned to its narrow side and moved half a cell away; else
it stands as it did. The layer's `poses` rows: [{"cell", "turn" (degrees), "off" ([x, z] from the cell's middle)}], none for one that stands as it did."""
import json
import os

HALF = 1.11  # cells: half the tree's long side


def footprint(spot):
    """The cells under the long side of the cut tree of `spot` (the zone's spot: cell, and where read its `at` and `turn`), its own cell first."""
    cell, at = tuple(spot["cell"]), spot.get("at")
    if not at:
        return [cell]
    axis = 1 if round(spot.get("turn", 0)) % 180 == 90 else 0
    middle = at[2] if axis else at[0]
    row = [tuple(n if i == axis else cell[i] for i in (0, 1)) for n in range(int(middle - HALF) - 1, int(middle + HALF) + 2) if abs(n + 0.5 - middle) <= HALF]
    return [cell] + [c for c in row if c != cell]


def of(data, cells):
    """The rows for the cut trees on `cells` of the zone `data` (world/FORM.md's zone file)."""
    spots = [s for s in data.get("spots", ()) if str(s.get("model", "")).startswith("iaigiri")]
    rows, ground = [], data["cells"]

    def shut(x, z):
        return 0 <= z < len(ground) and 0 <= x < len(ground[z]) and ground[z][x] == "#"

    cells = [tuple(c) for c in cells]
    for cell in cells:
        spot = next((s for s in spots if tuple(s["cell"]) == cell), None) or next((s for s in spots if tuple(s["cell"]) in cells and cell in footprint(s)), None)
        if spot:
            turn, off = float(spot.get("turn", 0)), [round(spot["at"][i * 2] - cell[i] - 0.5, 2) for i in (0, 1)]
        else:
            west, east = shut(cell[0] - 1, cell[1]), shut(cell[0] + 1, cell[1])
            if not (west or east):
                continue
            turn, off = 90.0, [0.0 if west and east else 0.5 if west else -0.5, 0.0]
        if turn or any(off):
            rows.append({"cell": list(cell), "turn": turn, "off": off})
    return rows


def lay(world, maps):
    """Writes `poses` into each layer of `world` for its cut trees: FireRed's own (their layer cells) and the more of `trees`. An added
    place's walls are the maker's own, not Let's Go's: its layers are not written here."""
    folder, said = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        path, zone = os.path.join(folder, name), os.path.join(world, "zones", name)
        if not os.path.isfile(zone):
            continue
        with open(path, encoding="utf-8") as f:
            layer = json.load(f)
        with open(zone, encoding="utf-8") as f:
            data = json.load(f)
        changed = False
        for each in [layer] + layer.get("also", []):
            place = maps.get(each.get("firered"))
            if not place:
                continue
            own = [each["cells"].get("npc:%d" % n["local_id"]) for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("_CUT_TREE")]
            rows = of(data, [c for c in own if c] + each.get("trees", []))
            if rows:
                each["poses"], changed = rows, True
                said.append("%s: %d cut tree(s) posed" % (layer["zone"], len(rows)))
        if changed:
            with open(path, "w", encoding="utf-8") as f:
                json.dump(layer, f)
    return said
