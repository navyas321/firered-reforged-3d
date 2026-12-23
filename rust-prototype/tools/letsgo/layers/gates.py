"""What a script opens or shuts (the game's `gates`): the FireRed cells its set-tile commands change the walking of, side by side as one
gate on the zone's cells, with the zone's own piece that stands there; a gate with no piece says so (`model` None)."""

PIECES = ("door", "wall", "curtain", "gimmick")  # the zone's object models that shut a way
NEAR = 2


def lay(tiles, named, zone, walked):
    """`tiles`: {FireRed cell: the shut bits scripts set there}; `named`: [[FireRed x, y, zone x, z]]; `walked`: FireRed's walked cells."""
    to = {(n[0], n[1]): (n[2], n[3]) for n in named}
    changed = {c for c, bits in tiles.items() if c in to and any(bit in (0, 1) and bool(bit) != (c not in walked) for bit in bits)}
    out = []
    while changed:
        piece = [min(changed)]
        changed.discard(piece[0])
        for x, y in piece:
            for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if n in changed:
                    changed.discard(n)
                    piece.append(n)
        cells = sorted({to[c] for c in piece}, key=lambda c: (c[1], c[0]))
        near = [(min(abs(s["cell"][0] - x) + abs(s["cell"][1] - z) for x, z in cells), s["id"], s) for s in zone["spots"]
                if s["kind"] == "object" and any(word in str(s.get("model")) for word in PIECES)]
        gate = {"cells": [list(c) for c in cells], "model": None}
        if near and min(near)[0] <= NEAR:
            s = min(near)[2]
            gate.update(model=s["model"], spot=s["id"], at=s.get("at"), turn=s.get("turn", 0))
        out.append(gate)
    return sorted(out, key=lambda g: (g["cells"][0][1], g["cells"][0][0]))
