"""Let's Go's own cameras of a part of a map (placement list 6) as a zone's `cameras`, in the zone's cells (FORM.md). A camera is a box on the
floor and, while the player is in it, where the eye stands from what it looks at."""
import math

from .zones import CELL

LIST = 6


def grown(boxes, walked):
    """`boxes` [x0, z0, x1, z1], each side moved out by the one row or column of cells just past it where a walked cell of it is in no box
    (a cell is in a box when its middle is): FireRed's people stand up to a cell past where Let's Go's player could (BLAINE, at his stage)."""
    def inside(box, x, z):
        return box[0] <= x + 0.5 <= box[2] and box[1] <= z + 0.5 <= box[3]
    out = []
    for box in boxes:
        new = list(box)
        for side in range(4):
            axis, far = side % 2, side >= 2
            # the first cell past that side whose middle is not in the box
            line = math.floor(box[side] - 0.5) + 1 if far else math.ceil(box[side] - 0.5) - 1
            span = (box[1 - axis], box[3 - axis])
            past = [c for c in walked if c[axis] == line and span[0] <= c[1 - axis] + 0.5 <= span[1]]
            if any(not any(inside(b, *c) for b in boxes) for c in past):
                new[side] = float(line + 1 if far else line)
        out.append(new)
    return out


def placed(rows, origin, walked=()):
    """The `cameras` of a zone from the rows of its list 6 (source.rows), in the file's order; `walked`: the zone's walked cells (`grown`)."""
    out = []
    for row in rows:
        if not row or 'camera' not in row:
            continue
        cam = row['camera']
        x, _, z = row['at']
        hx, _, hz = cam['half']
        if round(row.get('yaw', 0.0)) % 180 == 90:      # a box turned a quarter lies the other way round
            hx, hz = hz, hx
        box = [(x - hx) / CELL - origin[0], (z - hz) / CELL - origin[1], (x + hx) / CELL - origin[0], (z + hz) / CELL - origin[1]]
        out.append({'box': [round(v, 3) for v in box], 'eye': [round(v / CELL, 3) for v in cam['eye']],
                    'look': [round(v / CELL, 3) for v in cam['look']], 'fov': round(cam['fov'], 1)})
    for said, box in zip(out, grown([c['box'] for c in out], walked)):
        said['box'] = box
    return out
