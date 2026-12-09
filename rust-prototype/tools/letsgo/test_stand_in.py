"""SV-1, SV-2, SV-6, SV-7, SV-8 (design/SEVII-look-by-rule.md): which Sevii maps the rules make, their donor, their sky, and how each
warp is drawn. Hand-made maps, pure Python: no game file is read.
usage: python test_stand_in.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in  # noqa: E402


def made(rows, tileset, kind='MAP_TYPE_UNDERGROUND', section='MAPSEC_LOST_CAVE', warps=(), behaviors=None, indoor=False):
    w = len(rows[0])
    beh = behaviors or [0] * (w * len(rows))
    return dict(id='m', tiles=rows, behaviors=beh, map_type=kind, region_section=section, indoor=indoor,
                tilesets=['primary/general', tileset], warps=[dict(at=list(a), map='x') for a in warps])


def test_only_sevii_maps_outside_rooms_are_made():
    assert stand_in.is_sevii(made(['.'], 'secondary/cave'))
    assert not stand_in.is_sevii(made(['.'], 'secondary/cave', section='MAPSEC_CERULEAN_CAVE'))     # Kanto's own piece
    assert not stand_in.is_sevii(made(['.'], 'secondary/mart', kind='MAP_TYPE_INDOOR', indoor=True))


def test_a_map_takes_its_donor_by_tileset_and_an_unknown_tileset_stops_the_import():
    assert stand_in.donor(made(['.'], 'secondary/mt_ember')) == ('r023d01', 'r023d0101_00')
    assert stand_in.donor(made(['.'], 'secondary/sevii_islands_45', kind='MAP_TYPE_ROUTE')) == ('area02', 'town009_00')
    try:
        stand_in.donor(made(['.'], 'secondary/trainer_tower', kind='MAP_TYPE_ROUTE'))
    except stand_in.SeviiError as e:
        assert 'secondary/trainer_tower' in str(e)
    else:
        raise AssertionError('an unknown tileset must stop the import')


def test_the_sky_comes_from_the_tileset_not_the_map_type():
    # Mt. Ember's summit: MAP_TYPE_UNDERGROUND on the outdoor tileset
    assert stand_in.has_sky(made(['.'], 'secondary/sevii_islands_123', kind='MAP_TYPE_UNDERGROUND'))
    assert not stand_in.has_sky(made(['.'], 'secondary/mt_ember', kind='MAP_TYPE_UNDERGROUND'))


def test_each_warp_is_drawn_by_its_behaviour():
    rows = ['.....', '.....']
    beh = [stand_in.MB_LADDER, 0x65, stand_in.MB_FALL_WARP, stand_in.MB_CAVE_DOOR, 0x69] + [0] * 5
    cave = made(rows, 'secondary/cave', warps=[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)], behaviors=beh)
    looks = stand_in.warp_looks(cave)
    assert looks[(0, 0)] == ('ladder', None)
    assert looks[(1, 0)] == ('arrow', (0, 1))          # MB_SOUTH_ARROW_WARP: the wall stays open on the south side
    assert looks[(2, 0)] == ('hole', None)
    assert looks[(3, 0)] == ('opening', None)          # a cave door inside a cave is an opening in its wall
    assert looks[(4, 0)] == ('entry', None)
    outside = made(rows, 'secondary/sevii_islands_67', kind='MAP_TYPE_ROUTE', warps=[(3, 0)], behaviors=beh)
    assert stand_in.warp_looks(outside)[(3, 0)] == ('mouth', None)    # under the sky it is a cave mouth


def test_the_donor_gives_its_floor_and_wall_materials_and_its_wall_height_from_its_own_faces():
    flat = lambda x, z, y: [((x - .5, y, z - .5), (x + .5, y, z - .5), (x + .5, y, z + .5)), ((x - .5, y, z - .5), (x + .5, y, z + .5), (x - .5, y, z + .5))]
    wall = lambda x, z, h: [((x - .5, 0, z), (x + .5, 0, z), (x + .5, h, z)), ((x - .5, 0, z), (x + .5, h, z), (x - .5, h, z))]
    tris = [('rockfloor', t) for x in range(4) for t in flat(x, 0, 0.0)] + [('moss', t) for t in flat(9, 0, 0.0)]
    tris += [('cliff', t) for x, h in ((0, 2.0), (1, 2.0), (2, 3.0)) for t in wall(x, 3, h)] + [('trim', t) for t in wall(7, 3, 0.5)]
    looks = stand_in.donor_looks(tris)
    assert looks['floor'] == 'rockfloor' and looks['wall'] == 'cliff'
    assert looks['wall_height'] == 2.0               # the median of the walls' heights (2, 2, 3 and the trim's 0.5)


def test_a_wall_shows_its_top_and_the_sides_that_meet_what_one_walks_on():
    fm = made(['XX.', 'XXX'], 'secondary/cave')
    faces = stand_in.wall_runs(fm, lambda x, z: fm['tiles'][z][x] == 'X')
    assert (1, 0, (1, 0)) in faces and (2, 1, (0, -1)) in faces       # the two sides that meet the open cell (2, 0)
    assert sum(1 for f in faces if f[2] is None) == 5 and len(faces) == 7


def test_a_made_face_repeats_its_picture_as_often_as_on_the_donor():
    faces = [('rock', [(0, 0, 0), (2, 0, 0), (2, 0, 2)], [(0, 0), (1, 0), (1, 1)]),       # half a picture to a tile along each side
             ('rock', [(0, 0, 0), (2, 0, 2), (0, 0, 2)], [(0, 0), (1, 1), (0, 1)]),
             ('moss', [(0, 0, 0), (1, 0, 0), (1, 0, 1)], [(0, 0), (4, 0), (4, 4)])]
    assert abs(stand_in.picture_rate(faces, 'rock') - 0.5) < 1e-9


def test_an_arrow_warp_and_a_cave_door_leave_their_wall_open_and_a_fall_warp_has_no_floor():
    rows = ['XXXXX',
            'XX.XX',
            '.....',
            'XXXXX']
    beh = [0] * 20
    beh[2 * 5 + 0] = 0x63                  # MB_WEST_ARROW_WARP at the map's edge: nothing to open
    beh[2 * 5 + 4] = 0x65                  # MB_SOUTH_ARROW_WARP: the wall south of it opens
    beh[1 * 5 + 2] = stand_in.MB_CAVE_DOOR  # a notch, entered from the south: the wall north of it opens
    beh[2 * 5 + 2] = stand_in.MB_FALL_WARP
    fm = made(rows, 'secondary/cave', warps=[(0, 2), (4, 2), (2, 1), (2, 2)], behaviors=beh)
    warps = stand_in.warp_looks(fm)
    assert stand_in.opened(fm, warps) == {(4, 3): (0, 1), (2, 0): (0, -1)}
    open_ = stand_in.opened(fm, warps)
    is_wall = lambda x, z: rows[z][x] == 'X' and (x, z) not in open_
    holes = {c for c, (look, _) in warps.items() if look == 'hole'}
    faces = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), is_wall, holes)
    floors = {(round(sum(p[0] for p in q) / 4), round(sum(p[2] for p in q) / 4)) for q in faces['floor']}
    assert (4, 3) in floors and (2, 0) in floors and (2, 2) not in floors
    fm['tiles'] = ['XXXXX', 'X...X', '.....', 'XXXXX']           # a cave door open on two sides is not a notch
    try:
        stand_in.opened(fm, warps)
    except stand_in.SeviiError as e:
        assert '[2, 1]' in str(e)
    else:
        raise AssertionError('a cave door that is no notch must stop the import')


def test_a_warp_takes_the_donors_usual_piece_stood_across_the_way_one_goes():
    def piece(key, x0, x1, z0, z1, n=2):
        tri = ((x0, 0.0, z0), (x1, 0.0, z1), (x1, 1.0, z1))
        return dict(parts=[dict(key=key, tris=[('ladder001', tri)] * n)], bbox=(x0, x1, z0, z1))
    a, b, c = piece((0, 5), 0, 1, 0, 0.1), piece((0, 1), 3, 4, 2, 2.1), piece((1, 0), 0, 1, 0, 0.1, n=4)
    assert stand_in.usual_thing([c, a, b]) is b             # two share a shape; of them the first by key
    assert stand_in.usual_thing([]) is None
    assert stand_in.yaw_across(a, (0, 1)) == 0.0             # wide along x: already across a south way
    assert abs(stand_in.yaw_across(a, (1, 0)) - 1.5707963) < 1e-6    # turned to stand across an east way


def test_a_turned_piece_has_its_middle_at_the_origin():
    import math
    t = dict(bbox=(16.0, 18.0, -69.0, -68.0))             # a piece far from the model's origin, its middle (17, -68.5)
    for yaw in (0.0, math.pi / 2):
        tx, tz = stand_in.turned_root(t, yaw)
        c, s = math.cos(yaw), math.sin(yaw)
        x, z = 17.0 * c + -68.5 * s + tx, -17.0 * s + -68.5 * c + tz   # glTF's turn about y, then the root
        assert abs(x) < 1e-9 and abs(z) < 1e-9


def test_a_cell_one_walks_on_shows_its_firered_class_in_the_donors_picture_of_that_class():
    rows = ['Xgp.', 'W...']
    beh = [0, stand_in.MB_TALL_GRASS, 0, 0, 0x15, stand_in.MB_SAND, stand_in.MB_MOUNTAIN_TOP, 0]
    fm = made(rows, 'secondary/sevii_islands_123', kind='MAP_TYPE_ROUTE', section='MAPSEC_ONE_ISLAND', behaviors=beh)
    got = [stand_in.cell_class(fm, x, z) for z in range(2) for x in range(4)]
    assert got == ['blocked', 'grass', 'path', 'grass', 'water', 'sand', 'rock', 'grass']
    quads = stand_in.class_quads(fm, lambda x, z: 0.0)
    assert sorted((k, len(v)) for k, v in quads.items()) == [('grass', 3), ('path', 1), ('rock', 1), ('sand', 1)]
    up = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))            # a floor face (its normal is up)
    big = ((0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 0.0, 2.0))
    side = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 5.0, 0.0))          # a wall: never counted
    pics = {'grass01_com_soil01_com': ['grass01_com', 'soil01_com'], 'grass02_com': ['grass02_com'],
            'cliff01_com_sand01_com': ['cliff01_com', 'sand01_com'], 'wall': ['cliff09_com']}
    faces = [('grass01_com_soil01_com', up), ('grass02_com', big), ('cliff01_com_sand01_com', up), ('wall', side), ('wall', side)]
    assert stand_in.class_pictures(faces, pics.get, 'm') == dict(grass=('grass02_com', 'grass02_com'), path=('soil01_com', 'grass01_com_soil01_com'),
                                                                 sand=('sand01_com', 'cliff01_com_sand01_com'), rock=('cliff01_com', 'cliff01_com_sand01_com'))
    assert stand_in.pictures_in('grass01_com_soil01_com', ['soil01_com', 'grass01_com', 'grass01', 'sand01_com']) == ['grass01_com', 'soil01_com']
    try:
        stand_in.class_pictures(faces[:2], pics.get, 'one_island')
    except stand_in.SeviiError as e:
        assert 'one_island' in str(e) and 'sand' in str(e)
    else:
        raise AssertionError('a class the donor has no picture for must stop the import')


def test_the_made_faces_stand_on_firered_ground_and_the_walls_reach_the_donors_height():
    import tempfile
    fm = made(['XXX', 'X.X', 'XXX'], 'secondary/cave')
    is_wall = lambda x, z: fm['tiles'][z][x] == 'X'
    faces = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), is_wall)
    assert len(faces['floor']) == 1 and all(p[1] == 0.0 for p in faces['floor'][0])
    tops = [q for q in faces['wall'] if all(p[1] == 2.0 for p in q)]
    sides = [q for q in faces['wall'] if q not in tops]
    assert len(tops) == 8 and len(sides) == 4                      # each wall cell's top, and the four sides round the floor
    path = os.path.join(tempfile.mkdtemp(), 'm.glb')
    stand_in.write_faces(path, faces, dict(floor=None, wall=None), dict(floor=0.5, wall=0.5))
    made_back = stand_in.glb_faces(path)
    assert len(made_back) == 2 * (1 + 8 + 4)
    def facing_y(t):                                               # the y of the side a triangle shows (its winding)
        (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
        return (bz - az) * (cx - ax) - (bx - ax) * (cz - az)
    assert all(facing_y(t) > 0 for m, t, _ in made_back if m == 'sevii_floor')        # the floor shows its top
    assert sum(1 for m, t, _ in made_back if m == 'sevii_wall' and facing_y(t) > 0) == 16   # each wall top shows its top


def test_no_map_with_a_row_and_no_kanto_map_is_made_by_the_sevii_rules():
    # SV-9: the maps the Sevii rules make are none the table makes, so every file of those is made as before.
    import import_letsgo_field as field
    maps = field.world()
    made_ = field.sevii_maps(maps)
    assert made_ and not set(made_) & set(field.plan())
    assert all(maps[m]['region_section'] in stand_in.SEVII_MAPSECS and not stand_in.has_sky(maps[m]) for m in made_)
    # SV-B: the 28 islands under the open sky, none with a row either, and a whole run makes both (sevii_made)
    isles = field.sevii_islands(maps)
    assert len(isles) == 28 and not set(isles) & set(field.plan()) and all(stand_in.has_sky(maps[m]) for m in isles)
    assert field.sevii_made(maps) == made_ + isles


def test_the_map_lies_where_the_donors_sea_covers_every_water_cell_of_it():
    # a sea of 10 x 6 tiles with an island (a hole) at x 3..5, z 2..3
    sea = {(x, z) for x in range(10) for z in range(6)} - {(x, z) for x in range(3, 6) for z in range(2, 4)}
    wet = {(0, 0), (1, 0), (0, 1)}
    dx, dz = stand_in.sea_offset(wet, sea)
    assert all((x + dx, z + dz) in sea for x, z in wet)
    # of the places that cover it, the one nearest the sea's middle (the island is there): two tiles off, the first in z then x
    assert (dx, dz) == (4, 0), (dx, dz)
    assert stand_in.sea_offset(set(), sea) == (0, 0)
    # water wider than the sea: nowhere
    assert stand_in.sea_offset({(x, 0) for x in range(11)}, sea) is None


def test_the_water_cells_lie_on_a_bed_under_the_sea_and_a_sea_with_no_plane_stops_the_import():
    # Treasure Beach's case: FireRed's ground 0 over a sea at -0.5. Each group of water cells is one bed, a rim under the sea, and
    # the ground goes half a unit under it (the importer), so the floor the game draws 0.35 under the ground lies under the sea.
    fm = made(['..WW', '..WW', '....', 'W...'], 'secondary/sevii_islands_45', kind='MAP_TYPE_ROUTE')
    beds = stand_in.sea_beds('m', fm, lambda x, z: 0.0, [-0.5])
    assert sorted((sorted(b['set']), b['level']) for b in beds) == [([(0, 3)], -0.62), ([(2, 0), (2, 1), (3, 0), (3, 1)], -0.62)]
    assert all(b['level'] - 0.5 - 0.35 < -0.5 for b in beds)
    try:
        stand_in.sea_beds('treasure_beach', fm, lambda x, z: 0.0, [])
        assert False, 'a sea with no flat plane was taken'
    except stand_in.SeviiError as e:
        assert 'treasure_beach' in str(e) and 'SV-8' in str(e)


def test_no_local_name_of_the_importer_s_map_function_hides_a_function_of_the_module():
    # 7e5d0958 named a local of import_map `sevii_sea`, the function import_map calls for every island before it: Python made the name
    # local through the whole function and every island stopped with UnboundLocalError (the Opus read, 12-09). Read from the source.
    import symtable
    path = os.path.join(HERE, 'import_letsgo_field.py')
    top = symtable.symtable(open(path, encoding='utf-8').read(), path, 'exec')
    functions = {c.get_name() for c in top.get_children() if c.get_type() == 'function'}
    imap = next(c for c in top.get_children() if c.get_name() == 'import_map')
    hidden = sorted(n for n in imap.get_identifiers() if n in functions and imap.lookup(n).is_local())
    assert hidden == [], hidden


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
