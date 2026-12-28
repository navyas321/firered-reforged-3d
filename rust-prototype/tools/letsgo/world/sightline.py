"""Cameras over the walk that Let's Go's own higher ground hides (BUG-5e1a7bf8, D-2069): FireRed walks RED where Let's Go's ground rises
south of him, and play's view (riding.rs: out of doors 32 degrees down from 10.5 cells) looked through that ground. Those cells get a camera
box, the means Let's Go's own zones carry (`cameras`), as steep as the zone's own level ground asks."""
import math

# riding.rs: CAMERA_PITCH_OUT, CAMERA_BOOM_OUT, CAMERA_TARGET, CAMERA_FOV_MADE and RED_LINES' lowest; the feet are a little over the floor
PITCH, BOOM, TARGET, FOV, MIDDLE, FEET = 32, 10.5, 1.15, 34.5, 0.6, 0.1
CHEST = 0.9      # what a box must show at least: RED from the chest up (BUG-5e1a7c0f)
FEET_UP_TO = 55      # as steep as a box goes to see the feet
STEEPEST = 60        # and as steep as it goes where less would not show RED from the chest up (Route 23's rock, BUG-5e1a7bf8)
# how far south of RED's cell middle the ground is read, from the cell's own south edge
NEAR = [0.51 + 0.25 * k for k in range(30)]


def slope(pitch, over):
    """How fast the line from the point `over` RED's floor to the eye rises, a cell to the south."""
    return (TARGET + BOOM * math.sin(math.radians(pitch)) - over) / (BOOM * math.cos(math.radians(pitch)))


def rises(flat, cells, heights):
    """{cell: [(distance, how far over RED's floor)]} of the level ground `flat` south of the walked cells `cells`."""
    import numpy as np
    from . import terrace
    out = {c: [] for c in cells}
    if not len(flat):
        return out
    drawn = np.array(flat, float)
    for d in NEAR:
        for (x, z), found in terrace.heights_over(drawn, cells, (0.5, 0.5 + d)).items():
            if found:
                out[x, z].append((d, max(found) - (heights[z][x] / 100 if heights else 0.0)))
    return out


def pitches(found, middle=MIDDLE, feet=FEET):
    """{cell: degrees} for the cells whose middle play's view cannot see (`middle` over the floor): the first angle that sees `feet`,
    STEEPEST at most."""
    out = {}
    for cell, rows in found.items():
        if any(top > middle + d * slope(PITCH, middle) for d, top in rows):
            sees = lambda p, at: all(top <= at + d * slope(p, at) for d, top in rows)
            out[cell] = next((p for p in range(PITCH + 1, FEET_UP_TO) if sees(p, feet)),
                             next((p for p in range(FEET_UP_TO, STEEPEST) if sees(p, CHEST)), STEEPEST))
    return out


def boxes(asked):
    """One camera for each stretch of hidden cells that touch (the steepest any of them asks, so it does not move under his feet)."""
    left, out = set(asked), []
    for first in sorted(asked, key=lambda c: (c[1], c[0])):
        if first not in left:
            continue
        left.discard(first)
        stretch, next_ = [first], [first]
        while next_:
            x, z = next_.pop()
            for near in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if near in left:
                    left.discard(near)
                    stretch.append(near)
                    next_.append(near)
        pitch = math.radians(max(asked[c] for c in stretch))
        xs, zs = [c[0] for c in stretch], [c[1] for c in stretch]
        out.append({'box': [min(xs), min(zs), max(xs) + 1, max(zs) + 1], 'eye': [0.0, round(TARGET + BOOM * math.sin(pitch), 3), round(BOOM * math.cos(pitch), 3)],
                    'look': [TARGET, 0.0], 'fov': FOV})
    return out




def of_houses(drawn, cells, heights):
    """The camera boxes over the walked cells of a place we made that the houses we stood there hide: `drawn`, their triangles as they
    stand (cells)."""
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.']
    return boxes(pitches(rises(drawn, walked, heights), CHEST, CHEST))


def reached(drawn, cells, heights):
    """Those of the walked `cells` a camera box can show RED on from the chest up (D-2074): the steepest one sees over every roof of
    `drawn` south of it, and none lies over the cell itself."""
    import numpy as np
    from . import terrace
    if not len(drawn):
        return set(cells)
    over = terrace.heights_over(np.array(drawn, float), list(cells), (0.5, 0.5))
    return {c for c, rows in rises(drawn, cells, heights).items()
            if all(top <= CHEST + d * slope(STEEPEST, CHEST) for d, top in rows)
            and all(y - (heights[c[1]][c[0]] / 100 if heights else 0.0) <= CHEST for y in over.get(c, ()))}


def of_zone(flat, cells, heights, kind, own):
    """The camera boxes of an out-of-doors zone with rows `cells`, its level ground `flat` and Let's Go's own cameras `own` (their cells are theirs)."""
    if kind not in ('town', 'route'):
        return []
    theirs = lambda x, z: any(c['box'][0] <= x + 0.5 <= c['box'][2] and c['box'][1] <= z + 0.5 <= c['box'][3] for c in own)
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.' and not theirs(x, z)]
    return boxes(pitches(rises(flat, walked, heights)))
