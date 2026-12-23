"""SV-1, SV-2, SV-6, SV-7, SV-8 (design/SEVII-look-by-rule.md): which Sevii maps the rules make, their donor, their sky, and how each
warp is drawn. Hand-made maps, pure Python: no game file is read.
usage: python test_stand_in.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in  # noqa: E402


def made(rows, tileset, kind='MAP_TYPE_UNDERGROUND', section='MAPSEC_LOST_CAVE', warps=(), behaviors=None, indoor=False, cells=None):
    w = len(rows[0])
    beh = behaviors or [0] * (w * len(rows))
    return dict(id='m', tiles=rows, behaviors=beh, map_type=kind, region_section=section, indoor=indoor, cells=cells or [1] * (w * len(rows)),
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
    # metatile 1 is FireRed's plain grass (import_world's letter 'p'), 220 its yellow path, 277 its beach (yellow, and MB_SAND), 8 grass
    cells = [1, 13, 1, 220, 0, 277, 1, 8]
    fm = made(rows, 'secondary/sevii_islands_123', kind='MAP_TYPE_ROUTE', section='MAPSEC_ONE_ISLAND', behaviors=beh, cells=cells)
    got = [stand_in.cell_class(fm, x, z) for z in range(2) for x in range(4)]
    assert got == ['blocked', 'grass', 'grass', 'path', 'water', 'sand', 'rock', 'grass']
    quads = stand_in.class_quads(fm, lambda x, z: 0.0)
    assert sorted((k, len(v)) for k, v in quads.items()) == [('grass', 3), ('path', 1), ('rock', 1), ('sand', 1)]
    up = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))            # a floor face (its normal is up)
    big = ((0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 0.0, 2.0))
    side = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 5.0, 0.0))          # a wall: never counted
    pics = {'grass01_com_soil01_com': ['grass01_com', 'soil01_com'], 'grass02_com': ['grass02_com'],
            'cliff01_com_sand01_com': ['cliff01_com', 'sand01_com'], 'wall': ['cliff09_com']}
    faces = [('grass01_com_soil01_com', up), ('grass02_com', big), ('cliff01_com_sand01_com', up), ('wall', side), ('wall', side)]
    assert stand_in.class_pictures(faces, pics.get, 'm') == dict(grass=('grass02_com', 'grass02_com'), path=('soil01_com', 'grass01_com_soil01_com'),
                                                                 sand=('sand01_com', 'cliff01_com_sand01_com'), rock=('rock01_com', None))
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
    # SV-B: the 28 islands under the open sky and, since card sevii-berry-pattern, the two forests (Berry Forest, Pattern Bush): 30, none with a row either, and a whole run makes both (sevii_made)
    isles = field.sevii_islands(maps)
    assert len(isles) == 30 and not set(isles) & set(field.plan()) and all(stand_in.has_sky(maps[m]) for m in isles)
    assert field.sevii_made(maps) == made_ + field.rowless_caves(maps) + isles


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



def _island_maps():
    import import_letsgo_field as field
    maps = field.world()
    return maps, field.sevii_islands(maps)


def test_firered_s_yellow_ground_is_a_path_and_its_plain_grass_is_grass_census():
    # SV-3 (BUG-7a94a54c): a cell's ground class came from import_world's letter 'p', which is the general tileset's metatiles 1 and 4 (FireRed's
    # plain grass and its flowers): Three Island's 183 cells of yellow path wore grass, the Water Labyrinth's yellow patch wore grass and the
    # plain grass round it Cinnabar's soil. The class is FireRed's yellow ground now. A count over every island of world.json.
    maps, isles = _island_maps()
    w_of = lambda fm: len(fm['tiles'][0])
    counts = {}
    for m in isles:
        fm, n = maps[m], {}
        for z in range(len(fm['tiles'])):
            for x in range(w_of(fm)):
                c = stand_in.cell_class(fm, x, z)
                n[c] = n.get(c, 0) + 1
                if c in stand_in.GROUND_CLASSES and fm['cells'][z * w_of(fm) + x] & 0x3ff in (1, 4):
                    assert c == 'grass', (m, x, z, c)          # FireRed's plain grass and flowers are never a path
        counts[m] = n
    assert counts['three_island'].get('path', 0) == 183, counts['three_island']           # its town's yellow paths
    assert counts['water_labyrinth'].get('path', 0) == 18, counts['water_labyrinth']      # the yellow patch on its island
    assert counts['treasure_beach'].get('sand', 0) == 123 and counts['treasure_beach'].get('path', 0) == 8, counts['treasure_beach']
    assert counts['two_island'].get('path', 0) == 0 and counts['four_island'].get('path', 0) == 0      # all grass and beach in FireRed
    assert sum(n.get('path', 0) for n in counts.values()) == 293, {m: n.get('path', 0) for m, n in counts.items() if n.get('path')}


def test_the_yellow_ground_table_is_firered_s_own_tiles():
    # SV-3: YELLOW_GROUND worked out again from the decomp: every metatile of the islands' tilesets whose lower layer is at least half
    # YELLOW, and YELLOW the colour of 9 in 10 of the pixels of the MB_SAND metatiles the islands use. Needs the decomp (rust-prototype/
    # reference/pokefirered: CI fetches it for the game's data); skipped without it.
    import struct
    dec = os.path.join(HERE, '..', '..', 'reference', 'pokefirered')
    if not os.path.isdir(os.path.join(dec, 'data', 'tilesets')):
        print('skipped: no decomp at reference/pokefirered')
        return
    from PIL import Image

    def folder(name):
        return os.path.join(dec, 'data', 'tilesets', name)

    def palettes(d):
        out = []
        for i in range(16):
            path = os.path.join(d, 'palettes', '%02d.pal' % i)
            lines = open(path).read().split('\n')[3:3 + 16] if os.path.exists(path) else []
            out.append([tuple(int(v) for v in l.split()) for l in lines if l.strip()])
        return out

    def ground_pixels(primary, secondary):
        pal = palettes(folder(primary))[:7] + palettes(folder(secondary))[7:13] + palettes(folder(primary))[13:]
        tiles = [Image.open(os.path.join(folder(t), 'tiles.png')) for t in (primary, secondary)]
        metas = [open(os.path.join(folder(t), 'metatiles.bin'), 'rb').read() for t in (primary, secondary)]

        def pixels(mid):
            data, m = (metas[0], mid) if mid < 640 else (metas[1], mid - 640)
            out = []
            for e in struct.unpack_from('<4H', data, m * 16):           # the lower layer: its four tiles
                img, i = (tiles[0], e & 0x3ff) if (e & 0x3ff) < 640 else (tiles[1], (e & 0x3ff) - 640)
                across = img.width // 8
                if (i // across) * 8 + 8 > img.height:
                    continue
                for yy in range(8):
                    for xx in range(8):
                        c = img.getpixel(((i % across) * 8 + xx, (i // across) * 8 + yy))
                        c = c if isinstance(c, int) else c[0]
                        p = pal[e >> 12]
                        out.append(p[c] if c < len(p) else None)
            return out
        return pixels, [len(m) // 16 for m in metas]

    maps, isles = _island_maps()
    sand = {}
    for secondary in stand_in.ISLAND_TILESETS:
        pixels, (n_primary, n_secondary) = ground_pixels('primary/general', secondary)
        yellow = lambda mid: (lambda px: sum(1 for p in px if p == stand_in.YELLOW) * 2 >= len(px) > 0)(pixels(mid))
        assert stand_in.YELLOW_GROUND['primary/general'] == {i for i in range(n_primary) if yellow(i)}, secondary
        assert stand_in.YELLOW_GROUND[secondary] == {640 + i for i in range(n_secondary) if yellow(640 + i)}, secondary
        for m in isles:
            fm = maps[m]
            if stand_in.secondary(fm) == secondary:
                for b, c in zip(fm['behaviors'], fm['cells']):
                    if b == stand_in.MB_SAND:
                        for p in pixels(c & 0x3ff):
                            sand[p] = sand.get(p, 0) + 1
    assert max(sand, key=sand.get) == stand_in.YELLOW and sand[stand_in.YELLOW] >= 0.85 * sum(sand.values()), sand


def test_a_cave_s_water_is_a_pond_on_a_bed_and_no_wall_stands_on_it():
    # SV-11 (BUG-a1834058): a cave's water tiles, its hot springs (walked in or not) and a waterfall's foot are water; a waterfall in a wall
    # stays wall. Each group is a pond a rim under its banks, and its cells keep a floor (the bed) where a water tile had none.
    rows = ['XXXXXX',
            'X..X.X',
            'X..XWX',
            'XXXXXX']
    beh = [0] * 24
    beh[0 * 6 + 1] = stand_in.MB_WATERFALL      # a fall in the wall: wall
    beh[1 * 6 + 1] = stand_in.MB_WATERFALL      # its foot, open: water
    beh[2 * 6 + 1] = stand_in.MB_HOT_SPRINGS    # a pool one walks in
    beh[1 * 6 + 3] = stand_in.MB_HOT_SPRINGS    # a pool one cannot walk in (blocked): water, no wall
    beh[2 * 6 + 4] = 0x10                       # MB_POND_WATER ('W')
    fm = made(rows, 'secondary/mt_ember', behaviors=beh)
    water = stand_in.cave_water(fm)
    assert water == {(1, 1), (1, 2), (3, 1), (4, 2)}, water
    ponds = stand_in.cave_ponds(fm, lambda x, z: 0.0, water)
    assert sorted((sorted(p['set']), p['level']) for p in ponds) == [([(1, 1), (1, 2)], -0.12), ([(3, 1)], -0.12), ([(4, 2)], -0.12)]
    is_wall = lambda x, z: rows[z][x] == 'X' and (x, z) not in water
    faces = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=1.0), is_wall, (), water)
    floors = {(round(sum(p[0] for p in q) / 4), round(sum(p[2] for p in q) / 4)) for q in faces['floor']}
    assert {(1, 1), (1, 2), (3, 1), (4, 2)} <= floors and (1, 0) not in floors


def test_the_sevii_caves_water_census():
    # SV-11 over world.json: every Sevii cave's water tile is a pond's (none is left a hole to the earth below, as it was), and the Ember
    # Spa's four pools (37 hot spring cells and the 4 cells its falls end in) are its four ponds.
    import import_letsgo_field as field
    maps = field.world()
    got = {}
    for m in field.sevii_maps(maps):
        fm = maps[m]
        water = stand_in.cave_water(fm)
        assert {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'} <= water, m
        if water:
            got[m] = sorted(len(p['set']) for p in stand_in.cave_ponds(fm, lambda x, z: 0.0, water))
    assert got == {'icefall_cave_back': [198], 'icefall_cave_entrance': [173], 'kindle_road_ember_spa': [4, 8, 9, 20], 'navel_rock_base': [39]}, got


def test_a_cave_fireRed_switches_to_a_second_layout_is_made_in_each():
    # SV-10 (BUG-00251ba5): the Dunsparce Tunnel takes its dug-out layout once the National Pokedex is on (ON_TRANSITION); made in its first
    # layout's walls alone, the tunnel was rock and the prospector, who stands at (23, 2) in it, stood on that rock. It is made in both, and
    # it is the one Sevii cave with a second layout whose walls are not its first's.
    import import_letsgo_field as field
    maps = field.world()
    more = {m: [n for n, _ in stand_in.layouts(maps[m])] for m in field.sevii_maps(maps) if len(stand_in.layouts(maps[m])) > 1}
    assert more == {'three_island_dunsparce_tunnel': [stand_in.FIRST_LAYOUT, 'dug_out']}, more
    (_, first), (_, dug) = stand_in.layouts(maps['three_island_dunsparce_tunnel'])
    prospector = next(n for n in first['npcs'] if n['local_name'] == 'LOCALID_PROSPECTOR')
    x, z = prospector['at']
    assert first['tiles'][z][x] == 'X' and dug['tiles'][z][x] != 'X'          # rock in the first layout, the tunnel's floor in the second
    assert stand_in.warp_looks(dug) and stand_in.cave_water(dug) == stand_in.cave_water(first) == set()


def test_the_rowless_cave_floors_are_made_by_the_cave_rule_from_their_own_caves_sibling_floor():
    # BUG-273812b1 (D-1136): Seafoam B4F and Cerulean Cave B1F keep no Let's Go row (D-899) and were drawn as the kit's plain blocks. They are
    # made by the Sevii caves' rule on FireRed's layout (SV-3, SV-4), and their donor is the model of a floor of their own cave that has a row.
    import import_letsgo_field as field
    maps = field.world()
    rows = field.plan()
    assert field.rowless_caves(maps) == ['cerulean_cave_b1f', 'seafoam_islands_b4f']
    assert not set(field.rowless_caves(maps)) & set(rows) and set(field.rowless_caves(maps)) == set(field.NO_LETSGO_ROW)
    assert not set(field.rowless_caves(maps)) & set(field.sevii_maps(maps)), 'a Kanto cave, not a Sevii one: the Sevii test sets stay as they were'
    for floor, sibling in (('seafoam_islands_b4f', 'seafoam_islands_b3f'), ('cerulean_cave_b1f', 'cerulean_cave_1f')):
        area, model = stand_in.donor(maps[floor])[:2]
        assert any(r['area'] == area and r['model'] == model for r in rows[sibling]), (floor, area, model)
        assert not stand_in.has_sky(maps[floor])


def test_each_layout_of_every_cave_the_rule_makes_has_the_water_make_sevii_checks_and_a_current_is_water():
    # D-1136: make_sevii stops a cave whose second layout has other water cells than its first (SV-10, SV-11). Seafoam B4F's second layout
    # (its currents stopped) has them as still water: 15 of its 322 water cells are currents there, and 173 are in the first layout, tiles that read as floor
    # ('.', behaviours 0x50 to 0x53), which cave_water left out: 149 and 307 cells that differed, and the made cave stopped the import.
    import import_letsgo_field as field
    maps = field.world()
    for m in field.sevii_maps(maps) + field.rowless_caves(maps):
        first, *others = [stand_in.cave_water(lfm) for _, lfm in stand_in.layouts(maps[m])]
        assert all(o == first for o in others), (m, 'other water cells than its first layout')
    fm = maps['seafoam_islands_b4f']
    w = len(fm['tiles'][0])
    currents = {(i % w, i // w) for i, b in enumerate(fm['behaviors']) if b in stand_in.MB_CURRENTS}
    assert len(currents) == 173 and currents - {tuple(x['at']) for x in fm['warps']} <= stand_in.cave_water(fm), 'a current is water in the first layout'
    # none of the 67 Sevii caves has a current cell: the rule leaves them as they were
    assert not [m for m in field.sevii_maps(maps) if any(b in stand_in.MB_CURRENTS for b in maps[m]['behaviors'])]


def test_a_caves_wall_is_the_donors_cliff_never_its_columns_or_ground_and_its_top_is_a_cliff_top():
    # BUG-9880a27e (D-1136): the wall picture was the material with the most steep area of any kind: Victory Road's column block (284 against the
    # best cliff's 51), Cerulean's a ground picture. SV-4 says the donor's largest rock/cliff material, its rock top on the wall's top.
    flat = lambda x, z, y: [((x - .5, y, z - .5), (x + .5, y, z + .5), (x + .5, y, z - .5)), ((x - .5, y, z - .5), (x - .5, y, z + .5), (x + .5, y, z + .5))]
    wall = lambda x, z, h: [((x - .5, 0, z), (x + .5, 0, z), (x + .5, h, z)), ((x - .5, 0, z), (x + .5, h, z), (x - .5, h, z))]
    tris = [('rockfloor', t) for x in range(4) for t in flat(x, 0, 0.0)] + [('cliff01_com_rock', t) for t in flat(5, 5, 1.0)] + [('cliff02_top', t) for t in flat(6, 5, 1.0) + flat(7, 5, 1.0)]
    tris += [('column01_01', t) for x in range(6) for t in wall(x, 3, 4.0)] + [('cliff01_com_rock', t) for x in range(2) for t in wall(x, 8, 1.0)]
    assert stand_in.donor_looks(tris)['wall'] == 'column01_01', 'the outdoor reading is unchanged'
    looks = stand_in.donor_looks(tris, cliffs=True)
    assert looks['wall'] == 'cliff01_com_rock' and looks['wall_height'] == stand_in.CAVE_WALL_MIN and looks['top'] == 'cliff02_top'      # (the donor's cliffs stand 1.0: D-1159 raises them to the lowest)
    try:
        stand_in.donor_looks([t for t in tris if not t[0].startswith('cliff')], cliffs=True)
    except stand_in.SeviiError as e:
        assert 'cliff' in str(e)
    else:
        raise AssertionError('a donor with no cliff material must stop the import')
    # the made faces: the wall runs' tops are their own kind, the sides stay the wall's
    fm = made(['XX.', 'XXX'], 'secondary/cave')
    faces = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=1.0, top='t'), lambda x, z: fm['tiles'][z][x] == 'X')
    plain = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=1.0), lambda x, z: fm['tiles'][z][x] == 'X')
    assert len(faces['top']) == 5 and len(faces['wall']) == len(plain['wall']) - 5 and faces['floor'] == plain['floor'] and 'top' not in plain


def test_a_stand_in_caves_wall_height_is_the_donors_ninetieth_percentile_run_clamped_to_two_to_three_tiles():
    # D-1159: stacked steep faces per cell, the union of their spans: a gap between two faces (a ledge) is not counted
    assert stand_in.cliff_run([(0.0, 1.0), (0.5, 1.5), (3.0, 3.5)]) == 2.0
    assert stand_in.cliff_run([]) == 0.0 and stand_in.cliff_run([(1.0, 1.0)]) == 0.0
    h = stand_in.raised_wall_height
    assert h([0.8] * 10) == 2.0 and h([1.0]) == 2.0, 'low cliffs are raised to 2.0'
    assert h([4.0] * 10) == 3.0, 'tall cliffs stop at 3.0'
    assert h([2.4] * 9 + [9.0]) == 3.0, 'one tall cell lifts the 90th percentile over the clamp'
    assert abs(h([1.0] * 5 + [2.5] * 4 + [2.6]) - 2.5) < 0.1 and h([2.5] * 10) == 2.5, 'inside the clamp the run is the 90th percentile'
    assert abs(h([0.0] + [2.2] * 9 + [8.0]) - 2.2) < 1e-9, 'one outlier either way does not move it'
    try:
        h([])
    except stand_in.SeviiError:
        pass
    else:
        raise AssertionError('no run, no height')
    # a donor whose cell stands 2 high over 5 cells and 2.8 over 5 more: the 90th percentile is 2.8
    wall = lambda x, z, lo, hi: [((x - .5, lo, z), (x + .5, lo, z), (x + .5, hi, z)), ((x - .5, lo, z), (x + .5, hi, z), (x - .5, hi, z))]
    flat = [((0, 0, 0), (0, 0, 1), (1, 0, 0))]
    tris = [('rockfloor', t) for t in flat] + [('cliff01_com_rock', t) for x in range(5) for t in wall(x, 0, 0.0, 2.0)] + [('cliff01_com_rock', t) for x in range(5, 10) for t in wall(x, 0, 0.0, 2.8)]
    assert abs(stand_in.donor_looks(tris, cliffs=True)['wall_height'] - 2.8) < 1e-9
    assert stand_in.donor_looks(tris)['wall_height'] == statistics_median([2.0] * 5 + [2.8] * 5), 'the outdoor reading is the median still'


def test_the_floor_is_the_stand_ins_own_floor_not_a_shared_blend_sheet():
    """donors-own-floor: all 67 made caves wore greenblend01_com, the sheet with the most area."""
    big = [((0, 0, 0), (0, 0, 9), (9, 0, 0)), ((9, 0, 0), (0, 0, 9), (9, 0, 9))]
    small = [((x, 0, 0), (x, 0, .5), (x + .5, 0, 0)) for x in range(40)]
    wall = [((0, 0, 3), (1, 0, 3), (1, 2.0, 3)), ((0, 0, 3), (1, 2.0, 3), (0, 2.0, 3))]
    tris = [('greenblend01_com', t) for t in big] + [('grd007_01_r010d01', t) for t in small] + [('cliff001_01_r010d01', t) for t in wall]
    for looks in (stand_in.donor_looks(tris, cliffs=True, own='r010d01'), stand_in.outdoor_looks(tris, own='r010d01')):
        assert looks['floor'] == 'grd007_01_r010d01'
    assert stand_in.donor_looks(tris, cliffs=True, own='r023d01')['floor'] == 'greenblend01_com', 'no floor of its own: the sheet, as before'


def test_a_built_stone_tileset_gets_straight_block_walls():
    """tanoby-built-stone: the chambers' blocks were leaning cave cliff; FireRed cuts them of stone."""
    import import_letsgo_field as field
    fm = made(['XXXXXX', 'X....X', 'X.XX.X', 'X.XX.X', 'X....X', 'XXXXXX'], 'secondary/tanoby_ruins')
    assert stand_in.built_stone(fm) and not stand_in.built_stone(made(['X.'], 'secondary/navel_rock'))
    looks = stand_in.built_looks(dict(floor='f', wall='cliff01', top='cliff02', wall_height=2.0, band_height=1.0))
    assert looks == dict(floor='f', wall=stand_in.BUILT_STONE[2], wall_height=2.0)
    rock = lambda x, z: fm['tiles'][z][x] == 'X'
    faces, meshes = field.sevii_wall_faces('made_up', fm, lambda x, z: 0.0, looks, rock, None, lambda *a: None, floors=False)
    assert not meshes and not faces.get('wall2') and not faces.get('lip') and faces['wall']
    for q in faces['wall']:
        level = len({round(v[1], 3) for v in q}) == 1
        upright = len({round(v[0], 3) for v in q}) == 1 or len({round(v[2], 3) for v in q}) == 1
        assert level or upright, ('a face leans', q)


