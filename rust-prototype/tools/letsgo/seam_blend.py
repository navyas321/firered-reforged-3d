"""The seam blend (WR-7, BUG-ddda6afb): how a map's ground meets the maps beside it, sample by sample. Moved unchanged out of
import_letsgo_field.py so the frozen importer (tools/letsgo_released: Pallet Town, Route 1) levels by the same rule (design
SEAM-RELEASED-MAPS-DESIGN.md)."""
import terrain, world_fit


def along_samples(res):
    """The offsets (tiles, from a cell's middle) of the `res` samples a cell holds along an edge: the height map's own sample columns or rows
    ((j + 0.5) / res - 0.5): -0.375, -0.125, 0.125, 0.375 at res 4, and 0.0 at res 1."""
    return [(q + 0.5) / res - 0.5 for q in range(res)]


def edge_level(fm, grid, res, maps, made, log=print, later=(), water=None, fixed=None):
    """WR-7: how much to raise a map's own ground (made with base 0) so it meets the maps already made beside it:
    along each shared edge, the neighbour's height at the edge minus this map's, over the cells open in both maps
    (all the edge's cells if none is open). Several neighbours: the mean, weighted by their cells. Returns
    (offset, [(connection, [(edge cell's coordinate along the edge, residual)])]): what is left after the offset,
    cell by cell along every shared edge (blend_edges takes it out near the edge, so no step is left at any cell).
    SF-9h: `water` ({map id: its water cells}): no level is measured on water. A pair of edge cells where either is water is left out, and an edge
    with no dry pair measures nothing (weight 0, as a neighbour that is not made); a sea's bed is dug under its shore, so a level read there
    dug the neighbour down (Route 20 to a dug bed under Route 19: down 2.06). `fixed`: the offset is this (flood_lift's), the residuals are taken against it."""
    water = water or {}
    measured = []
    for c in fm['connections']:
        nb = made.get(c['map'])
        if nb is None:
            # S-1: a neighbour that is not made (a kit map, or one made later) stands at the mean height of this
            # edge (models.spread_bases): this edge takes its own mean, so no step is left whatever the edge's slope.
            if c['map'] not in maps or c['map'] in later:
                continue                    # a map of the table made after this one is levelled to this one
            edge = world_fit.shared_edge(fm, maps[c['map']], c)
            ins = 0.5 / res
            ia = {'up': (0, ins), 'down': (0, -ins), 'left': (ins, 0), 'right': (-ins, 0)}[c['direction']]
            own = []
            for a, b, _ in edge:
                ax, az = world_fit.edge_point(fm, a, c['direction'])
                for dl in along_samples(res):
                    ux, uz = (dl, 0.0) if c['direction'] in ('up', 'down') else (0.0, dl)
                    own.append(((a[0] if c['direction'] in ('up', 'down') else a[1]) + dl, terrain.sample(res, grid, ax + ia[0] + ux, az + ia[1] + uz)))
            if own:
                mean = sum(v for _, v in own) / len(own)
                log(f"{fm['id']}: edge with {c['map']} ({c['direction']}): not made, the edge takes its mean {mean:.3f}")
                measured.append((c, 0.0, 0, [(k, mean - v) for k, v in own], False))
            continue
        edge = world_fit.shared_edge(fm, maps[c['map']], c)
        cells = [(a, b) for a, b, both in edge if both] or [(a, b) for a, b, _ in edge]
        if water:
            dry_pair = lambda a, b: tuple(a) not in water.get(fm['id'], ()) and tuple(b) not in water.get(c['map'], ())
            cells = [(a, b) for a, b in cells if dry_pair(a, b)]
        opposite = world_fit.OPPOSITE[c['direction']]
        diffs = []
        along = []
        for a, b in [(a, b) for a, b, _ in edge]:
            ax, az = world_fit.edge_point(fm, a, c['direction'])
            bx, bz = world_fit.edge_point(maps[c['map']], b, opposite)
            # Just inside each map's edge (a sample at the edge itself would read the other side's slope).
            ins = 0.5 / res
            ia = {'up': (0, ins), 'down': (0, -ins), 'left': (ins, 0), 'right': (-ins, 0)}[c['direction']]
            ib = {'up': (0, -ins), 'down': (0, ins), 'left': (-ins, 0), 'right': (ins, 0)}[c['direction']]
            own = terrain.sample(res, grid, ax + ia[0], az + ia[1])
            theirs = terrain.sample(nb['res'], nb['grid'], bx + ib[0], bz + ib[1])
            if (a, b) in cells:
                diffs.append(theirs - own)
            # BUG-ddda6afb (the steps along a cell): the residual is read at every sample of the cell's first row, not at its middle alone. A ground
            # that rises and falls inside a cell (the two models' grounds are not one shape) met its neighbour at the middle and stood up to 0.6 off
            # at the cell's ends: the first rows must meet sample by sample for a walk across the border to feel no step.
            k = a[0] if c['direction'] in ('up', 'down') else a[1]
            for dl in along_samples(res):
                ux, uz = (dl, 0.0) if c['direction'] in ('up', 'down') else (0.0, dl)
                o_ = terrain.sample(res, grid, ax + ia[0] + ux, az + ia[1] + uz)
                t_ = terrain.sample(nb['res'], nb['grid'], bx + ib[0] + ux, bz + ib[1] + uz)
                along.append((k + dl, t_ - o_))
        if diffs:
            measured.append((c, sum(diffs) / len(diffs), len(diffs), along, True))
            log(f"{fm['id']}: edge with {c['map']} ({c['direction']}): {len(diffs)} cell(s), the neighbour {sum(diffs) / len(diffs):+.3f} higher")
    if not measured:
        return (0.0 if fixed is None else fixed), []
    total = sum(n for _, _, n, _, _ in measured)
    offset = sum(d * n for _, d, n, _, _ in measured) / total if total else 0.0
    if fixed is not None:
        offset = fixed
    # What is left after the offset: a made neighbour's difference less the offset; an unmade one's mean less the cell.
    left = [(c, [(k, r - (offset if rel else 0.0)) for k, r in along]) for c, _, _, along, rel in measured]
    return offset, [(c, cells) for c, cells in left if any(abs(r) > 0.005 for _, r in cells)]


