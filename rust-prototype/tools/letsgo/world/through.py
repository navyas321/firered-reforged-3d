"""Nobody walks through a thing: a piece of a room's furniture that stands in a cell FireRed lets the player walk is moved to the nearest shut cell of
its room, turned as it was; where none is free within reach its cell is shut, unless FireRed's own events need it; no thing is ever left out."""
import math

REACH = 2      # cells each way a thing may be moved


def stands_in(x, z, wide, deep):
    """The cells a box `wide` by `deep` about (x, z) stands in: the one its middle is in, and every one it covers over half of. What only
    overhangs a neighbour stands in neither."""
    found = {(math.floor(x + 1e-3), math.floor(z + 1e-3))}
    x0, x1, z0, z1 = x - wide / 2, x + wide / 2, z - deep / 2, z + deep / 2
    for cz in range(math.floor(z0), math.ceil(z1)):
        for cx in range(math.floor(x0), math.ceil(x1)):
            if max(0, min(x1, cx + 1) - max(x0, cx)) * max(0, min(z1, cz + 1) - max(z0, cz)) > 0.5:
                found.add((cx, cz))
    return found


def _steps():
    around = [(dx, dz) for dx in range(-REACH, REACH + 1) for dz in range(-REACH, REACH + 1) if dx or dz]
    return sorted(around, key=lambda s: (abs(s[0]) + abs(s[1]), max(abs(s[0]), abs(s[1])), s[1], s[0]))      # near first; of equals, to the north


def _reached(cells, shut, needed, entries):
    """The cells of `needed` a walker from `entries` comes to or beside, the cells `shut` closed."""
    open_ = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] == '.' and c not in shut
    seen, todo = set(), [c for c in entries if open_(c)]
    seen.update(todo)
    while todo:
        x, z = todo.pop()
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n not in seen and open_(n):
                seen.add(n)
                todo.append(n)
    near = seen | {(x + dx, z + dz) for x, z in seen for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}
    return {c for c in needed if c in near}


def _into(a, b):
    """Whether the boxes (x, z, wide, deep) stand in each other: more than a sliver of ground is both's."""
    return (max(0, min(a[0] + a[2] / 2, b[0] + b[2] / 2) - max(a[0] - a[2] / 2, b[0] - b[2] / 2))
            * max(0, min(a[1] + a[3] / 2, b[1] + b[3] / 2) - max(a[1] - a[3] / 2, b[1] - b[3] / 2))) > 0.05


def clear(cells, boxes, needed=(), outline=(), entries=(), stays=()):
    """For the things `boxes` [(x, z, wide, deep)] of a room of `cells`: ({index: (dx, dz)} the moves, the cells to shut, [(index, cells)] the
    things left standing in a walked cell). `needed`: cells FireRed's own events, doors and ways use; `outline`: the room's wall cells, which
    take no thing; `entries`: where one comes in; `stays`: the things that are not moved (a seat under somebody). A thing is never moved into
    another."""
    needed, outline = set(needed), set(outline)
    walked = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] == '.'
    free_cell = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] == '#' and c not in outline
    held = [stands_in(*box) for box in boxes]
    now = list(boxes)
    moves, shut, left = {}, set(), []
    for i, (x, z, wide, deep) in enumerate(boxes):
        on = {c for c in held[i] if walked(c)}
        if not on or i in stays:
            continue
        others = set().union(*(h for j, h in enumerate(held) if j != i)) if len(held) > 1 else set()
        for dx, dz in _steps():
            there = stands_in(x + dx, z + dz, wide, deep)
            moved = (x + dx, z + dz, wide, deep)
            if all(free_cell(c) and c not in others and c not in needed for c in there) and not any(_into(moved, b) for j, b in enumerate(now) if j != i):
                moves[i], held[i], now[i] = (dx, dz), there, moved
                break
        else:
            entry = list(entries)
            if on & needed or _reached(cells, shut | on, needed - on, entry) != _reached(cells, shut, needed - on, entry):
                left.append((i, on))
            else:
                shut |= on
    return moves, shut, left