def statistics_median(v):
    import statistics
    return statistics.median(v)

if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')


def test_a_sevii_cave_s_ledges_still_drop():
    # D-1352 over world.json: a made cave's ground is the plan's (cave_plan.py): one height a level, so cells of one level never stand apart (the risers
    # BUG-f351f9b6 mended), and every ledge still falls enough for the game to draw its lip.
    import import_letsgo_field as field
    maps = field.world()
    shallow = {}
    for m in field.sevii_maps(maps):
        fm = maps[m]
        res, grid = field.sevii_cave_ground(fm)
        way = {(x, z): d for x, z, d in field.ledge_cells(fm)}
        jumped = lambda c: all(fm['tiles'][c[1] + k * way[c][1]][c[0] + k * way[c][0]] != 'X' for k in (-1, 1))      # rock at an end: nobody jumps it
        low = [c for c, (top, foot) in field.ledge_drops(fm, res, grid).items() if jumped(c) and top - foot < field.LIP_MIN_DROP]
        if low:
            shallow[m] = low
    assert not shallow, shallow


def test_a_sevii_outdoor_map_takes_the_donors_cliff_and_its_top_as_the_caves_do_and_a_donor_without_a_cliff_keeps_the_old_reading():
    # BUG-a30905d0: the outdoor walls were boxes wearing their side picture on their tops too (the largest steep material, the median height);
    # the donor's cliff and its cliff top, at D-1159's height, are what its caves take (BUG-9880a27e). A donor with no cliff stops no map.
    flat = lambda x, z, y: [((x - .5, y, z - .5), (x + .5, y, z + .5), (x + .5, y, z - .5)), ((x - .5, y, z - .5), (x - .5, y, z + .5), (x + .5, y, z + .5))]
    wall = lambda x, z, h: [((x - .5, 0, z), (x + .5, 0, z), (x + .5, h, z)), ((x - .5, 0, z), (x + .5, h, z), (x - .5, h, z))]
    tris = [('rockfloor', t) for x in range(4) for t in flat(x, 0, 0.0)] + [('cliff02_top', t) for t in flat(6, 5, 1.0) + flat(7, 5, 1.0)]
    tris += [('column01_01', t) for x in range(6) for t in wall(x, 3, 4.0)] + [('cliff01_com_rock', t) for x in range(2) for t in wall(x, 8, 1.0)]
    looks = stand_in.outdoor_looks(tris)
    assert looks['wall'] == 'cliff01_com_rock' and looks['top'] == 'cliff02_top' and looks['wall_height'] == stand_in.CAVE_WALL_MIN
    plain = [t for t in tris if not t[0].startswith('cliff')]
    old = stand_in.outdoor_looks(plain)
    assert old == stand_in.donor_looks(plain) and old['wall'] == 'column01_01' and 'top' not in old


