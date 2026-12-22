"""BANK-RING (design/BANK-RING-1221.md, section 4): the bank round a pond inside a map. Made-up ponds, no model, no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_bank_ring.py"""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402


def soil(folder):
    p = os.path.join(folder, 'soil.glb')
    hr.write_walk(p, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
    return p


# 6. Picture: a source whose walls run 0.5 along and 0.5 up gives a face with v rising 0.5 per tile of height and u running on across two faces in a row;
# a source with flat ground only keeps today's top-down face.
def test_6_the_picture_runs_on_by_length_and_rises_with_height_at_the_models_own_scale():
    folder = tempfile.mkdtemp()
    src = soil(folder)
    wall = os.path.join(folder, 'wall.glb')
    faces = [((6.0, 16.0), (7.0, 16.0), 0.0, 0.0, -0.8, (0, 1)), ((7.0, 16.0), (8.0, 16.0), 0.0, 0.0, -0.8, (0, 1))]
    wet_rules.write_bank(wall, faces, src, 'soil05_com', rate=(0.5, 0.5))
    assert wet_rules.side_rate(wall, 'soil05_com') == (0.5, 0.5)
    rows = hr.triangles_uv(wall)
    for _, tri, uv in rows:
        for (x, y, z), (u, v) in zip(tri, uv):
            assert abs(u - 0.5 * x) < 1e-5 and abs(v - 0.5 * y) < 1e-5, ((x, y, z), (u, v))     # u runs on from face to face along x
    top = {round(v, 3) for _, tri, uv in rows for (x, y, z), (u, v) in zip(tri, uv) if round(y, 3) == 0.0}
    foot = {round(v, 3) for _, tri, uv in rows for (x, y, z), (u, v) in zip(tri, uv) if round(y, 3) == -0.8}
    assert top == {0.0} and foot == {-0.4}, 'v rises 0.5 per tile of height'


def test_6_flat_ground_only_gives_today_top_down_face_byte_for_byte():
    folder = tempfile.mkdtemp()
    src = soil(folder)
    assert wet_rules.side_rate(src, 'soil05_com') is None, 'no steep face at all'
    a, b = os.path.join(folder, 'a.glb'), os.path.join(folder, 'b.glb')
    face = [((6.5, 16.0), (6.5, 17.0), 0.0, 0.1, -0.8, (1, 0))]
    wet_rules.write_bank(a, face, src, 'soil05_com')
    wet_rules.write_bank(b, face, src, 'soil05_com', rate=wet_rules.side_rate(src, 'soil05_com'))
    assert open(a, 'rb').read() == open(b, 'rb').read()
    # a steep face whose picture does not change with height (0.0 up) is top-down as well
    flat_wall = os.path.join(folder, 'w.glb')
    wet_rules.write_bank(flat_wall, face, src, 'soil05_com')           # top-down: v = -z / 3, no height in it
    assert wet_rules.side_rate(flat_wall, 'soil05_com') is None


def test_6_the_bank_step_hands_the_rate_to_the_writer():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'wet_rules.py'), encoding='utf-8').read()
    assert 'side_rate(*pick)' in src


# ---- K2: the whole ring ----------------------------------------------------------------------------------------------------------------------------
LEVEL = -0.5


