"""cave-floor-marks: the braille plates, the floor patches and the grey dents FireRed draws in the made caves."""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import cave_marks      # noqa: E402
import cave_plan       # noqa: E402
import stand_in        # noqa: E402

PLATE = 704
BRAILLE = dict(at=[3, 3], script='Made_EventScript_BrailleUp', facing='north')


def made(secondary='secondary/navel_rock', rows=('XXXXXXXXXX',) + ('X........X',) * 7 + ('XXXXXXXXXX',), tiles=(), signs=(), mid='made_cave',
         section='MAPSEC_NAVEL_ROCK'):
    """A made-up cave map: `rows` of the walked (.) and blocked (X) cells, plain floor metatile 641, `tiles` ((x, z), metatile) over it."""
    w, h = len(rows[0]), len(rows)
    rows = [list(r) for r in rows]
    cells = [641 if ch == '.' else 630 for r in rows for ch in r]
    for (x, z), metatile in tiles:
        cells[z * w + x] = metatile
    return dict(id=mid, tilesets=['primary/general', secondary], tiles=[''.join(r) for r in rows], cells=cells, behaviors=[8] * (w * h), terrains=[0] * (w * h),
                signs=list(signs), warps=[], connections=[], map_type='MAP_TYPE_UNDERGROUND', region_section=section)


def plated(rows, x, z):
    rows = [list(r) for r in rows]
    rows[z][x] = 'X'
    return [''.join(r) for r in rows]


OPEN = ('XXXXXXXXXX',) + ('X........X',) * 7 + ('XXXXXXXXXX',)


def test_a_braille_sign_s_cell_is_floor_with_a_plate_and_no_wall():
    for lone in (False, True):
        fm = dict(made(rows=plated(OPEN, 3, 3), tiles=[((3, 3), PLATE)], signs=[BRAILLE]), lone_rocks=lone)
        assert stand_in.made_rock(fm, 3, 3) == 'plate'
        assert not stand_in.made_wall(fm, {}, set(), 3, 3)
        assert cave_plan.kinds(fm)[(3, 3)] == 'floor'
    # a plate against a wall, in a row of plates, is a plate too
    fm = made(signs=[dict(at=[3, 0], script='Made_EventScript_BrailleMessage', facing='north')])
    assert stand_in.made_rock(fm, 3, 0) == 'plate'
    # any other sign leaves its cell as it was
    fm = made(rows=plated(OPEN, 3, 3), signs=[dict(at=[3, 3], script='Made_EventScript_Sign', facing='north')])
    assert stand_in.made_rock(fm, 3, 3) is None and stand_in.made_wall(fm, {}, set(), 3, 3)


RING = [((3, 2), 755), ((4, 2), 756), ((5, 2), 757), ((3, 3), 763), ((5, 3), 765), ((3, 4), 771), ((4, 4), 772), ((5, 4), 773)]


def test_a_patch_laid_on_a_floor_is_a_patch_and_a_floor_of_those_tiles_is_not():
    for secondary in ('secondary/navel_rock', 'secondary/mt_ember', 'secondary/cave'):
        fm = made(secondary, tiles=RING)
        assert all(stand_in.floor_patch(fm, *c) for c, _ in RING), secondary
        assert not stand_in.floor_patch(fm, 1, 1)
    whole = [((x, z), 764) for x in range(1, 9) for z in range(1, 6)]     # 40 of the 56 walked cells
    fm = made('secondary/mt_ember', tiles=whole)
    assert not any(stand_in.floor_patch(fm, *c) for c, _ in whole)
    # Kanto's caves of these numbers keep their floors
    fm = made('secondary/cave', tiles=RING, section='MAPSEC_MT_MOON')
    assert not any(stand_in.floor_patch(fm, *c) for c, _ in RING)
    # the same numbers in another tile set are its plain floor
    fm = made('secondary/seafoam_islands', tiles=RING)
    assert not any(stand_in.floor_patch(fm, *c) for c, _ in RING)


DENTED = [((3, 3), 725), ((4, 3), 726), ((3, 4), 733), ((4, 4), 734)]


def test_the_dented_floor_has_three_dents_over_its_four_cells_facing_up():
    fm = made(tiles=DENTED)
    faces, _ = cave_plan.faces(fm, cave_plan.plan(fm), made=True)
    got = faces['floor_dent']
    assert faces['floor_dent_rim'] and len(got) == 3 * cave_marks.DENT_SIDES // 2
    floor_top = max(p[1] for q in faces['floor'] for p in q)
    for q in got:
        for x, y, z in q:
            assert 2.5 - 0.01 <= x <= 4.5 + 0.01 and 2.5 - 0.01 <= z <= 4.5 + 0.01, (x, z)
            assert floor_top < y < floor_top + 0.02
        (ax, _, az), (bx, _, bz), (cx, _, cz) = q[0], q[1], q[2]
        assert (bz - az) * (cx - ax) - (bx - ax) * (cz - az) < 0      # wound as the floor's quads are
    assert 'floor_dent' not in cave_plan.faces(made(), cave_plan.plan(made()), made=True)[0]
    other = made('secondary/seafoam_islands', tiles=DENTED)
    assert 'floor_dent' not in cave_plan.faces(other, cave_plan.plan(other), made=True)[0]


def test_the_floor_file_is_written_with_its_patch_and_dents(tmp_path):
    from PIL import Image
    png = str(tmp_path / 'floor.png')
    Image.new('RGB', (4, 4), (200, 200, 200)).save(png)
    fm = made(tiles=DENTED + [((x + 3, z), m) for (x, z), m in RING])
    _, _, path = cave_plan.lay(str(tmp_path), 'made_cave', fm, cave_plan.plan(fm), dict(floor=(png, 1.0), cliff=(png, 1.0)), made=True)
    import glb_merge
    names = [m['name'] for m in glb_merge.read(path)[0]['meshes']]
    assert {'floor', 'floor_patch', 'floor_dent', 'floor_dent_rim'} <= set(names), names
    mean = lambda name: sum(Image.open(str(tmp_path / name)).convert('RGB').getpixel((0, 0))) / 3
    assert mean('made_cave_floor_dent_rim.png') < mean('made_cave_floor_dent.png') < 200


def test_a_plate_is_a_low_tablet_facing_south_with_its_dots(tmp_path):
    path = str(tmp_path / 'plate.glb')
    cave_marks.plate_piece(path)
    import glb_merge
    j, _ = glb_merge.read(path)
    boxes = {}
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            a = j['accessors'][prim['attributes']['POSITION']]
            name = j['materials'][prim['material']]['name']
            lo, hi = boxes.get(name, (a['min'], a['max']))
            boxes[name] = ([min(p) for p in zip(lo, a['min'])], [max(p) for p in zip(hi, a['max'])])
    frame, dots = boxes['plate_frame'], boxes['plate_dots']
    assert frame[0][1] == 0 and 0.5 < frame[1][1] < 0.9 and frame[1][0] - frame[0][0] > 0.9
    assert dots[1][2] > frame[1][2]       # the dots stand out of the face, to the south
