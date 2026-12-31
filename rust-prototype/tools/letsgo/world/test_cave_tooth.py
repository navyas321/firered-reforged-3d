"""BUG-5e1a7c44, design cave-stepped-walls rule S: a course of cave rock is never half a cell wide (one half cell a course over both its
neighbours was a point of rock: a slope takes the whole half cell and leaves no top)."""
import glob
import json
import os

import pytest

import made_ground
import make_zone


def cave(rows, heights):
    return dict(kind='cave', cells=rows, heights=heights, floor=[''.join('g' for _ in r) for r in rows], floor_kinds={'g': 'ground'})


def teeth(half):
    """The rock half cells of a cell that is not level that stand over both half cells beside them, in their row or their column."""
    level = lambda q: len({half[2 * (q[0] // 2) + a, 2 * (q[1] // 2) + b][0] for a in (0, 1) for b in (0, 1)}) == 1
    out = []
    for (i, j), (h, role) in sorted(half.items()):
        if role != 'lid' or level((i, j)):
            continue
        for a, b in (((i - 1, j), (i + 1, j)), ((i, j - 1), (i, j + 1))):
            if a in half and b in half and h > half[a][0] + 0.01 and h > half[b][0] + 0.01:
                out.append((i, j))
                break
    return out


def stepped():
    rows = ['############', '#..........#', '############', '############', '######.....#', '######.....#', '############']
    return cave(rows, [[100 if z < 3 or (z == 3 and x < 6) else 0 for x in range(12)] for z in range(7)])


def test_no_half_cell_of_rock_stands_a_course_over_both_its_neighbours():
    zone = stepped()
    assert teeth(made_ground.surface(zone, {'r': 1.0})) == []
    made_ground.faces(zone, {'r': 1.0})


def test_a_wall_stepping_across_and_down_four_times_has_no_tooth():
    rows = ['############', '#..........#', '#..........#', '##.........#', '###........#', '#####......#', '######.....#']
    wall = {(1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (1, 3), (2, 4), (3, 5), (4, 6)}
    rows = [''.join('#' if (x, z) in wall or c == '#' and z < 2 else '.' if 0 < x < 11 else '#' for x, c in enumerate(r)) for z, r in enumerate(rows)]
    heights = [[100 if rows[z][x] != '#' and x > z - 1 else 0 for x in range(12)] for z in range(7)]
    zone = cave(rows, heights)
    assert teeth(made_ground.surface(zone, {'r': 1.0})) == []
    made_ground.faces(zone, {'r': 1.0})


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named (FIRERED_MADE_WORLD)')
def test_no_made_cave_has_a_tooth():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        dress = json.load(f)
    found = {}
    for path in sorted(glob.glob(os.path.join(os.environ['FIRERED_MADE_WORLD'], 'zones', '*.json'))):
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        if zone.get('kind') != 'cave' or '@' in path or not zone.get('cells'):
            continue
        rocks = {c for group, _, _, _ in make_zone.boulder_blocks(zone) for c in group}
        laid = dict(zone, cells=make_zone.floored(zone['cells'], rocks))
        if 'floor' in zone:
            laid['floor'] = make_zone.under_boulders(zone)
        if 'heights' in zone:
            laid['heights'] = make_zone.boulder_heights(zone)
        laid = made_ground.laid(laid)
        stood = make_zone.stood_of(os.environ['FIRERED_MADE_WORLD'], zone.get('zone'))
        if stood:
            laid = dict(laid, stood=sorted(stood), pitch=dress['views']['cave'][0])
        here = teeth(made_ground.surface(laid, made_ground.tops_of(dress)))
        if here:
            found[os.path.basename(path)] = here
    assert not found, found