def ring(tiles, side_tris=(), water=None, ground=0.28, ponds=None):
    """bank_faces of a made-up map: every 'W' cell a pond cell at LEVEL, the land's ground `ground` everywhere, the own sides `side_tris` ((material, triangle))."""
    levels = {(x, z): LEVEL for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    index = wet_rules.own_side_index(list(side_tris))
    return wet_rules.bank_faces(tiles, levels, lambda x, z: [ground], lambda ends, d: wet_rules.own_side_foot(index, ends, d),
                                ponds=frozenset(levels if ponds is None else ponds), closes=lambda ends, d, lv: wet_rules.own_side_closes(index, ends, d, lv))


def wall_x(x, z0, z1, foot, top):
    """A steep piece standing at world x from z0 to z1, foot to top."""
    return [('cliff01_com', ((x, foot, z0), (x, foot, z1), (x, top, z1))), ('cliff01_com', ((x, foot, z0), (x, top, z1), (x, top, z0)))]


def corner_counts(faces):
    c = {}
    for a, b, *_ in faces:
        for e in (a, b):
            k = (round(e[0], 3), round(e[1], 3))
            c[k] = c.get(k, 0) + 1
    return c


def test_1_a_1x1_pond_whose_wall_stands_inside_the_cell_at_the_water_has_four_faces():
    tiles = ['...', '.W.', '...']
    # the west wall, 0.08 inside the water cell (x 0.58), its top at the water: it shuts nothing over the water
    faces = ring(tiles, wall_x(0.58, 0.5, 1.5, -0.8, LEVEL))
    assert sorted(f[5] for f in faces) == [(-1, 0), (0, -1), (0, 1), (1, 0)], faces
    assert sorted(corner_counts(faces).values()) == [2, 2, 2, 2], 'each corner line holds two face ends'


def test_2_a_side_over_part_of_an_edge_gets_a_face_over_all_of_it_and_a_whole_side_none_with_returns_behind_it():
    tiles = ['....', '.WW.', '.WW.', '.WW.', '....']
    # 2x3 pond (x 1..2, z 1..3); the west edge x 0.5: a piece over 0.41 of the first cell's edge and 0.62 of the next, foot under, top over the water
    part = wall_x(0.45, 0.6, 1.01, -0.8, 0.28) + wall_x(0.45, 1.8, 2.42, -0.8, 0.28)
    faces = ring(tiles, part)
    west = [f for f in faces if f[5] == (-1, 0)]
    assert len(west) == 3 and {round(f[0][1], 2) for f in west} | {round(f[1][1], 2) for f in west} == {0.5, 1.5, 2.5, 3.5}, 'a face on every cell of the edge'
    assert all(max(f[2], f[3]) == 0.28 for f in west), 'from the land top'
    # the east edge x 2.5: a side over all four points of both edges, foot under the water, top over it, 0.0 behind the line: no face there
    whole = wall_x(2.55, 0.5, 3.5, -0.8, 0.28)
    faces = ring(tiles, whole)
    assert not [f for f in faces if f[5] == (1, 0)]
    # the same side standing 0.3 back: no face on the edge, one return face at each neighbour's end, into the land to the side
    back = ring(tiles, wall_x(2.8, 0.5, 3.5, -0.8, 0.28))
    assert not [f for f in back if f[5] == (1, 0)]
    ret = [f for f in back if abs(f[0][1] - f[1][1]) < 1e-9 and abs(abs(f[0][0] - f[1][0]) - 0.3) < 1e-6 and f[0][0] >= 2.5 - 1e-6]
    assert len(ret) == 2, ret      # the north face ends at the edge's north end and the south face at its south end: one return into the land each


def test_3_an_L_pond_is_closed_at_every_corner():
    tiles = ['.....', '.W...', '.WWW.', '.....']
    faces = ring(tiles)
    counts = corner_counts(faces)
    # every point where the ring turns has two face ends (an outer corner: two faces meet; an inner corner: two faces meet on the same line)
    assert all(n % 2 == 0 for n in counts.values()), counts
    ends = [(a, b) for a, b, *_ in faces]
    total = sum(abs(a[0] - b[0]) + abs(a[1] - b[1]) for a, b in ends)
    assert abs(total - 10.0) < 1e-9, 'the ring is 10 cell edges long: no overlap, no gap'


def test_4_at_the_map_border_no_face_and_the_faces_end_at_it():
    tiles = ['W..', 'W..']
    faces = ring(tiles)
    assert sorted(f[5] for f in faces) == [(1, 0), (1, 0)], faces
    assert all(f[0][0] == 0.5 and f[1][0] == 0.5 for f in faces)


# ---- K3: one material per pond ----------------------------------------------------------------------------------------------------------------------
def wall_file(folder, name, material, x, z, top=0.3, foot=-0.9):
    """A source file holding one steep face of `material` (a copy of a flat made one) standing at (x, z) over 1 cell, foot to top."""
    flat = os.path.join(folder, name + '_flat.glb')
    hr.write_walk(flat, [((0, 0), material)], {}, [], [[0.0] * 8], 1)
    p = os.path.join(folder, name + '.glb')
    wet_rules.write_bank(p, [((x, z - 0.5), (x, z + 0.5), top, top, foot, (1, 0))], flat, material)
    return p


def test_7_a_pond_ringed_by_a_fence_takes_the_cliff_three_cells_off_not_the_fence():
    folder = tempfile.mkdtemp()
    fence = wall_file(folder, 'fence', 'roadfence01_com', 5.5, 5.0)      # on the pond's ring
    cliff = wall_file(folder, 'cliff', 'cliff01_com', 8.5, 5.0)          # 3 cells off
    pond = [(5, 5)]
    near = wet_rules.bank_material([fence, cliff], -0.5, near=pond)
    assert near is None, 'nothing of a bank within 1.5 cells that is no prop'
    pick = wet_rules.bank_material([fence, cliff], -0.5, no_props=True)
    assert pick[1].startswith('cliff01_com'), pick
    assert wet_rules.bank_material([fence, cliff], -0.5)[1].startswith(('roadfence', 'cliff')), 'today: the commonest, a fence may win'


def test_7_two_ponds_with_two_banks_take_one_each_and_a_map_with_a_fence_only_keeps_its_faces():
    folder = tempfile.mkdtemp()
    a = wall_file(folder, 'a', 'cliff01_com', 5.5, 5.0)
    b = wall_file(folder, 'b', 'soil05_com', 15.5, 5.0)
    assert wet_rules.bank_material([a, b], -0.5, near=[(5, 5)])[1] == 'cliff01_com'
    assert wet_rules.bank_material([a, b], -0.5, near=[(15, 5)])[1] == 'soil05_com'
    only = wall_file(folder, 'f', 'roadfence01_com', 5.5, 5.0)
    assert wet_rules.bank_material([only], -0.5, near=[(5, 5)]) is None and wet_rules.bank_material([only], -0.5, no_props=True) is None
    assert wet_rules.bank_material([only], -0.5) is not None, 'the map keeps today\'s pick (its faces)'


def test_8_the_sea_keeps_the_old_rule_and_the_ponds_rule_asks_only_ponds():
    tiles = ['....', '.W..', '....']
    index = wet_rules.own_side_index(wall_x(0.58, 0.5, 1.5, -0.8, LEVEL))
    sea = wet_rules.bank_faces(tiles, {(1, 1): LEVEL}, lambda x, z: [0.28], lambda e, d: wet_rules.own_side_foot(index, e, d),
                               ponds=frozenset(), closes=lambda e, d, lv: wet_rules.own_side_closes(index, e, d, lv))
    assert sorted(f[5] for f in sea) == [(0, -1), (0, 1), (1, 0)], 'a sea shore (no pond): the part-covering side closes its edge as today'


# ---- K4: foam on every edge the model's own foam does not serve --------------------------------------------------------------------------------------
def foam_row(x, z, box=None, width=0.25):
    """A foam_triangles row: (x, z, low y, high y, width, material, file, box)."""
    return (x, z, -0.45, -0.3, width, 'foam01', 'src.glb', box or (x - 0.1, x + 0.1, z - 0.1, z + 0.1))


def band_area(strips):
    """Area of strips ((x0, z0, x1, z1, depth, ..., (ox, oz)): rectangles) and the area of their union (grid of 0.01)."""
    cells, total = set(), 0.0
    for x0, z0, x1, z1, depth, *_, (ox, oz) in strips:
        ax0, ax1 = sorted((x0, x1 + ox * depth))
        az0, az1 = sorted((z0, z1 + oz * depth))
        total += (ax1 - ax0) * (az1 - az0)
        for i in range(int(round(ax0 * 100)), int(round(ax1 * 100))):
            for k in range(int(round(az0 * 100)), int(round(az1 * 100))):
                cells.add((i, k))
    return total, len(cells) / 10000.0


def test_3_the_strips_of_an_L_pond_do_not_overlap_and_leave_no_bare_square():
    tiles = ['.....', '.W...', '.WWW.', '.....']
    ponds = {(1, 1), (1, 2), (2, 2), (3, 2)}
    strips = wet_rules.shore_strips(tiles, [foam_row(1.0, 1.0, (0.0, 4.0, 0.0, 3.0))] if False else [foam_row(9.0, 9.0, (8.9, 9.1, 8.9, 9.1)) for _ in range(1)], [], ponds)
    assert strips == [], 'foam 8 cells away is no foam of this pond'
    # a foam row of a small box near the pond, not on any edge (so no edge is served)
    near = foam_row(2.0, 0.0, (1.9, 2.1, -0.1, 0.1))
    strips = wet_rules.shore_strips(tiles, [near], [near], ponds)
    total, union = band_area(strips)
    depth = strips[0][4]
    assert abs(total - union) < 1e-6, 'no overlap'
    assert abs(union - depth * (10 - 4 * depth)) < 1e-6, ('the band of the ring, corners closed: depth x (ring length - 4 depth)', union, depth)


def test_5_an_edge_served_by_the_models_own_foam_keeps_it_and_the_other_edges_lose_theirs():
    tiles = ['...', '.W.', '...']
    ponds = {(1, 1)}
    # the model's foam lies along the west edge (x 0.5): a box across the whole edge into the land side; nothing on the other three
    west = foam_row(0.5, 1.0, (0.4, 0.8, 0.5, 1.5))
    off = foam_row(1.0, 0.9, (0.9, 1.1, 0.85, 0.95))          # a patch 0.4 off the north bank
    assert wet_rules.edge_served((1, 1), (-1, 0), [west, off]) is True
    assert wet_rules.edge_served((1, 1), (0, -1), [west, off]) is False
    bare = wet_rules.bare_quarters(tiles, ponds, [west, off])
    assert (2, 2) not in bare and (2, 3) not in bare, 'the west quarters beside the served edge are kept'
    assert len(bare) >= 2
    strips = wet_rules.shore_strips(tiles, [west, off], [west, off], ponds)
    assert sorted(s[9] for s in strips) == [(-1, 0), (0, -1), (0, 1)], [s[9] for s in strips]
    assert len(strips) == 3, 'one strip on each of the three edges the model does not serve, none on the served one'


def test_10_a_faces_foot_is_the_beds_level():
    assert wet_rules.SHORE_DOWN == wet_rules.BED_DEPTH
    faces = ring(['...', '.W.', '...'])
    assert {round(f[4], 6) for f in faces} == {round(LEVEL - wet_rules.BED_DEPTH, 6)}


# ---- one pond, one floor: no lawn under the water ---------------------------------------------------------------------------------------------------
def test_9_a_bed_wears_its_materials_soil_or_rock_picture_never_the_lawn():
    folder = tempfile.mkdtemp()
    grass, soil = 'grass01_com_soil01_com|grass01_com', 'grass01_com_soil01_com|soil01_com_soil'
    flat = os.path.join(folder, 'f_flat.glb')
    hr.write_walk(flat, [((0, 0), grass), ((1, 0), soil)], {}, [], [[-0.9] * 8], 1)
    p = os.path.join(folder, 'f.glb')
    wet_rules.write_bank(p, [((0.5, 0.0), (0.5, 1.0), 0.3, 0.3, -0.9, (1, 0))], flat, grass)
    # (a face of the map's own bank in the lawn picture only is a bank, not a bed: it keeps its picture)
    assert wet_rules.bank_material([p], -0.5)[1] == grass, 'a bank keeps its pick'
    assert wet_rules.bank_material([p, flat], -0.5, bed=True)[1] == soil, 'a bed wears the soil picture of the same material, not the lawn'
    assert wet_rules.bank_material([p], -0.5, bed=True) is None or wet_rules.bank_material([p], -0.5, bed=True)[1] == grass
    assert wet_rules.bed_picture_first(['a|grass01_com']) == ['a|grass01_com'], 'a material with only the lawn keeps it'
    assert wet_rules.bed_picture_first(['c|grass01_com', 'c|cliff01_com']) == ['c|cliff01_com', 'c|grass01_com']
    assert wet_rules.bed_picture_first(['n|soil01_com_soil']) == ['n|soil01_com_soil'], 'a pond with one floor is what it was'


# ---- vermilion-slivers: a block of the model's land standing in the water or under a pier is not land there ----------------------------------------------
def block_file(folder, name, material, x, z, along_x=True, top=-0.05, foot=-0.25):
    flat = os.path.join(folder, name + '_flat.glb')
    hr.write_walk(flat, [((0, 0), material)], {}, [], [[0.0] * 8], 1)
    p = os.path.join(folder, name + '.glb')
    ends = ((x - 0.5, z), (x + 0.5, z)) if along_x else ((x, z - 0.5), (x, z + 0.5))
    wet_rules.write_bank(p, [(ends[0], ends[1], top, top, foot, (0, 1) if along_x else (1, 0))], flat, material)
    return p


def test_10_a_land_block_in_the_water_or_under_a_pier_goes_and_a_quays_edge_stays():
    folder = tempfile.mkdtemp()
    grass = 'block01_area09_grass01_com|grass01_com'
    water = {(x, z) for x in range(18, 27) for z in range(36, 44)}
    level = {c: -0.5 for c in water}
    pier = {(22, 38), (23, 38), (24, 38)}
    # a bar standing across the water cells and the pier's: every cell it touches is water or pier
    bar = block_file(folder, 'bar', grass, 22.0, 38.0)
    assert wet_rules.cut_stray_land(bar, water, level, pier) > 0, 'a bar in the water goes'
    # the same bar on the line between a land cell and the water touches the land cell: a quay's edge stays
    edge = block_file(folder, 'edge', grass, 22.0, 37.5)
    quay = {c for c in water if c[1] >= 38}      # the land is row 37 and over
    assert wet_rules.cut_stray_land(edge, quay, {c: -0.5 for c in quay}, set()) == 0, 'a quay edge that carries a land cell stays'
    # a rock in the sea is not land material
    rock = block_file(folder, 'rock', 'rock01_com_grass01_com|rock01_com', 22.0, 40.0)
    assert wet_rules.cut_stray_land(rock, water, level, pier) == 0, 'a rock stays'
    # a high islet stands over the water by more than a bar does
    high = block_file(folder, 'high', grass, 22.0, 40.0, top=1.5, foot=-0.5)
    assert wet_rules.cut_stray_land(high, water, level, pier) == 0, 'a tall block stays'
    pillar = block_file(folder, 'pillar', grass, 22.0, 41.0, top=-0.05, foot=-1.9)
    assert wet_rules.cut_stray_land(pillar, water, level, pier) == 0, 'a pillar that stands in the water on the sea bed stays'
    # a block whose lip band qualifies but whose pillar goes down into the water is one piece: it stays whole
    both = os.path.join(folder, 'both.glb')
    flat = os.path.join(folder, 'bar_flat.glb')
    wet_rules.write_bank(both, [((21.5, 41.0), (22.5, 41.0), -0.05, -0.05, -0.25, (0, 1)), ((21.5, 41.0), (22.5, 41.0), -0.25, -0.25, -1.9, (0, 1))], flat, grass)
    assert wet_rules.cut_stray_land(both, water, level, pier) == 0, 'a block with a pillar in the water stays with its lip band'
    assert wet_rules.pier_cells([bar]) == set(), 'a land block is no pier'
    assert wet_rules.is_land_block('block01_area09_grass01_com') and not wet_rules.is_land_block('rock01_com_grass01_com') and not wet_rules.is_land_block('cliff01_com_grass01_com')


# bank-wall-smear: a block's or cliff's steep faces carry their picture top-down in TEXCOORD_0 (v the same all the way up) and the real side picture in TEXCOORD_1.
def _fake_block(monkeypatch, marked=True):
    """Two upright faces of `block04_area02`: set 0 top-down (v = -z / 3), set 1 the side picture (1.0 u per tile along x, v 0.4 per tile up, rising with y)."""
    wall = [(0.0, -0.8, 16.5), (1.0, -0.8, 16.5), (1.0, 0.0, 16.5)], [(0.0, -0.8, 16.5), (1.0, 0.0, 16.5), (0.0, 0.0, 16.5)]
    def tris(path, uvset=0):
        out = []
        for t in wall:
            uv = [(x / 3, -z / 3) if uvset == 0 else (1.0 * x, 0.4 * y) for x, y, z in t]
            out.append(('block04_area02|block04_area02', t, uv))
        return out
    monkeypatch.setattr(hr, 'triangles_uv', tris)
    monkeypatch.setattr(wet_rules, '_side_uv_marked', lambda src, short: marked)


def test_bank_wall_smear_a_side_uv_material_takes_its_rate_from_the_side_set(monkeypatch):
    _fake_block(monkeypatch)
    ru, rv = wet_rules.side_rate('x.glb', 'block04_area02|block04_area02')
    assert abs(ru - 1.0) < 1e-6 and abs(rv + 0.4) < 1e-6, 'u 1.0 per tile along; v 0.4 per tile up, turned upright (falls as the wall rises, like the skirt)'


def test_bank_wall_smear_an_unmarked_material_keeps_the_first_set(monkeypatch):
    _fake_block(monkeypatch, marked=False)
    assert wet_rules.side_rate('x.glb', 'block04_area02|block04_area02') is None, 'top-down set 0 has no height in it: as before'


def test_bank_wall_smear_the_wall_changes_picture_from_foot_to_top():
    folder = tempfile.mkdtemp()
    src = soil(folder)
    wall = os.path.join(folder, 'wall.glb')
    wet_rules.write_bank(wall, [((6.5, 16.5), (6.5, 17.5), 0.1, 0.1, -0.8, (1, 0))], src, 'soil05_com', rate=(1.0, -0.4))
    vs = {round(y, 3): round(v, 3) for _, tri, uv in hr.triangles_uv(wall) for (x, y, z), (u, v) in zip(tri, uv)}
    assert vs[0.1] != vs[-0.8] and abs(vs[-0.8] - vs[0.1] - 0.36) < 1e-6, vs


# lawn-water-notches: a made Sevii island has no foam of Let's Go's; its water edges take Kanto's. Made-up island: a 1x2 notch and a 3-wide inlet.
ISLAND = ['WWWWWWWWWW',
          'W........W',
          'WW.....WWW',
          'WW.....WWW',
          'W........W',
          'WWWWWWWWWW']


def island_edges(tiles):
    return [((x, z), d) for ((x, z), d) in wet_rules.pond_edges(tiles, wet_rules.island_ponds(tiles))]


def test_8_every_lawn_water_edge_of_a_made_island_gets_a_strip_from_the_donor():
    donor = foam_row(99.0, 99.0, (98.9, 99.1, 98.9, 99.1))
    inner = [e for e in island_edges(ISLAND) if 0 < e[0][0] + e[1][0] < 9 and 0 < e[0][1] + e[1][1] < 5]
    assert len(inner) >= 12, 'the notch and the inlet have edges of their own'
    bare = wet_rules.shore_strips(ISLAND, [], [], wet_rules.island_ponds(ISLAND))
    assert bare == [], 'without a donor the island has no strip at all (today)'
    strips = wet_rules.shore_strips(ISLAND, [], [], wet_rules.island_ponds(ISLAND), donor)
    assert len(strips) == len(island_edges(ISLAND)), 'one strip for every edge between water and land'
    assert all(s[7] == 'foam01' and s[8] == 'src.glb' and s[5:7] == (-0.45, -0.45) for s in strips), 'in the donor picture, flat at its water height: a rise stands white against the bank face (BUG-0493bfb0)'
    total, union = band_area(strips)
    assert abs(total - union) < 1e-6, 'no strip overlaps another'


def wave_file(folder, name, y=-0.47, x0=3.0):
    """A file with one wave-kind quad, as Let's Go's sea model has it."""
    import gf2glb
    g = gf2glb.GLB()
    mi = g.material('wave_com|sea03_com', None, False, True, color=(1, 1, 1, 1.0), extras=dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1))
    pos = [(x0, y, 0.0), (x0 + 0.3, y, 0.0), (x0 + 0.3, y, 0.3), (x0, y, 0.3)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='w', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(os.path.join(folder, name))


def test_9_the_donor_is_none_without_any_foam_of_pallet_and_island_ponds_are_the_water_cells():
    folder = tempfile.mkdtemp()
    assert wet_rules.sevii_foam_donor(folder) is None
    said = []
    assert wet_rules.freeze_sevii_donor(folder, log=said.append) is None
    assert said and 'none found' in said[0], 'the import log says there was no donor'
    assert wet_rules.island_ponds(['W.', '.W']) == frozenset({(0, 0), (1, 1)})


def test_10_the_donor_does_not_wait_on_pallets_own_wet_rules_a_frozen_one_outlives_them():
    folder = tempfile.mkdtemp()
    wave_file(folder, 'pallet_1.glb')      # Let's Go's own sea part, the wet rules not yet run on Pallet: no pallet_foam.glb is made yet
    assert not os.path.exists(os.path.join(folder, 'pallet_foam.glb'))
    row = wet_rules.sevii_foam_donor(folder)
    assert row is not None and row[5].startswith('wave_com') and abs(row[2] + 0.47) < 1e-6, 'the row is Let\'s Go\'s own, read with no made foam'
    said = []
    frozen = wet_rules.freeze_sevii_donor(folder, log=said.append)
    assert len(said) == 1 and 'frozen from pallet_1.glb' in said[0], said
    assert frozen and os.path.exists(frozen)
    os.remove(os.path.join(folder, 'pallet_1.glb'))      # Pallet's worker has rewritten its files since: the frozen one still answers, the same
    again = wet_rules.sevii_foam_donor(folder)
    assert again is not None and again[5] == row[5] and abs(again[2] - row[2]) < 1e-6 and abs(again[3] - row[3]) < 1e-6
    assert wet_rules.freeze_sevii_donor(folder) == frozen, 'a run that makes only some maps keeps what it froze'
