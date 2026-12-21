"""one-island-slits (BUG-2561de2a, BUG-6660a320): One Island around (10,19) showed thin blue slits through the sand and a dark hole beside the cell RED stands on.
Two edges did not meet, both found in the made files of 1.3.0 (one_island_bed.glb, treasure_beach_ground.glb):
  1. the bed of a Sevii island is flat per cell, the shallows raised to the rock's feet (-0.55) beside the deep bed (-0.8), with NO face between two cells of different heights,
     and a map's bed ends on its border where the next map's bed starts at its own height (One Island (9,19) -0.8 | Treasure Beach (9,0) -0.55): the sea showed through;
  2. the rock of a map's edge cell had no side toward the walked land of the map beside it (the sea edge got one in one-island-bank), a hole of sky between Treasure Beach's rock
     and One Island's grass.
usage: python -m pytest test_one_island_slits.py"""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import cliff_mesh  # noqa: E402
import harbour_rules as hr  # noqa: E402
import stand_in  # noqa: E402
import world_fit  # noqa: E402

from test_cliff_mesh import LOOKS, _lowest_y, donor  # noqa: E402
band_templates = cliff_mesh.band_templates


def walk(flat, **kw):
    path = os.path.join(tempfile.mkdtemp(), 'bed.glb')
    hr.write_walk(path, [(c, 'sevii_floor_sand') for c in sorted(flat)], {}, [], [[0.0] * 8], 1, flat=flat, **kw)
    return [t for _, _, t in world_fit.glb_triangles(path, materials=True)]


def upright(tris):
    out = []
    for t in tris:
        ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
        vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
        n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
        if abs(n[1]) < 1e-9 * (1 + sum(abs(c) for c in n)):
            out.append((t, n))
    return out


def test_a_step_between_two_bed_cells_has_its_face_and_a_border_cell_its_skirt():
    flat = {(0, 0): -0.55, (1, 0): -0.8}
    assert upright(walk(flat)) == [], 'without the rule the bed is flat quads only: the slit'
    faces = upright(walk(flat, risers=True, size=(2, 1), deep=-0.8))
    step = [(t, n) for t, n in faces if all(abs(v[0] - 0.5) < 1e-6 for v in t)]
    assert step, 'a face on the line between the two cells'
    for t, n in step:
        assert {round(v[1], 3) for v in t} <= {-0.8, -0.55} and n[0] > 0, 'from the lower bed up to the higher, looking toward the lower cell'
    assert sorted({round(v[1], 3) for t, _ in step for v in t}) == [-0.8, -0.55]
    # the higher cell leaves the map on three sides (west, north, south): a skirt on each, looking out, down to the deepest bed; the deep cell has none
    for axis, at, sign in ((0, -0.5, -1), (2, -0.5, -1), (2, 0.5, 1)):
        sk = [(t, n) for t, n in faces if all(abs(v[axis] - at) < 1e-6 for v in t) and all(v[0] < 0.6 for v in t)]
        assert sk and all(n[axis] * sign > 0 for _, n in sk), (axis, at)
    assert not [1 for t, _ in faces if all(abs(v[0] - 1.5) < 1e-6 for v in t) or (all(v[0] > 0.6 for v in t) and all(abs(abs(v[2]) - 0.5) < 1e-6 for v in t))], 'a cell at the deepest bed has no face'


def test_equal_beds_have_no_face_and_a_cell_inside_the_map_has_no_skirt():
    assert upright(walk({(0, 0): -0.8, (1, 0): -0.8}, risers=True, size=(2, 1), deep=-0.8)) == []
    assert upright(walk({(1, 1): -0.55}, risers=True, size=(3, 3), deep=-0.8)) == [], 'only the border has a skirt'


def test_the_island_bed_asks_for_the_faces_and_other_maps_do_not():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'wet_rules.py'), encoding='utf-8').read()
    assert "flat=flat, risers=sevii, size=" in src and "entry.get('sevii')" in src.split('def bed_step')[1].split('def pond_cell_groups')[0]


