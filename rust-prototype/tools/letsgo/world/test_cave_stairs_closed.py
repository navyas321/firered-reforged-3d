"""BUG-5e1a7c83 (design/cave-corner-steps-design-1231.md, rule 2): beside a flight of stairs a cave has no hole: every spot of the cells round
it has ground under it, and wherever that ground jumps a face stands between the two heights. Made-up fields, and the made caves of a world
(FR3D_MADE_WORLD, the world's folder) where one is named."""
import json
import os
from pathlib import Path

import numpy
import pytest

import made_ground
from test_cave_round_turns import ROW
from test_cave_two_floors import _field, _stair

STEP = 0.1      # cells between the spots asked
JUMP = 0.04     # cells: a difference of two spots' heights that a face must stand in


def _triangles(shapes):
    out = []
    for role, items in shapes.items():
        if role in ('frost', 'growth_edge'):
            continue
        for it in items:
            if role.startswith(made_ground.COURSED):
                def rungs(line):
                    ys = [line[0][1] + (line[-1][1] - line[0][1]) * k / 6 for k in range(7)]
                    return [(made_ground.line_at(line, y)[0], y, made_ground.line_at(line, y)[1]) for y in ys]
                left, right = rungs(it[0]), rungs(it[1])
                for k in range(6):
                    out += [(left[k], right[k], right[k + 1]), (left[k], right[k + 1], left[k + 1])]
            else:
                out += [(it[0], it[i], it[i + 1]) for i in range(1, len(it) - 1)]
    return numpy.array(out, float)


def holes(shapes, flights, width, height):
    """[(what, x, z)] round the cells of `flights`: a spot with no ground under it, or a jump of the ground with no face in it."""
    tris = _triangles(shapes)
    e1, e2 = tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0]
    n = numpy.cross(e1, e2)
    level = tris[numpy.abs(n[:, 1]) > 1e-6 * numpy.maximum(numpy.linalg.norm(n, axis=1), 1e-12)]

    def top(x, z):
        a, b, c = level[:, 0], level[:, 1], level[:, 2]
        d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
        ok = numpy.abs(d) > 1e-12
        u = numpy.where(ok, ((b[:, 2] - c[:, 2]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z - c[:, 2])) / numpy.where(ok, d, 1), -1)
        v = numpy.where(ok, ((c[:, 2] - a[:, 2]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z - c[:, 2])) / numpy.where(ok, d, 1), -1)
        inside = (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9)
        if not inside.any():
            return None
        return float((u * a[:, 1] + v * b[:, 1] + (1 - u - v) * c[:, 1])[inside].max())

    def crossed(p, q):
        d = q - p
        h = numpy.cross(d, e2)
        det = (e1 * h).sum(1)
        ok = numpy.abs(det) > 1e-12
        inv = numpy.where(ok, 1 / numpy.where(ok, det, 1), 0)
        s = p - tris[:, 0]
        u = inv * (s * h).sum(1)
        g = numpy.cross(s, e1)
        v = inv * (g @ d)
        t = inv * (e2 * g).sum(1)
        return bool((ok & (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6) & (t >= -0.5) & (t <= 1.5)).any())

    near = sorted({(x + i, z + k) for x, z in flights for i in (-1, 0, 1) for k in (-1, 0, 1) if 0 <= x + i < width and 0 <= z + k < height})
    per = int(round(1 / STEP))
    spots = {(x * per + i, z * per + k) for x, z in near for i in range(per) for k in range(per)}
    at = lambda i: (i + 0.5) * STEP + 0.0013      # (off every line of the made ground)
    ys = {s: top(at(s[0]), at(s[1])) for s in spots}
    out = [('no ground', round(at(i), 2), round(at(k), 2)) for (i, k), y in ys.items() if y is None]
    for (i, k), y in ys.items():
        for j, m in ((i + 1, k), (i, k + 1)):
            z = ys.get((j, m))
            if y is None or z is None or abs(y - z) <= JUMP:
                continue
            mid = (y + z) / 2
            if not crossed(numpy.array((at(i), mid, at(k))), numpy.array((at(j), mid + 0.0007, at(m)))):
                out.append(('open side', round(at(i), 2), round(at(k), 2), round(y, 2), round(z, 2)))
    return sorted(out, key=str)