def _hillside(mat, x0, y0, height, cells=3):
    """A donor's terrace band: a straight steep face `height` high over `cells` cells."""
    return [(mat, t) for x in range(x0, x0 + cells) for t in ((( x - .5, y0, 0), (x + .5, y0, 0), (x + .5, y0 + height, 0)), ((x - .5, y0, 0), (x + .5, y0 + height, 0), (x - .5, y0 + height, 0)))]


def test_a_terraced_walls_faces_meet_edge_to_edge_at_every_corner():
    # icefall-fall-panels (BUG-323b9b2b): each side's band stood out its own way, so at a corner the two faces left a slot and the wall read as separate
    # panels. Round a closed block of wall cells every band's edges are shared by two faces, at outer and at inner corners.
    rows = ['......', '..XX..', '..X...', '......']
    looks = dict(wall_height=2.0, band_height=0.5)
    wall = lambda x, z: rows[z][x] == 'X'
    faces = stand_in.terraced_faces(dict(tiles=rows), lambda x, z: 0.0, looks, wall)
    edges = {}
    for q in faces['wall'] + faces['wall2'] + faces['lip']:
        foot = round(min(p[1] for p in q), 3)
        for p in q:
            if round(p[1], 3) == foot:
                key = (round(p[0], 4), round(p[2], 4), foot)
                edges[key] = edges.get(key, 0) + 1
    assert edges and set(edges.values()) == {2}, sorted(k for k, v in edges.items() if v != 2)