def walk_residuals(fm, maps, residuals, res):
    """BUG-3ef82d8b: the seam blend is for the walk. `residuals` as edge_level returns them ([(connection, [(k, r)])], k the edge sample's place
    along the edge in tiles) with r = 0.0 on every sample whose edge cell pair is not open (world_fit.shared_edge's `both` false), except
    (1) a run of not-open cells of at most 2 between two open cells keeps its residual, interpolated between the two (no one-tile notch between
    two walk rows) and (2) the kept run is widened by one sample at each end (the side slope starts outside the walk cell). A blocked row is
    then not reshaped: the map keeps its own level there and the step stands at the seam, which the hole ground's skirt draws."""
    out = []
    for c, cells in residuals:
        nb = maps.get(c['map'])
        if nb is None or not cells:
            out.append((c, list(cells)))
            continue
        horizontal = c['direction'] in ('up', 'down')
        is_open = {(a[0] if horizontal else a[1]): both for a, _, both in world_fit.shared_edge(fm, nb, c)}
        ordered = sorted(cells)
        cell_of = [int(round(k)) for k, _ in ordered]
        kept = [is_open.get(n, False) for n in cell_of]
        # A blocked run of 1 or 2 cells with an open cell on each side is bridged.
        n = len(ordered)
        i = 0
        while i < n:
            if kept[i]:
                i += 1
                continue
            j = i
            while j < n and not kept[j]:
                j += 1
            run_cells = {cell_of[q] for q in range(i, j)}
            consecutive = len(run_cells) == cell_of[j - 1] - cell_of[i] + 1
            if 0 < i and j < n and len(run_cells) <= 2 and consecutive and cell_of[i] - cell_of[i - 1] == 1 and cell_of[j] - cell_of[j - 1] == 1:
                (k0, r0), (k1, r1) = ordered[i - 1], ordered[j]
                bridged = [(ordered[q][0], r0 + (r1 - r0) * (ordered[q][0] - k0) / (k1 - k0)) for q in range(i, j)]
                for q, (_, r) in zip(range(i, j), bridged):
                    ordered[q] = (ordered[q][0], r)
                    kept[q] = True
            i = j
        result = [(k, r if kept[q] else 0.0) for q, (k, r) in enumerate(ordered)]
        # Widened by one sample at each end of a kept run, with the end sample's residual.
        for q in range(n):
            if kept[q]:
                for nq in (q - 1, q + 1):
                    if 0 <= nq < n and not kept[nq]:
                        result[nq] = (ordered[nq][0], ordered[q][1])
        out.append((c, result))
    return out


