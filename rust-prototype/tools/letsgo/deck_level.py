"""PIER-DECK-1221 (card route12-deck-join): a bridge that crosses a border at one height stays at that height. A deck is tied to the sea and cannot
bend; the land beside it can ramp. Pure functions: the deck's edge samples (`deck_edge`, written into a map's height file), the pairs two made maps'
decks form across a border, the level they give, and how deep the blend toward a deck border goes. `import_letsgo_field.level_with_sea`, `blend_edges`
and `settle_borders` use them."""
import world_fit

MATCH = 0.125            # BLEND_INSET: half a sample at res 4: two deck samples this close along the edge are the same plank
DECK_ROWS_MIN = 3        # blend_at's own depth
DECK_ROWS_MAX = 12       # a tilt of 0.25 over 12 rows falls 0.02 a cell, under what a plank shows


def _border_samples(fm, res, direction):
    """[(sample row j, sample column i)] of the sample row or column nearest the edge `direction`, with k (tiles, along the edge) for each."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if direction in ('up', 'down'):
        j = 0 if direction == 'up' else h * res - 1
        return [(j, i, (i + 0.5) / res - 0.5) for i in range(w * res)]
    i = 0 if direction == 'left' else w * res - 1
    return [(j, i, (j + 0.5) / res - 0.5) for j in range(h * res)]


def deck_edge(fm, res, deck_y):
    """The `deck_edge` key of a height file: {direction: [[k, y], ...]}, k the deck sample's place along the edge (tiles, as seam_blend.along_samples),
    y the deck's drawn top there. `deck_y`: {(j, i): y} for the deck's samples. Only the directions whose last row holds deck samples."""
    out = {}
    for d in ('up', 'down', 'left', 'right'):
        row = [[round(k, 4), round(deck_y[(j, i)], 3)] for j, i, k in _border_samples(fm, res, d) if (j, i) in deck_y]
        if row:
            out[d] = row
    return out


def deck_pairs(fm, res, deck_y, maps, made):
    """[(connection, neighbour id, own y, neighbour's y)]: the edge samples where this map has deck (`deck_y`) and a MADE neighbour's `deck_edge` has a
    sample within MATCH of the same place along the edge (the neighbour's k is this map's k moved by the connection's offset). A neighbour made
    without the key (a released map) gives none."""
    pairs = []
    for c in fm['connections']:
        nb = made.get(c['map'])
        nm = maps.get(c['map'])
        if nb is None or nm is None or not nb.get('deck_edge'):
            continue
        theirs = nb['deck_edge'].get(world_fit.OPPOSITE[c['direction']])
        if not theirs:
            continue
        horizontal = c['direction'] in ('up', 'down')
        shift = {(a[0] if horizontal else a[1]): (b[0] if horizontal else b[1]) - (a[0] if horizontal else a[1]) for a, b, _ in world_fit.shared_edge(fm, nm, c)}
        for j, i, k in _border_samples(fm, res, c['direction']):
            if (j, i) not in deck_y:
                continue
            cell = int(round(k))
            if cell not in shift:
                continue
            kb = k + shift[cell]
            near = min(theirs, key=lambda s: abs(s[0] - kb))
            if abs(near[0] - kb) <= MATCH:
                pairs.append((c, c['map'], deck_y[(j, i)], near[1]))
    return pairs


def deck_held(fm, res, on, maps, made):
    """{(x, z): y}: the deck cells `on` of this map that meet a MADE neighbour's deck (its `deck_edge`) at a border, with the level that map drew there."""
    out = {}
    for d in ('up', 'down', 'left', 'right'):
        for j, i, k in _border_samples(fm, res, d):
            cell = (i // res, j // res)
            if cell not in on:
                continue
            got = [p[3] for p in deck_pairs(fm, res, {(j, i): 0.0}, maps, made) if p[0]['direction'] == d]
            if got:
                out[cell] = got[0]
    return out


def deck_level(pairs):
    """The level the decks ask: the mean over all pairs of (the neighbour's y - this map's), or None with no pair."""
    if not pairs:
        return None
    return sum(nb - own for _, _, own, nb in pairs) / len(pairs)


def deck_rows(fm, res, deck_y, direction):
    """How deep the blend toward a deck border goes: the length (cells) of the run of deck cells from the border along its normal, at least
    DECK_ROWS_MIN and at most DECK_ROWS_MAX. One straight tilt over the deck's own run, never a bend at the border."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cells = {(i // res, j // res) for (j, i) in deck_y}
    n = 0
    while True:
        if direction == 'up':
            ok = any((x, n) in cells for x in range(w))
        elif direction == 'down':
            ok = any((x, h - 1 - n) in cells for x in range(w))
        elif direction == 'left':
            ok = any((n, z) in cells for z in range(h))
        else:
            ok = any((w - 1 - n, z) in cells for z in range(h))
        if not ok or n >= DECK_ROWS_MAX:
            break
        n += 1
    return max(DECK_ROWS_MIN, min(DECK_ROWS_MAX, n))


def deck_cells(fm, res, deck_y, maps, made):
    """{(x, z)}: every cell with deck samples when a deck pair exists on this map (a deck is one run: `settle_borders` never eases any cell of it,
    so the easing never bends the planks within three rows of the border). Empty with no pair."""
    if not deck_pairs(fm, res, deck_y, maps, made):
        return set()
    return {(i // res, j // res) for (j, i) in deck_y}