def test_a_terraced_cave_keeps_the_faces_of_its_shafts_pits_and_wall_steps():
    # made-cave-walls-133 (BUG-c14f470a): the terraces threw the whole 'wall' list away, and with it a ladder shaft's sides and the face between a high wall and a
    # low one; a fall warp never had sides at all. What lies under the floor showed through each.
    rows = ['XXXX', 'XXXX', '....', '....']
    fm = made(rows, 'secondary/cave')
    ground = lambda x, z: 1.0 if x >= 1.5 else 0.0          # the two right columns stand a tile higher
    looks = dict(wall_height=2.0, band_height=0.5)
    wall = lambda x, z: z < 2
    faces = stand_in.terraced_faces(fm, ground, looks, wall, holes={(1, 3)}, shafts={(3, 3)})
    low = lambda q: min(p[1] for p in q)
    for cx in (1, 3):
        under = [q for q in faces['wall'] if low(q) < ground(cx, 3) - 0.5 and all(abs(p[0] - cx) <= .5 and abs(p[2] - 3) <= .5 for p in q)]
        assert len(under) == (4 if cx == 3 else 5), (cx, under)             # four sides; a pit's bottom is a wall face, a shaft's a floor one
    step = [q for q in faces['wall'] if all(abs(p[0] - 1.5) < 1e-6 for p in q) and all(p[2] < 1.5 + 1e-6 for p in q)]
    assert len(step) == 2 and {(low(q), max(p[1] for p in q)) for q in step} == {(2.0, 3.0)}, step