def test_a_rock_side_at_the_edge_over_the_walked_land_beside_is_made_down_to_the_ground_only():
    fm = dict(tiles=['.' * 7 for _ in range(7)])
    cells = {(x, z) for x in range(2, 5) for z in range(4, 7)}
    t = band_templates(donor())
    run = lambda **kw: cliff_mesh.mesh_faces(fm, lambda x, z: 0.0, LOOKS, lambda x, z: (x, z) in cells, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs, **kw)
    south = lambda x, z: z > 6.3 and 2.8 < x < 4.2
    sides = lambda m: [tri for tris in m.values() for tri, _ in tris if south(*(sum(v[i] for v in tri) / 3 for i in (0, 2)))]
    _, base, _ = run(water=lambda x, z: False, bed=-0.8)
    _, sea, grid = run(water=lambda x, z: False, bed=-0.8, outside=lambda x, z: True)
    _, land, _ = run(water=lambda x, z: False, bed=-0.8, outside=lambda x, z: cliff_mesh.LAND)
    assert not sides(base), 'no side at the edge with nothing said about what lies past it'
    assert sides(land) and _lowest_y(land, south) >= -1e-6, 'a side from the lid to the ground'
    assert _lowest_y(sea, south) <= -0.8, 'the sea keeps its side down to the bed'
    # and a side where nothing is said to be past the edge is still none: False
    _, none, _ = run(water=lambda x, z: False, bed=-0.8, outside=lambda x, z: False)
    assert not sides(none)


def test_the_cell_past_the_border_is_land_where_the_neighbour_is_walked_and_the_edge_no_sea():
    import import_letsgo_field as F
    one = dict(id='one', tiles=['....', '....', '..X.'], connections=[dict(direction='down', offset=0, map='two')])
    two = dict(id='two', tiles=['.X..', '....'], connections=[dict(direction='up', offset=0, map='one')])
    maps = dict(one=one, two=two)
    out = F.sea_beyond_edge(one, maps)
    assert out(0, 3) == cliff_mesh.LAND and out(2, 3) == cliff_mesh.LAND, 'two walks below (0, 2) and (2, 2)'
    assert not out(1, 3), 'the neighbour blocks (1, 0): nothing walked lies past it'
    assert not out(-1, 1) and not out(4, 1)
    assert F.sea_beyond_edge(one)(0, 3) is False, 'without the world, as before'
    sea = dict(id='s', tiles=['WWWW', '....'], connections=[dict(direction='up', offset=0, map='two')])
    assert F.sea_beyond_edge(sea, dict(s=sea, two=two))(1, -1) is True, 'the sea edge stays the sea'
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'outside=sea_beyond_edge(fm, maps)' in src and 'out, built, log, maps, ' in src      # the call also passes the building plan after `maps` (made rock under a building); the pin is that `maps` is passed
    assert area_rules.beyond_walked


def test_the_foot_of_a_rock_on_the_border_asks_the_map_that_lies_there():
    """12-21: a side over the next map's land asked this map for the class of a cell it does not have: past the east or south border the import ended with an error (Kindle Road, One Island,
    Treasure Beach), past the west or north one it read the cell of the opposite edge."""
    import import_letsgo_field as F
    grass, sand = 0, stand_in.MB_SAND

    def made(name, tiles, ground, **kw):
        n = len(tiles) * len(tiles[0])
        return dict(id=name, tiles=tiles, behaviors=[ground] * n, cells=[0] * n, tilesets=[], **kw)
    mid = made('mid', ['...', '...', '...'], sand, connections=[dict(direction=d, offset=0, map=m) for d, m in (('down', 'lawn'), ('right', 'lawn'), ('up', 'beach'), ('left', 'lawn'))])
    maps = dict(mid=mid, lawn=made('lawn', ['...', '...', '...'], grass), beach=made('beach', ['...', '...', '...'], sand))
    on = F.grass_beside(mid, maps)
    assert on(1, 3) and on(3, 1), 'the lawn below and to the east'
    assert on(-1, 1), 'the lawn to the west, not the sand of this map\'s own east edge'
    assert not on(1, -1), 'the beach to the north'
    assert not on(1, 1), 'a cell of this map is asked as before'
    assert not F.grass_beside(mid)(1, 3), 'nothing is known past the border without the world: no grass'


def test_the_row_names_the_islands_whose_bed_has_steps_or_whose_rock_meets_walked_land():
    """The 23 Sevii maps whose bed file of 1.3.0 holds two neighbouring cells of different heights (1440 such edges, 8 of them across a map border), read from the made files; the four maps whose
    rock has an edge cell over a walked cell of the map beside (One Island, Sevault Canyon entrance, Seven Island, Water Path) are among them."""
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'one-island-slits.json'), encoding='utf-8'))
    assert row['at'] == '1.3.1' and len(row['areas']) == 23 and row['areas'] == sorted(row['areas'])
    assert {'one_island', 'treasure_beach', 'kindle_road', 'sevault_canyon_entrance', 'seven_island', 'water_path'} <= set(row['areas'])