def run_in(shapes, laid):
    """The sloped ground pieces lying in a rock cell west or east of a flight: the flight's slope run in under the rock, where it ends in a
    wedge no side closes against the round rock's foot."""
    cells, flights = laid['cells'], made_ground.flights(laid)
    beside = {(x + i, z) for x, z in flights for i in (-1, 1) if 0 <= x + i < len(cells[z]) and cells[z][x + i] == '#' and (x + i, z) not in flights}
    out = []
    for role, items in shapes.items():
        if role.startswith(made_ground.COURSED) or role == 'lid':
            continue
        for it in items:
            mx, mz = (sum(p[k] for p in set(it)) / len(set(it)) for k in (0, 2))
            upright = len({(round(p[0], 4), round(p[2], 4)) for p in it}) < 3
            if (int(mx), int(mz)) in beside and not upright and max(p[1] for p in it) - min(p[1] for p in it) > 0.02:
                out.append((role, int(mx), int(mz)))
    return sorted(set(out))


def _open(zone):
    shapes = made_ground.faces(zone, {'r': 1.0}, ROW)
    return holes(shapes, made_ground.flights(zone), len(zone['cells'][0]), len(zone['cells']))


def test_the_check_sees_a_missing_floor_and_a_missing_face():
    flat = lambda x0, x1, y: ((x0, y, 0), (x0, y, 1), (x1, y, 1), (x1, y, 0))
    low, high = flat(0, 0.5, 0.0), flat(0.5, 1, 1.0)
    face = ((0.5, 0, 0), (0.5, 0, 1), (0.5, 1, 1), (0.5, 1, 0))
    assert not holes(dict(a=[low, high, face]), [(0, 0)], 1, 1)
    assert {h[0] for h in holes(dict(a=[low, high]), [(0, 0)], 1, 1)} == {'open side'}
    assert {h[0] for h in holes(dict(a=[low]), [(0, 0)], 1, 1)} == {'no ground'}


def test_a_stair_beside_a_rounded_corner_is_closed():
    assert not _open(_stair())
    assert not run_in(made_ground.faces(_stair(), {'r': 1.0}, ROW), _stair())


def test_a_stair_between_two_rocks_is_closed():
    """MT. EMBER SUMMIT PATH 2F (14,24): a flight one cell wide climbing between two masses of rock into the higher floor."""
    rows = ('..........', '..........', '..###.###.', '..###.###.', '..###.###.', '..........', '..........')
    floor = ['gggggggggg'] * 7
    floor[3] = 'gggggsgggg'
    zone = _field(range(7), rows=rows, floor=floor, kinds={'g': 'ground', 's': 'stairs'})
    zone['heights'] = [[100 if z < 3 else 50 if z == 3 else 0 for x in range(10)] for z in range(7)]
    assert not _open(zone)
    assert not run_in(made_ground.faces(zone, {'r': 1.0}, ROW), zone)


def _made(world, name):
    import make_zone
    import made_water
    import test_cave_ways
    zone = json.loads((world / 'zones' / f'{name}.json').read_text(encoding='utf-8'))
    blocks = make_zone.boulder_blocks(zone)
    laid = dict(zone, cells=make_zone.floored(zone['cells'], {c for g, _, _, _ in blocks for c in g}))
    if 'floor' in zone:
        laid['floor'] = make_zone.under_boulders(zone)
    if 'heights' in zone:
        laid['heights'] = make_zone.boulder_heights(zone)
    laid = made_ground.laid(made_water.under_rocks(laid))
    stood = make_zone.stood_of(str(world), name)
    if stood:
        laid = dict(laid, stood=sorted(stood), pitch=46)
    return made_ground.laid(laid, make_zone.cave_ways(laid, test_cave_ways.NoDoorway())[2])


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_WORLD'), reason='no made world named')
def test_no_stair_of_a_made_cave_has_a_hole_beside_it():
    world = Path(os.environ['FR3D_MADE_WORLD'])
    seen, found = 0, {}
    for path in sorted((world / 'zones').glob('*.json')):
        zone = json.loads(path.read_text(encoding='utf-8'))
        if path.stem[1:4].isdigit() or zone.get('kind') != 'cave':
            continue
        laid = _made(world, path.stem)
        seen += 1
        flights = made_ground.flights(laid)
        if flights:
            shapes = made_ground.faces(laid, {'r': 1.0}, ROW)
            got = holes(shapes, flights, len(laid['cells'][0]), len(laid['cells']))
            if got:
                found[path.stem] = got
    assert seen >= 60, seen
    assert not found, {k: (len(v), sorted({(int(h[1]), int(h[2]), h[0]) for h in v})[:8]) for k, v in found.items()}


