"""A person's cell is clear of a tree's crown (BUG-5e1a7b4b's class: a trainer who stands inside the leaves). The world maker knows each
made tree's footprint and writes the cells its crown covers at a person's height into the layer (`crowns`); a person on one steps to the
nearest walked cell that is clear and nobody's, along the way he faces where that is as near."""
from collections import deque

SIDES = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}


def clear(layers, walked, covered, doors=()):
    """Moves `cells` of the layers of one zone (the top one and its `also`); -> [(event, from, to)]. `walked`, `covered` and `doors`: cells.
    What lies or is in the way by design (`things`: balls, trees, rocks) stays."""
    walked, covered = {tuple(c) for c in walked}, {tuple(c) for c in covered}
    used = {tuple(c) for layer in layers for c in layer.get("cells", {}).values()} | {tuple(c) for c in doors}
    moved = []
    for layer in layers:
        for who in sorted(k for k in layer.get("cells", {}) if k.startswith("npc:") and k not in layer.get("things", ())):
            was = tuple(layer["cells"][who])
            if was not in covered:
                continue
            fx, fz = SIDES.get(layer.get("faces", {}).get(who), (0, 0))
            sides = sorted(SIDES.values(), key=lambda s: (abs(s[0] * fz - s[1] * fx), -(s[0] * fx + s[1] * fz)))     # his own line first, ahead before back
            seen, todo = {was}, deque([was])
            while todo:
                x, z = todo.popleft()
                for dx, dz in sides:
                    n = (x + dx, z + dz)
                    if n in walked and n not in seen:
                        seen.add(n)
                        todo.append(n)
                to = next((c for c in todo if c not in covered and c not in used), None)
                if to:
                    layer["cells"][who] = list(to)
                    used.add(to)
                    moved.append((who, was, to))
                    break
    return moved
