"""The narrowest way between two sets of walked cells: the smallest set of cells that parts them (a vertex cut, found as the
largest number of ways that share no cell). For what FireRed shuts with one tree or one short line and Let's Go leaves wider."""
STEPS = ((0, -1), (-1, 0), (1, 0), (0, 1))


def narrowest(walked, near, far, held=(), limit=24):
    """The cells, in reading order; None when more than `limit` are needed, or nothing can part them. `near`, `far` and `held`
    cells are never taken."""
    near, far = set(near) & walked, set(far) & walked
    keep = near | far | set(held)
    if not near or not far or near & far:
        return None
    flow = {}  # (from, to) -> units; a cell is two ends, "in" (0) and "out" (1)

    def edges(node):
        cell, out = node
        if out:
            for dx, dy in STEPS:
                n = (cell[0] + dx, cell[1] + dy)
                if n in walked:
                    yield (n, 0), 1 << 20
            yield (cell, 0), 0
        else:
            yield (cell, 1), 1 << 20 if cell in keep else 1
            for dx, dy in STEPS:
                n = (cell[0] + dx, cell[1] + dy)
                if n in walked:
                    yield (n, 1), 0

    for found in range(limit + 1):
        came = {(c, 1): None for c in near}
        todo, end = list(came), None
        for node in todo:
            for to, room in edges(node):
                if to not in came and room - flow.get((node, to), 0) > 0:
                    came[to] = node
                    if to[0] in far:
                        end = to
                        break
                    todo.append(to)
            if end:
                break
        if end is None:
            return sorted((c for (c, out) in came if not out and (c, 1) not in came), key=lambda c: (c[1], c[0]))
        while came[end] is not None:
            a = came[end]
            flow[(a, end)] = flow.get((a, end), 0) + 1
            flow[(end, a)] = flow.get((end, a), 0) - 1
            end = a
    return None