# BUG-5e1a7c83 as seen on the made world (3d06178a68): beside a stair a black step a hand high. faces() was right: the second dress opened the
# rock cell the first dress had floored low and laid it at the cell's own height of the zone file, its front open.
def _second_dress_floor(tmp_path, monkeypatch, zone, first, floored):
    import sinnoh_dress
    from test_sinnoh_dress import MESHES, piece
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, floored, (), first, log=lambda *_: None)
    return [('floor', [at[i] for i in t]) for _, at, _, _, triangles in drawn for t in triangles]


def _heights_at(tris, x0, z0):
    from test_cave_two_floors import _below
    return {round(y, 2) for i in (0.1, 0.35, 0.6, 0.85) for k in (0.1, 0.35, 0.6, 0.85) for y, _ in _below(tris, x0 + i, z0 + k)}


def test_the_second_dress_floors_a_rock_cell_by_a_stair_where_the_first_did(tmp_path, monkeypatch):
    from test_cave_two_floors import _level_tris, _shapes
    zone = _stair()
    zone['heights'][4][2] = 25      # the rock beside the stair says the stair's middle; the fill lies at the walk floor, 0
    first = [t for _, t in _level_tris(_shapes(zone))
             if zone['cells'][int(sum(p[2] for p in t) / 3)][int(sum(p[0] for p in t) / 3)] == '#']
    got = _heights_at(_second_dress_floor(tmp_path, monkeypatch, zone, first, {(2, 4)}), 2, 4)
    assert got and 0.25 not in got, got


def test_the_second_dress_leaves_shut_a_rock_cell_the_first_floored_as_a_slope(tmp_path, monkeypatch):
    """MT. EMBER SUMMIT PATH 2F (15,24): floored 0.5 to 0.75 by the first dress, laid flat at 1.0 it stood open over a dark notch."""
    zone = _stair()
    zone['heights'][4][2] = 100
    first = [((2.0, 0.5, 4.0), (2.0, 0.75, 5.0), (3.0, 0.75, 5.0))]
    got = _heights_at(_second_dress_floor(tmp_path, monkeypatch, zone, first, {(2, 4)}), 2, 4)
    assert 1.0 not in got, got


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_WORLD'), reason='no made world named')
def test_no_floored_rock_cell_of_a_made_cave_is_opened_over_lower_ground():
    import math
    import sinnoh_dress
    world, found = os.environ['FR3D_MADE_WORLD'], {}
    for path in sorted(Path(world, 'zones').glob('*.json')):
        zone = json.loads(path.read_text(encoding='utf-8'))
        if path.stem[1:4].isdigit() or zone.get('kind') != 'cave' or not zone.get('heights'):
            continue
        floored = set(sinnoh_dress.floored_by(world, path.stem))
        if not floored:
            continue
        first = sinnoh_dress.outdoor_floor(world, path.stem, zone)
        opened = floored - sinnoh_dress.floored_apart(zone, first)
        for t in first:
            x, z = (math.floor(sum(p[i] for p in t) / 3) for i in (0, 2))
            upright = abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) < 1e-6
            if (x, z) in opened and zone['cells'][z][x] == '#' and not upright and zone['heights'][z][x] / 100 - min(p[1] for p in t) > 0.05:
                found.setdefault(path.stem, set()).add((x, z))
    assert not found, {k: (len(v), sorted(v)[:6]) for k, v in found.items()}


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_WORLD'), reason='no made world named')
def test_no_step_stands_beside_the_summit_s_stair(tmp_path, monkeypatch):
    """MT. EMBER SUMMIT PATH 2F: cells (13,25) and (15,25) beside the stair, level with the walk floor south of them."""
    import sinnoh_dress
    world, name = os.environ['FR3D_MADE_WORLD'], 'mt_ember_summit_path_2f'
    zone = json.loads(Path(world, 'zones', name + '.json').read_text(encoding='utf-8'))
    tris = _second_dress_floor(tmp_path, monkeypatch, zone, sinnoh_dress.outdoor_floor(world, name, zone), sinnoh_dress.floored_by(world, name))
    for cell in ((13, 25), (15, 25)):
        walk = zone['heights'][cell[1] + 1][cell[0]] / 100
        got = _heights_at(tris, *cell)
        assert got and max(got) <= walk + 0.01, (cell, walk, got)


