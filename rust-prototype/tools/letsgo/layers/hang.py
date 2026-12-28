"""Where a wall thing of FireRed's hangs in a room of Let's Go's (design wall-things-design-1227, W1 to W5): on a south-looking face of the
room's own model (world/furniture.walls), in a rectangle with nothing of the room in it, nearest FireRed's cell, and read where it is drawn.
Pure: it reads no file."""
import math
import re

CLEAR = 0.06      # cells: kept clear all round a hung thing
SMALLEST = 0.4      # of its own size: the least a hung thing is made to fit a tight wall
REACH = 3      # cells: how far south of a face the floor it is read from may lie


def free(face, clear=CLEAR):
    """The face's free rectangles [x0, x1, y0, y1], none inside another."""
    top, low, high = face["top"] - clear, face["from"] + clear, face["to"] - clear
    boxes = [(b[0] - clear, b[1] + clear, b[2] - clear, b[3] + clear) for b in face["taken"]]
    edges = sorted({low, high, *(v for b in boxes for v in b[:2] if low < v < high)})
    found = []
    for i, x0 in enumerate(edges):
        for x1 in edges[i + 1:]:
            floor = clear
            for _, _, y0, y1 in sorted((b for b in boxes if b[0] < x1 - 1e-6 and b[1] > x0 + 1e-6), key=lambda b: b[2]):
                if y0 > floor + 1e-6:
                    found.append((x0, x1, floor, min(y0, top)))
                floor = max(floor, y1)
            if top > floor + 1e-6:
                found.append((x0, x1, floor, top))
    found = sorted({tuple(round(v, 3) for v in r) for r in found if r[3] > r[2]})
    inside = lambda a, b: a != b and b[0] <= a[0] and a[1] <= b[1] and b[2] <= a[2] and a[3] <= b[3]
    # (the widest and highest first, each asked of the kept ones alone: what holds a kept one's own holder holds it too, and what holds another
    # is longer by width and height together. Asking every rectangle of every other was a fifth of the layers' step, 85 s of it)
    most = []
    for a in sorted(found, key=lambda r: r[0] - r[1] + r[2] - r[3]):
        if not any(inside(a, b) for b in most):
            most.append(a)
    kept = set(most)
    return [list(a) for a in found if a in kept]


def _read_from(rect, face_z, grid, held):
    """(the act's cell, the cell the player stands on) of a thing drawn in `rect`: in its middle's column the walked cell nearest in front of
    the face and the shut cell north of it; where another act has that, the nearest such cell the thing is drawn over (W5). None: no floor."""
    middle = (rect[0] + rect[1]) / 2
    columns = range(math.floor(rect[0] + 0.05), math.ceil(rect[1] - 0.05))
    for x in sorted(columns, key=lambda c: (abs(c + 0.5 - middle), c)):
        start = math.floor(face_z)
        for z in range(start, min(start + REACH + 1, len(grid))):
            if 0 <= x < len(grid[z]) and grid[z][x] == ".":
                if z and grid[z - 1][x] == "#" and (x, z - 1) not in held:
                    return (x, z - 1), (x, z)
                break
    return None


def _order(faces, cell):
    """The faces north of FireRed's cell first, then the others; in each the nearest first: rows from the cell and cells along the wall
    to where the face begins, counted together (a face a row nearer and half a room along is farther)."""
    def near(f):
        along = abs(min(max(cell[0] + 0.5, f["from"]), f["to"]) - cell[0] - 0.5)
        return f["z"] > cell[1] + 1, abs(cell[1] - f["z"]) + along, abs(cell[1] - f["z"])

    return sorted(faces, key=near)


def _fit(rect, scale, wide, tall, foot, at, top):
    """Where in `rect` it hangs, or None: nearest `at`; at its own foot height, above what stands in the way, and under its own foot only
    where the wall's own `top` is what stops it (a low partition, not a clock it would hang under)."""
    w, h = wide * scale, tall * scale
    middle = min(max(at, rect[0] + w / 2), rect[1] - w / 2)
    low = max(rect[2], min(foot, rect[3] - h))
    if low < foot - 1e-6 and rect[3] < top - CLEAR - 1e-6:
        return None
    return [round(v, 3) for v in (middle - w / 2, middle + w / 2, low, low + h)]


PICTURES = re.compile(r"picture|flame|photo")      # Let's Go's own framed pictures, by their part's name


def place(faces, cell, size, grid, held, hung=()):
    """(rectangle [x0, x1, y0, y1], the face's z, the act's cell, the walked cell, the part of Let's Go's to leave out or None) or None. `size`: (wide, tall, foot) at the thing's own size;
    `held`: cells other acts have. On the nearest face that has room: at its own size, nearest FireRed's cell along the wall, at its own foot
    height where that is free, else the lowest free; else as large as it fits, not under SMALLEST (W3 a to c)."""
    wide, tall, foot = size
    at = cell[0] + 0.5
    # what other wall things have taken is taken (W2)
    faces = [dict(f, taken=f["taken"] + [[r[0], r[1], r[2], r[3], "hung"] for r, z in hung if z == f["z"]]) for f in faces]
    for face in _order(faces, cell):
        best = None
        for rect in free(face):
            scale = min(1.0, (rect[1] - rect[0]) / wide, (rect[3] - rect[2]) / tall)
            if scale < SMALLEST - 1e-6:
                continue
            drawn = _fit(rect, scale, wide, tall, foot, at, face["top"])
            read = drawn and _read_from(drawn, face["z"], grid, held)
            if read is None:
                continue
            key = (-round(scale, 3), round(abs((drawn[0] + drawn[1]) / 2 - at), 3), abs(drawn[2] - foot) > 1e-3, drawn[2])
            if best is None or key < best[0]:
                best = key, (drawn, face["z"], *read, None)
        if best:
            return best[1]
    for face in _order(faces, cell):      # no free wall in the room: the rectangle of Let's Go's own nearest picture (W3 d)
        own = [b for b in face["taken"] if PICTURES.search(b[4])]
        for box in sorted(own, key=lambda b: abs((b[0] + b[1]) / 2 - at)):
            scale = min(1.0, (box[1] - box[0]) / wide, (box[3] - box[2]) / tall)
            drawn = _fit(box[:4], scale, wide, tall, box[2], (box[0] + box[1]) / 2, face["top"] + 1)
            read = _read_from(drawn, face["z"], grid, held)
            if read:
                return drawn, face["z"], *read, box[4]
    return None