def test_a_donors_terraced_hillside_gives_the_walls_bands_ledges_and_a_rim_not_one_tall_quad():
    # BUG-a30905d0 (the owner: "boxes, not cliffs"): the donor's cliff pieces are terraces of about a tile in two cliff pictures with a soil band
    # between; a Sevii wall stands the same: bands in turn, a ledge between two, a rim on the top, and no face taller than a band.
    flat = lambda x, z, y: [((x - .5, y, z - .5), (x + .5, y, z + .5), (x + .5, y, z - .5)), ((x - .5, y, z - .5), (x - .5, y, z + .5), (x + .5, y, z + .5))]
    tris = [('rockfloor', t) for x in range(4) for t in flat(x, 0, 0.0)] + [('cliff02_top', t) for t in flat(6, 5, 1.0)]
    tris += _hillside('cliff01_area02', 0, 0, 1.9, 6) + _hillside('cliff02_area02', 0, 0, 0.9, 3) + _hillside('cliff02_area02', 0, 1.0, 0.9, 3)
    tris += [('cliff03_area02_soil09_area02', t) for t in flat(9, 9, 0.5)]
    looks = stand_in.outdoor_looks(tris)
    assert looks['wall'] == 'cliff01_area02' and looks['wall2'] == 'cliff02_area02' and looks['ledge'] == 'cliff03_area02_soil09_area02'
    assert stand_in.TERRACE_BAND_MIN <= looks['band_height'] <= stand_in.TERRACE_BAND_MAX
    fm = dict(tiles=['.....', '.XXX.', '.....'])
    faces = stand_in.terraced_faces(fm, lambda x, z: 0.0, looks, lambda x, z: fm['tiles'][z][x] == 'X')
    n = max(2, round(looks['wall_height'] / looks['band_height']))
    assert n >= 2 and len(faces['wall2']) and len(faces['ledge']) and len(faces['lip'])
    for kind in ('wall', 'wall2', 'lip'):
        for q in faces[kind]:
            ys = [p[1] for p in q]
            assert max(ys) - min(ys) <= looks['wall_height'] / n + 1e-9, (kind, ys)      # no face is taller than a band
    assert all(q[0][1] == q[1][1] == q[2][1] == q[3][1] for q in faces['ledge']), 'a ledge lies flat'
    assert all(stand_in._normal_y(tuple(q[:3])) > stand_in.FLOOR_NORMAL for q in faces['ledge']), 'a ledge faces up'
    # the bands step out going down: the lowest band of a side stands further out than the top band
    side = [q for q in faces['wall'] + faces['wall2'] if all(abs(p[2] - 0.5) < 3 for p in q) and q[0][2] == q[1][2] and q[0][2] > 1.0]
    z_of = {round(min(p[1] for p in q), 3): q[0][2] for q in side}
    lowest, highest = min(z_of), max(z_of)
    assert z_of[lowest] > z_of[highest], 'the foot stands out of the top'
    assert len({round(q[0][2], 3) for q in side}) > 1
    # a donor with one cliff picture keeps the single face
    one = stand_in.outdoor_looks(tris[:len(tris) - len(_hillside('cliff02_area02', 0, 0, 0.9, 3)) * 2 - 2])
    assert 'band_height' not in one or one.get('wall2') != one['wall']
    assert stand_in.terraced_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), lambda x, z: fm['tiles'][z][x] == 'X')['wall'] == stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), lambda x, z: fm['tiles'][z][x] == 'X')['wall']


