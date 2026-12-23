"""What a script opens or shuts (the game's `gates`): the FireRed cells its set-tile commands change the walking of, side by side as one
gate on the zone's cells, with the zone's own piece that stands there; a gate with no piece says so (`model` None)."""

PIECES = ("door", "wall", "curtain", "gimmick")  # the zone's object models that shut a way
NEAR = 2
# What FireRed shows where Let's Go has no piece, by the place's second tileset: seat 2 makes it (nothing shuts unseen, nothing dropped).
MAKES = {"cave": "rock_barrier", "mart": "counter", "vermilion_gym": "electric_beam", "silph_co": "shutter",
         "cinnabar_gym": "gym_barrier", "pokemon_mansion": "mansion_gate", "pokemon_league": "league_door",
         "sevii_islands_123": "rock_barrier", "sevii_islands_67": "rock_barrier"}


def made(tilesets):
    return next((MAKES[t.split("/")[-1]] for t in tilesets or () if t.split("/")[-1] in MAKES), "barrier")


def lay(tiles, named, zone, walked, tilesets=None):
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
        else:
            gate["make"] = made(tilesets)
        out.append(gate)
    return sorted(out, key=lambda g: (g["cells"][0][1], g["cells"][0][0]))