# The height map's first sample row stands half a sample step inside a map's edge (blend_edges: (j + 0.5) / res - 0.5, res 4 here): the fall-off starts there, so that row, the
# nearest ground to the neighbour, takes the whole residual. Starting it at the edge itself left 0.125 / rows of the residual as a step at every seam
# whose residual is large (Lavender to Route 12: 0.22).
BLEND_INSET = 0.125


def blend_at(fm, residuals, x, z, rows=3):
    """WR-7, SW-15: what the blend adds at the point (x, z) (tile units, a cell's middle at a whole number): along each edge with a
    residual, the residual there (between the edge cells' middles, the end cells' beyond them) times (1 - d / rows), d the point's distance
    from that edge in tiles; nothing at d >= rows. A point past the edge (d < 0: a piece that runs on beyond the map) takes d = 0, the
    edge's own full residual, so the blend is continuous across the edge. blend_edges adds this to every sample of the height map; D-1016:
    a ground piece's vertex in the band gets the same number."""
    total = 0.0
    for c, cells in residuals:
        cells = sorted(cells)
        d = {'up': z + 0.5, 'down': len(fm['tiles']) - 0.5 - z, 'left': x + 0.5, 'right': len(fm['tiles'][0]) - 0.5 - x}[c['direction']]
        if d >= rows:
            continue
        k = x if c['direction'] in ('up', 'down') else z
        # The residual along the edge, between the cells' middles. Past the connection's own cells (a neighbour that meets only part of the
        # edge) there is nothing to meet: the end cell's residual falls to nothing over as many tiles as the blend is deep, counted from the end cell's outer edge (BUG-ddda6afb: it
        # used to stand there in full, and a second neighbour on the same edge, Water Path's three, was met over the first one's cells with
        # the sum of all three residuals: a step of 2.6 at Green Path).
        if k <= cells[0][0]:
            r = cells[0][1] * max(0.0, 1 - max(0.0, cells[0][0] - 0.5 - k) / rows)
        else:
            r = cells[-1][1] * max(0.0, 1 - max(0.0, k - cells[-1][0] - 0.5) / rows)
            for (k0, r0), (k1, r1) in zip(cells, cells[1:]):
                if k <= k1:
                    r = r0 + (r1 - r0) * (k - k0) / max(k1 - k0, 1e-9)
                    break
        total += r * (1 - max(d - BLEND_INSET, 0.0) / (rows - BLEND_INSET))
    return total


def blend_edges(fm, grid, res, residuals, rows=3, deck_rows=None):
    """WR-7: where two neighbours disagree, the ground is blended toward each edge's own height over the three rows
    nearest it, so no step is left at any seam (blend_at, one connection after the other, each rounded as it is added).
    `deck_rows` ({direction: rows}, deck_level.deck_rows): a border a bridge's deck crosses is blended over the deck's own run, one straight tilt."""
    H, W = len(grid), len(grid[0])
    for c, cells in residuals:
        for j in range(H):
            for i in range(W):
                x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                add = blend_at(fm, [(c, cells)], x, z, (deck_rows or {}).get(c['direction'], rows))
                if add:
                    grid[j][i] = round(grid[j][i] + add, 3)