def test_a_cliff_with_a_side_picture_set_reads_the_side_set_upright_and_other_faces_read_the_first_set():
    # BUG-a30905d0: a cliff material marked side_uv 1 and carrying TEXCOORD_1 is read by that set, v turned upright (1 - v1); every other face keeps TEXCOORD_0
    import json
    import struct
    import tempfile
    pos = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
    uv0 = [(0.1, 0.2), (0.3, 0.4), (0.5, 0.6)]
    uv1 = [(0.0, 0.0), (1.0, 0.25), (0.5, 1.0)]
    f = lambda rows: b''.join(struct.pack('<%df' % len(t), *t) for t in rows)
    blob = b''
    views, accs = [], []
    for rows, typ in ((pos, 'VEC3'), (uv0, 'VEC2'), (uv1, 'VEC2')):
        data = f(rows)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        accs.append(dict(bufferView=len(views) - 1, componentType=5126, count=3, type=typ))
        blob += data
    prims = [dict(attributes=dict(POSITION=0, TEXCOORD_0=1, TEXCOORD_1=2), material=0), dict(attributes=dict(POSITION=0, TEXCOORD_0=1, TEXCOORD_1=2), material=1),
             dict(attributes=dict(POSITION=0, TEXCOORD_0=1), material=2)]
    mats = [dict(name='a|cliff02_area02', extras=dict(lg=dict(side_uv=1))), dict(name='b|grass01_com', extras=dict(lg=dict(side_uv=1))),
            dict(name='c|cliff02_area02', extras=dict(lg=dict(side_uv=0)))]
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name='n')], meshes=[dict(primitives=prims)], materials=mats,
             accessors=accs, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    js = json.dumps(j).encode()
    js += b' ' * (-len(js) % 4)
    blob += b'\0' * (-len(blob) % 4)
    path = os.path.join(tempfile.mkdtemp(), 'side.glb')
    open(path, 'wb').write(b'glTF' + struct.pack('<II', 2, 12 + 8 + len(js) + 8 + len(blob)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(blob), b'BIN\0') + blob)
    near = lambda a, b: all(abs(p - q) < 1e-6 for s, t in zip(a, b) for p, q in zip(s, t))
    got = {full: uv for full, _, uv, _ in stand_in.glb_faces(path, detail=True)}
    assert near(got['a|cliff02_area02'], [(0.0, 1.0), (1.0, 0.75), (0.5, 0.0)])
    assert near(got['b|grass01_com'], uv0) and near(got['c|cliff02_area02'], uv0)
    assert near([uv for _, _, uv in stand_in.glb_faces(path)][0], uv0)      # the plain read is unchanged


