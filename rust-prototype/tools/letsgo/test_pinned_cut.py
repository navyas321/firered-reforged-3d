"""BUG-268a6413 (D-1152, replacing D-1141): the entry's own building at its best pinned fit that still covers one or two edge cells one walks on is kept and
marked to be cut by pieces over them (`scene_ground.cut_over_cells`, the deck's cut): at most 2 cells, none a door cell or in front of a door, each with a
walkable cell beside it that the building does not cover; else it stays a stand-in as D-595 has it. Made maps, parts and scene: no game file is read."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
from test_area_rules import made_map
from test_meet_ground import box_building

# FireRed blocks rows 0..3; row 4 and below are open. The entry (a door in the building's front) is (4, 4).
ROWS = ['XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', '.........', '.........', '.........', '.........']


def strip(x0, x1, z0, z1, top):
    """A low part standing in front of the walls: a box with a top face `top` high."""
    quad = lambda y: [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]
    face = []
    for i in range(int((z1 - z0) / 0.25)):          # the box is solid: a wall in every quarter of a cell across it
        zm = z0 + 0.125 + 0.25 * i
        face += [((x0, 0.0, zm), (x1, 0.0, zm), (x1, top, zm)), ((x0, 0.0, zm), (x1, top, zm), (x0, top, zm))]
    tris = [('bm_comwall01', t) for t in quad(0.0) + quad(top) + face]
    return dict(key=(2, 0), kind='building', tris=tris, bbox=(x0, x1, z0, z1))


def place(top, pinned=True, width=2.0, force=None, with_strip=True):
    fm = made_map(ROWS)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
    rec = dict(doors=[door], name='own')
    wall = box_building(0.0, 8.0, 1.0, 4.5)
    # a strip along the door's own row, to its right: scaling about the door's face never takes it off the row
    parts = [wall, strip(6.0, 6.0 + width, 4.5, 5.5, top)] if with_strip else [wall]

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
    lines = []
    chosen = imp.place_building(Models(), [(rec, door, 'own')], entry, fm, lambda x, z: 0.0, log=lines.append, pinned=pinned, force=force)
    return chosen, lines


def test_one_or_two_edge_cells_are_cut_by_pieces_and_the_building_is_kept():
    chosen, lines = place(0.5)
    assert chosen is not None and chosen['cells'] == [], lines
    assert chosen['cut'] == ((6, 4), (7, 4)), chosen
    assert (2, 0) in chosen['keep'] and (1, 0) in chosen['keep'], 'no whole part is taken off: the cut is by pieces'
    assert any('D-1152' in l for l in lines), lines


def test_the_cut_holds_for_a_wall_that_reaches_head_height_too():
    chosen, lines = place(2.0)
    assert chosen is not None and chosen['cut'] == ((6, 4), (7, 4)) and (2, 0) in chosen['keep'], lines


def test_more_than_two_cells_stay_a_stand_in(monkeypatch):
    # (a strip wholly in front of the door is mended by sliding the building back, OB-4 ii: test_place_building; this test is D-1152's own rule, without the slide)
    monkeypatch.setattr(imp, 'SLIDE_MAX', 0.0)
    chosen, lines = place(0.5, width=3.0)
    assert chosen is not None and 'cut' not in chosen and len(chosen['cells']) == 3, (chosen, lines)
    assert any('STAND-IN for this building (D-595)' in l for l in lines), lines


def test_the_bounds_of_the_cut():
    fm = made_map(ROWS)
    free = lambda cells, door=(), cover=(): imp.cut_cells_ok(cells, door, set(cover), fm)
    assert free([(6, 4)]) and free([(6, 4), (7, 4)])
    assert not free([]) and not free([(5, 4), (6, 4), (7, 4)]), 'one or two'
    assert not free([(6, 4)], door=[(6, 4)]), 'never a door cell or the cell in front of a door'
    assert not free([(6, 4)], cover=[(6, 5), (5, 4), (7, 4), (6, 3)]), 'no walkable neighbour the building leaves free: a tunnel into the building'
    assert free([(6, 4)], cover=[(5, 4), (7, 4), (6, 3)]), 'one free neighbour is enough (a notch at the edge)'


def covered_by(path, fm, res, grid, skip=()):
    """The cells one walks on that the building's glb covers by the placement's own measure (area_rules.placed_cells): half or more of the cell's samples
    (world_fit.SUB squared) under a standing triangle between a quarter tile and head height over the ground, the ground read at the triangle's middle."""
    import terrain
    import world_fit
    import scenery_kinds
    import area_rules
    samples = {}
    for _, mat, tri in world_fit.glb_triangles(path, materials=True):
        if mat and scenery_kinds.kind(mat) == 'walk':
            continue
        g = terrain.sample(res, grid, sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
        for sx, sz in world_fit.low_samples(tri, g):
            samples.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
    return sorted(c for c, ss in samples.items() if len(ss) >= world_fit.SUB ** 2 / 2 and area_rules.walkable(fm, *c) and c not in skip)


def test_the_cut_buildings_of_the_import_cover_no_cell_one_walks_on():
    """The census over an import (FIRERED_LETSGO_ASSETS): Saffron's Gym with the Dojo and Route 16's gate building, the two the cut changed, stand on no
    cell one walks on beyond their own door cells."""
    import json
    import pytest
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets or not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')):
        pytest.skip('no import named (FIRERED_LETSGO_ASSETS)')
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        pytest.skip(str(e))
    import area_rules
    root = os.path.join(assets, 'letsgo')
    man = json.load(open(os.path.join(root, 'scenery.json'), encoding='utf-8'))
    from test_standin_signs import placed_scenes
    seen = {}
    for mid, tile in (('saffron', (46, 12)), ('route16', (20, 13))):
        h = json.load(open(os.path.join(root, f'{mid}_height.json'), encoding='utf-8'))
        fm = maps[mid]
        doors = {(x, z) for z in range(len(fm['tiles'])) for x in range(len(fm['tiles'][0])) if (fm.get('behaviors') or [0] * 9999)[z * len(fm['tiles'][0]) + x] in area_rules.DOOR_BEHAVIOURS}
        for b, f in placed_scenes(man, mid):
            if tuple(int(c) for c in b['tile']) != tile:
                continue
            seen[mid] = covered_by(os.path.join(root, f), fm, h['res'], h['grid'], skip=doors)
    print('cells one walks on under the cut buildings:', seen)
    assert set(seen) == {'saffron', 'route16'} and not any(seen.values()), seen


def test_force_judges_only_the_one_fit_it_names():
    """BUG-70e70b97 (G3 of the mirror join): `force` = (scale, axes): that fit only, never another scale, never a cut."""
    chosen, _ = place(0.5, with_strip=False, force=(0.9, (1.0, 1.0)))
    assert chosen is not None and chosen['scale'] == 0.9 and chosen['cells'] == [] and not chosen.get('axis'), chosen
    chosen, _ = place(0.5, with_strip=False, force=(0.85, (0.9, 1.0)))
    assert chosen is not None and chosen['scale'] == 0.85 and chosen['axis'] == (0.9, 1.0) and chosen['cells'] == [], chosen
    chosen, _ = place(0.5, with_strip=False)
    assert chosen['scale'] == 1.0, 'unforced, the largest scale that fits'


def test_force_on_a_fit_that_covers_cells_is_no_clean_fit():
    for force in ((1.0, (1.0, 1.0)), (0.95, (0.95, 1.0))):
        chosen, lines = place(0.5, force=force)
        assert chosen is None or chosen['cells'] or chosen.get('cut'), (force, chosen, lines)
        assert chosen is None or chosen['scale'] in (force[0], 1.0)


def test_a_strip_wholly_in_front_of_the_door_slides_the_building_back_in_place_building():
    """OB-4 (ii) through place_building: the 3-cell strip that kept the building a stand-in (above) lies wholly in front of the door: the building is kept, slid back."""
    chosen, lines = place(0.5, width=3.0)
    assert chosen is not None and chosen['cells'] == [] and chosen['dst'][1] < 4.0 + 0.5 - 0.99, (chosen['dst'], lines)
    assert any('slides back' in l for l in lines), lines