# BUG-5e1a7cbd: the stone steps laid on a cave's flight (make_zone.stair_pieces) against the rock beside it. The donor's cuts are a cell
# wide (`left`, `middle`, `right`) and half a cell (the two of a flight one cell wide), read from the made pieces.
def step_slots(laid):
    """[(x, z, side, what)] of each flight cell beside rock where the steps or the wall's foot stop short of the cell's edge."""
    import make_zone
    flights, cells = made_ground.flights(laid), laid['cells']
    parts = ('left', 'middle', 'right', 'narrow_left', 'narrow_right')
    steps = make_zone.stair_pieces(laid, {part: (part, 0.0) for part in parts})
    sides = made_ground.sides(laid, {'r': 1.0})
    out = []
    for x, z in sorted(flights):
        ends = [(p['at'][0] - w / 2, p['at'][0] + w / 2) for p in steps if int(p['at'][2]) == z and int(p['at'][0]) == x
                for w in (0.5 if p['model'].startswith('narrow') else 1.0,)]
        for turn, edge, beyond in ((90, x, x - 1), (270, x + 1, x + 1)):      # (the side faces east from the west, west from the east)
            if not (0 <= beyond < len(cells[z]) and cells[z][beyond] == '#') or (beyond, z) in flights:
                continue
            if abs((min(a for a, _ in ends) if turn == 90 else max(b for _, b in ends)) - edge) > 1e-6:
                out.append((x, z, turn, 'the step'))
            feet = [s for s in sides if (s['lo'][0] // 2, s['lo'][1] // 2) == (x, z) and s['turn'] == turn]
            if len(feet) != 2 or any(abs(s['line'] - edge) > 1e-6 for s in feet):
                out.append((x, z, turn, 'the wall'))
    return out


def test_the_steps_of_a_flight_between_two_rocks_end_at_the_walls_foot():
    rows = ('..........', '..........', '..###.###.', '..###.###.', '..###.###.', '..........', '..........')
    floor = ['gggggggggg'] * 7
    floor[3] = 'gggggsgggg'
    zone = _field(range(7), rows=rows, floor=floor, kinds={'g': 'ground', 's': 'stairs'})
    zone['heights'] = [[100 if z < 3 else 50 if z == 3 else 0 for x in range(10)] for z in range(7)]
    assert made_ground.flights(zone) and not step_slots(zone)


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_WORLD'), reason='no made world named')
def test_no_step_of_a_made_cave_stops_short_of_the_rock_beside_it():
    world = Path(os.environ['FR3D_MADE_WORLD'])
    seen, found = 0, {}
    for path in sorted((world / 'zones').glob('*.json')):
        zone = json.loads(path.read_text(encoding='utf-8'))
        if path.stem[1:4].isdigit() or zone.get('kind') != 'cave' or zone.get('sky'):
            continue
        laid = _made(world, path.stem)
        seen += len(made_ground.flights(laid))
        if step_slots(laid):
            found[path.stem] = step_slots(laid)
    print('stair cells of the indoor caves:', seen, found)
    assert seen >= 17, seen
    assert not found, found