def test_two_walls_of_different_height_have_a_face_between_them():
    """icefall-dunsparce: a terrace step is two wall cells side by side whose tops differ (the ground under them rises); the face between them, from
    the lower top to the higher, was never made (a side was made only against a cell that is no wall), so the step stood open and black under its top
    (Icefall Cave 1F). Hand-made row: floor, wall (ground 0), wall (ground 1), floor."""
    fm = made(['.XX.'], 'secondary/cave')
    is_wall = lambda x, z: fm['tiles'][z][x] == 'X'
    ground = lambda x, z: 1.0 if x > 1.5 else 0.0
    faces = stand_in.made_faces(fm, ground, dict(wall_height=2.0), is_wall)
    # the cells' tops: wall (1, 0) at 0 + 2, wall (2, 0) at 1 + 2; the face lies on their shared edge x = 1.5 between y 2 and 3
    between = [q for q in faces['wall'] if all(abs(p[0] - 1.5) < 1e-6 for p in q)]
    assert between, 'no face on the edge between the two walls'
    ys = sorted({round(p[1], 6) for q in between for p in q})
    assert ys == [2.0, 3.0], ys
    # two walls of one height need none
    flat = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), is_wall)
    assert not [q for q in flat['wall'] if all(abs(p[0] - 1.5) < 1e-6 for p in q)]


def test_a_ladder_stands_against_the_holes_far_edge_in_an_open_shaft():
    """sevii-cave-slabs: Let's Go's offset of its ladder from the warp's cell (read from Diglett's Cave's rooms: (-0.30, -0.185)), kept inside the cell's width
    and with the piece's near face not past the cell's middle, where RED arrives; the ladder's cell has no floor and four walls and a bottom."""
    dx, dz = stand_in.ladder_stand()
    w, d = stand_in.LADDER_SIZE
    assert -0.5 - 1e-9 <= dx - w / 2 and dx + w / 2 <= 0.5 + 1e-9, dx
    assert dz + d / 2 <= 1e-9 and dz < -0.2, dz
    fm = made(['...', '.l.', '...'], 'secondary/cave')
    faces = stand_in.made_faces(fm, lambda x, z: 0.0, dict(wall_height=2.0), lambda x, z: False, (), (), shafts={(1, 1)})
    floors = [q for q in faces['floor'] if all(abs(p[0] - 1) <= .5 and abs(p[2] - 1) <= .5 for p in q)]
    assert [round(q[0][1], 6) for q in floors] == [-stand_in.SHAFT_DEPTH], floors        # no floor on the cell, only its bottom
    sides = [q for q in faces['wall'] if all(p[1] <= 1e-9 for p in q) or (min(p[1] for p in q) < 0)]
    assert len(sides) == 4, sides
    assert all(min(p[1] for p in q) == -stand_in.SHAFT_DEPTH and max(p[1] for p in q) == 0.0 for q in sides)


def test_a_class_never_wears_a_picture_the_donor_shows_on_more_steep_area_than_flat():
    up = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    big = ((0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (0.0, 0.0, 3.0))
    side = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))
    names = ['grass01_com', 'cliff02_area02', 'rock01_com', 'soil01_com', 'sand01_com', 'cliff02_area02_grass01_com']
    shown = {'cliff02_area02_grass01_com': 'grass01_com', 'cliff02_area02': 'cliff02_area02', 'rock01_com': 'rock01_com', 'grass01_com': 'grass01_com', 'soil01_com': 'soil01_com', 'sand01_com': 'sand01_com'}
    of = stand_in.shown_picture_of(shown, names)
    # a cliff's top that wears grass counts for grass (not for the cliff picture its name begins with); the cliff's side is steep
    small = ((0.0, 0.0, 0.0), (0.5, 0.0, 0.0), (0.0, 0.0, 0.5))
    faces = [('cliff02_area02_grass01_com', big), ('cliff02_area02', up), ('cliff02_area02', side), ('cliff02_area02', side), ('cliff02_area02', side), ('rock01_com', small), ('grass01_com', up), ('soil01_com', up), ('sand01_com', up)]
    got = stand_in.class_pictures(faces, of, 'm')
    assert got['rock'][0] == 'rock01_com'
    # with no flat rock face on the donor the rock's picture is still the named one: no side picture is laid flat
    assert stand_in.class_pictures([f for f in faces if f[0] != 'rock01_com'], of, 'm')['rock'] == ('rock01_com', None)
    assert stand_in.CLASS_DONORS['rock'] == ('area02', 'town001_00') and stand_in.CLASS_DONORS['sand'] == ('area02', 'road020_00')
    assert stand_in.CLASS_DONORS['path'] == ('area02', 'road022_00'), 'the islands\' paths wear a Kanto route\'s light soil'


