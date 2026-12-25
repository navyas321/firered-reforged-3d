"""Things of a room of Let's Go's that stand elsewhere here: the parts of its model and the spots that stand on them, moved together.

Oak's lab: FireRed's player takes a ball from the cell's middle before it, and Let's Go's three stands (x 15.19, 15.84, 16.52) leave no
cell's middle nearest the middle ball; 0.34 cell west each stand is nearest its own place (owner 12-25: the balls are chosen from before them)."""
UNITS = 100.0       # Let's Go units in one cell

MOVES = {'t001r0301': dict(room='t001r03/t001r0301_00', by=-0.34,      # by: cells along x, west negative
                           parts=('balltables', 'balltable7_DUP', 'balltable7_DUP1', 'balltable7_DUP2'),
                           spots=('t001r0301:person:0', 't001r0301:person:1', 't001r0301:person:8'))}


def model(loaded, room):
    """`loaded` (gfbmdl.load's model) of the room `room` with its moved parts moved: the part's own move, so its children go with it."""
    rows = [m for m in MOVES.values() if m['room'] == room]
    if not rows:
        return loaded
    bones = []
    for bone in loaded['bones']:
        for m in rows:
            if bone['name'] in m['parts']:
                t = bone['trans']
                bone = dict(bone, trans=(t[0] + m['by'] * UNITS, t[1], t[2]))
        bones.append(bone)
    return dict(loaded, bones=bones)


def spots(zone, rows):
    """The zone's spot rows with those on a moved thing moved with it, their cells with them."""
    m = MOVES.get(zone)
    if not m:
        return rows
    out = []
    for s in rows:
        if s['id'] in m['spots']:
            x = round(s['at'][0] + m['by'], 3)
            s = dict(s, at=[x, *s['at'][1:]], cell=[int(x // 1), s['cell'][1]])
        out.append(s)
    return out
