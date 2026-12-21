"""route6-under-saffron: the maps the game draws beside a map, connected or not (presentation::neighbourhood and presentation::in_view, ported line for line;
world_fill::FILL). ONE source for the importer's cut of a map's pieces past its own edge. test_view_set.py holds it against the Rust rule through the
golden file view_set_golden.json, which the Rust test `view_set_golden` (presentation.rs) writes and compares."""

FILL = 8          # world_fill::FILL (tiles)


def _size(fm):
    return len(fm['tiles'][0]), len(fm['tiles'])


def neighbourhood(maps, start, depth=None):
    """[(map id, (x, z))]: `start` at (0, 0) and every map of the connection graph around it, placed by the walk (presentation::neighbourhood): breadth first, a map
    is placed once, from the first map that reaches it; an indoor map is placed but never walked on from; `depth` None is usize::MAX."""
    out = [(start, (0, 0))]
    level = [0]
    i = 0
    while i < len(out):
        mid, o = out[i]
        d = level[i]
        i += 1
        m = maps[mid]
        if (depth is not None and d >= depth) or m.get('indoor'):
            continue
        mw, mh = _size(m)
        for c in m.get('connections') or ():
            if any(k == c['map'] for k, _ in out):
                continue
            t = maps[c['map']]
            tw, th = _size(t)
            off = {'up': (c['offset'], -th), 'down': (c['offset'], mh), 'left': (-tw, c['offset'])}.get(c['direction'], (mw, c['offset']))
            out.append((c['map'], (o[0] + off[0], o[1] + off[1])))
            level.append(d + 1)
    return out


def in_view(maps, start):
    """(drawn, around) of presentation::in_view: the maps drawn around `start` with their offsets in its frame: those within FILL tiles of the start map or of one
    of its connections."""
    allm = neighbourhood(maps, start)

    def rect(e):
        w, h = _size(maps[e[0]])
        return (e[1][0], e[1][1], w, h)

    def gap(a, b):
        return max(a[0] - (b[0] + b[2]), b[0] - (a[0] + a[2]), a[1] - (b[1] + b[3]), b[1] - (a[1] + a[3]), 0)
    near = [rect(e) for e in neighbourhood(maps, start, 1)]
    drawn = [e for e in allm if any(gap(n, rect(e)) <= FILL for n in near)]
    shown = [rect(e) for e in drawn]
    around = [e for e in allm if any(gap(d, rect(e)) <= 2 * FILL for d in shown)]
    return drawn, around


def drawn_not_connected(maps, mid):
    """[(map id, (x, z))]: the outdoor maps the game draws beside `mid` (in_view of `mid`, placed in `mid`'s frame) that FireRed does not connect to it."""
    if maps[mid].get('indoor'):
        return []
    joined = {c['map'] for c in maps[mid].get('connections') or ()}
    return [(k, o) for k, o in in_view(maps, mid)[0] if k != mid and k not in joined and not maps[k].get('indoor')]