def test_a_ground_picture_a_donors_cliffs_wear_on_their_sides_is_still_the_islands_ground():
    # Cinnabar's grass01_com is shown on more steep area (its cliffs' grassy sides) than flat on the made files: the flat-only rule judges cliff and rock pictures only, so grass
    # is not refused (and no island stops on its grass).
    up = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    side = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 3.0, 0.0))
    names = ['grass01_com', 'soil01_com', 'sand01_com', 'rock01_com']
    of = stand_in.shown_picture_of({}, names)
    faces = [('grass01_com', up), ('grass01_com', side), ('grass01_com', side), ('soil01_com', up), ('sand01_com', up), ('rock01_com', up)]
    got = stand_in.class_pictures(faces, of, 'm')
    assert got['grass'][0] == 'grass01_com' and got['rock'][0] == 'rock01_com'


def test_the_forest_donors_floor_counts_for_the_grass_picture_it_shows_not_for_the_blend_it_is_named_after():
    # Card sevii-forest-import-stops: the forest model's floor is greenblend01_com|grass01_com (and |soil01_com): it SHOWS grass01_com. greenblend01_com is
    # the blend's grey map, so a pattern naming it takes no picture and the import stopped. (This test said the grass class takes greenblend01_com, from a
    # count by material name; on the real donor the step could not run. test_sevii_forest_step.py runs it.) The islands' table reads the forest donor.
    up = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    side = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))
    names = ['grass01_com', 'grass06_com', 'greenblend01_com', 'soil01_com', 'cliff01_com']
    of = stand_in.shown_picture_of({'greenblend01_com': 'soil01_com_soil', 'cliff01_com': 'grass01_com'}, names)
    faces = [('greenblend01_com', up), ('greenblend01_com', up), ('grass06_com', side), ('cliff01_com', up), ('cliff01_com', side)]
    got = stand_in.class_pictures(faces, of, 'pattern_bush', ['grass'])
    assert got['grass'][0] == 'grass01_com', got
    assert stand_in.donor({'id': 'berry_forest', 'tilesets': ['primary/general', 'secondary/berry_forest']})[0] == 'forest'
    assert stand_in.SEAS['berry_forest'] == ('area02', 'sea_00'), "the forest's area holds no sea"


def test_berry_forest_and_pattern_bush_are_made_by_the_island_rule_after_the_islands_and_viridian_forest_is_not():
    import import_letsgo_field as field
    maps = field.world()
    isles = field.sevii_islands(maps)
    assert 'berry_forest' in isles and 'pattern_bush' in isles, isles
    assert 'viridian_forest' not in isles, 'Viridian Forest has its own row'
    last_island = max(i for i, m in enumerate(isles) if stand_in.secondary(maps[m]) in stand_in.ISLAND_TILESETS[:3])
    assert min(isles.index('berry_forest'), isles.index('pattern_bush')) > last_island, 'the forests come after the three island groups (SV-C)'
    for secondary in ('secondary/berry_forest', 'secondary/viridian_forest'):
        assert secondary in stand_in.YELLOW_GROUND, secondary


def test_the_setup_row_names_berry_forest_and_pattern_bush():
    import json
    row = json.load(open(os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'berry-forest-and-pattern-bush-are-made-from-lets-gos-forest-floor.json'), encoding='utf-8'))
    assert row['at'] == '1.3.2' and row['areas'] == ['berry_forest', 'pattern_bush']


def test_a_ledge_on_a_made_floor_is_a_step_with_a_face_not_a_slope():
    """BUG-fe5e733b (Berry Forest (44, 37)): the made floor spread a ledge's drop over two cells, so the game's grass lip stood in the air over it as a
    green bar. The floor is flat on each side of the ledge's line and a face stands on the line."""
    fm = made(['...', 'LLL', '...'], 'secondary/cave')
    fm['behaviors'] = [0] * 3 + [0x3b] * 3 + [0] * 3
    ground = lambda x, z: min(0.5, max(0.0, 2 * (1.75 - z)))      # the walk grid: 0.5 to z 1.5, down to 0 at 1.75
    faces = stand_in.made_faces(fm, ground, dict(wall_height=2.0), lambda x, z: False)
    for q in faces['floor']:
        row = round(sum(p[2] for p in q) / 4)
        assert {p[1] for p in q} == ({0.5} if row < 2 else {0.0}) or row == 0, (row, q)
    line = [q for q in faces['wall'] if all(abs(p[2] - 1.5) < 1e-6 for p in q)]
    assert len(line) == 3 and all(sorted({p[1] for p in q}) == [0.0, 0.5] for q in line), line
