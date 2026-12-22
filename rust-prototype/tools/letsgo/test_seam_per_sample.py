"""The seam blend meets the neighbour at every sample of the first row, not at each cell's middle alone (BUG-ddda6afb, the steps along a cell).
A ground that rises and falls inside one cell (two models' grounds are not one shape) was met at the cell's middle and interpolated linearly
between middles: at the cell's ends it stood up to 0.6 off its neighbour, a step a player crosses at the border. Census on the owner's 1.0.0
install: 33 of 56 borders over 0.10 along their open cells, 16 over 0.25, while the cell-middle step was 0.09 at most."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain, import_letsgo_field as imp  # noqa: E402

RES = 4
RIPPLE = [0.4, -0.1, 0.3, -0.4]       # the neighbour's edge column, sample by sample inside each cell: the cell's middle sees only its mean


def rows_map(mid, rows, connections):
    w = len(rows[0])
    return dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=connections, props=[])


def rippled_world():
    a = rows_map('a', ['......'] * 6, [dict(direction='left', map='b', offset=0)])
    b = rows_map('b', ['..'] * 6, [dict(direction='right', map='a', offset=0)])
    grid_b = [[1.0 + (RIPPLE[j % RES] if i >= 2 * RES - 2 else 0.0) for i in range(2 * RES)] for j in range(6 * RES)]
    return a, {'a': a, 'b': b}, {'b': dict(res=RES, width=2, height=6, grid=grid_b)}


def levelled(a, maps, made):
    grid = [[0.0] * (6 * RES) for _ in range(6 * RES)]
    offset, residuals = imp.edge_level(a, grid, RES, maps, made, log=lambda *x: None)
    grid = [[round(v + offset, 3) for v in row] for row in grid]
    imp.blend_edges(a, grid, RES, residuals)
    return grid


def test_the_first_row_meets_the_neighbour_at_every_sample_of_a_cell():
    a, maps, made = rippled_world()
    grid = levelled(a, maps, made)
    theirs = made['b']['grid']
    for j in range(RES, 5 * RES):       # the rows between the end cells' outer parts
        assert abs(grid[j][0] - theirs[j][2 * RES - 1]) < 0.002, (j, grid[j][0], theirs[j][2 * RES - 1])      # today up to 0.5 off at the cell's ends


def test_a_walk_across_the_border_meets_no_step_along_any_cell():
    a, maps, made = rippled_world()
    grid = levelled(a, maps, made)
    worst = 0.0
    for q in range(4 * RES, 20 * RES):      # z from 1.4 on, in sixteenths of a tile, as a player's feet cross
        z = q / (RES * 4.0) * 1.0 - 0.5
        ours = terrain.sample(RES, grid, -0.5 + 0.01, z)
        theirs = terrain.sample(RES, made['b']['grid'], 1.5 - 0.01, z)
        worst = max(worst, abs(ours - theirs))
    assert worst < 0.05, worst


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)


def test_census_every_border_of_world_json_meets_sample_by_sample():
    """All borders of the real world (every connection, read from each side): a neighbour made first whose edge ground ripples inside every cell, a flat
    map levelled and blended to it: along every cell of the shared edge the first row stands where the neighbour's does at every sample (< 0.002)."""
    import math
    import world_fit
    try:
        import register_areas
        maps = register_areas.world()
    except Exception as e:     # no world data here
        print('skipped:', e)
        return
    checked = 0
    rippled = {}        # a neighbour's made grid is built once (several borders share it): the census once built a fresh 120 x 480 list of lists per border
    for mid in sorted(maps):
        fm = maps[mid]
        if fm['indoor'] or not fm['connections']:
            continue
        h, w = len(fm['tiles']), len(fm['tiles'][0])
        for c in fm['connections']:
            nb = maps.get(c['map'])
            if nb is None or nb['indoor']:
                continue
            hb, wb = len(nb['tiles']), len(nb['tiles'][0])
            ripple = lambda j, i: 3.0 + 0.4 * math.sin(j * 1.7 + i * 0.9) + 0.002 * i
            if c['map'] not in rippled:
                rippled[c['map']] = dict(res=RES, width=wb, height=hb, grid=[[ripple(j, i) for i in range(wb * RES)] for j in range(hb * RES)])
            made = {c['map']: rippled[c['map']]}
            grid = [[0.0] * (w * RES) for _ in range(h * RES)]
            one = dict(fm, connections=[c])
            offset, residuals = imp.edge_level(one, grid, RES, maps, made, log=lambda *x: None)
            grid = [[round(v + offset, 3) for v in row] for row in grid]
            imp.blend_edges(one, grid, RES, residuals)
            d = c['direction']
            for (ca, cb, _) in world_fit.shared_edge(fm, nb, c):
                for q in range(RES):
                    if d in ('up', 'down'):
                        mine = grid[0 if d == 'up' else h * RES - 1][ca[0] * RES + q]
                        theirs = made[c['map']]['grid'][hb * RES - 1 if d == 'up' else 0][cb[0] * RES + q]
                    else:
                        mine = grid[ca[1] * RES + q][0 if d == 'left' else w * RES - 1]
                        theirs = made[c['map']]['grid'][cb[1] * RES + q][wb * RES - 1 if d == 'left' else 0]
                    assert abs(mine - theirs) < 0.002, (mid, c['map'], d, ca, q, mine, theirs)
            checked += 1
    assert checked >= 100, checked
    print('census: %d borders (each connection from its own side), first rows meet at every sample' % checked)


def test_the_frozen_importer_levels_by_the_live_seam_blend():
    """BUG-ddda6afb (design SEAM-RELEASED-MAPS-DESIGN): tools/letsgo_released (Pallet Town, Route 1) takes edge_level and blend_edges from
    tools/letsgo/seam_blend.py, not from its own copies; the `terrain` seam_blend reads is the frozen folder's own."""
    import subprocess
    here = os.path.dirname(os.path.abspath(__file__))
    released = os.path.join(here, '..', 'letsgo_released')
    code = ("import sys; sys.path.insert(0, %r); import import_letsgo_field as f, terrain; "
            "print(f.edge_level.__module__, f.blend_edges.__module__, terrain.__file__)" % released)
    env = {k: v for k, v in os.environ.items() if k != 'PYTHONPATH'}
    for attempt in range(2):
        out = subprocess.run([sys.executable, '-I', '-c', code], capture_output=True, text=True, env=env, cwd=released, timeout=120)
        if out.returncode == 0 or out.stdout or out.stderr:
            break       # a child that ends with exit 1 and no word at all could not start under memory pressure: it is started once more, never a second time after it spoke
    # The message names the exit code and both streams: a child that ends with exit 1 and nothing printed (a process that could not start or load
    # under memory pressure) once failed this test with an empty message and nothing to read.
    assert out.returncode == 0, f"exit {out.returncode}; stdout {out.stdout[-300:]!r}; stderr {out.stderr[-600:]!r}"
    mod_a, mod_b, terrain_file = out.stdout.split(None, 2)
    assert (mod_a, mod_b) == ('seam_blend', 'seam_blend'), out.stdout
    assert os.path.samefile(os.path.dirname(terrain_file.strip()), released), terrain_file
