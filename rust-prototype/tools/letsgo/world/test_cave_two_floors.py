"""BUG-5e1a7c83, B2 and B3 (design/cave-corner-two-floors-design-1231.md): a cave wall that meets two floors stands on the LOWER one; the
higher ground runs on level under the rock, and its step runs in with it. Made-up fields only."""
import math

import pytest

import made_ground
import made_water
from test_cave_round_turns import ROW, _cave, _edges

FIELD = ('........', '........', '..####..', '..####..', '..####..', '........', '........')      # rock at x 2..5, z 2..4; its south-west cell (2, 4)


def _field(higher, rows=FIELD, kinds=None, floor=None):
    """FIELD with the floor 0.5 high at x 0..1 for the rows `higher`, 0 elsewhere."""
    zone = _cave(rows, floor=floor, kinds=kinds)
    zone['heights'] = [[50 if x < 2 and z in higher else 0 for x in range(8)] for z in range(7)]
    return zone


def _shapes(zone, turns=None):
    return made_ground.faces(zone, {'r': 1.0}, ROW, turns)


def _level_tris(shapes):
    out = []
    for role, items in shapes.items():
        if role.startswith(made_ground.COURSED):
            continue
        for it in items:
            out += [(role, t) for t in ((it[0], it[1], it[2]), (it[0], it[2], it[3])) if len(set(t)) == 3]
    return out


def _below(tris, x, z):
    """[(height, role)] of the level pieces over the point (x, z), seen from straight above."""
    out = []
    for role, t in tris:
        d = [(t[(k + 1) % 3][0] - t[k][0]) * (z - t[k][2]) - (t[(k + 1) % 3][2] - t[k][2]) * (x - t[k][0]) for k in range(3)]
        if (all(v >= -1e-9 for v in d) or all(v <= 1e-9 for v in d)) and len({p[1] for p in t}) == 1:
            out.append((t[0][1], role))
    return out


def _crest(shapes, box, y=1.0):
    return _edges(shapes, y, box)


def test_a_step_a_cell_from_the_corner():
    shapes = _shapes(_field(range(4)))
    assert len(_crest(shapes, (2, 4, 3, 5))) == made_ground.CHORDS
    upright = [side for side in shapes['course_cave'] if all(abs(p[0] - 2.0) < 1e-6 for line in side for p in line)
               and all(4 - 1e-6 <= p[2] <= 4.5 + 1e-6 for line in side for p in line)]
    assert not upright, upright


def test_a_step_at_the_corner():
    shapes = _shapes(_field(range(7)))
    assert len(_crest(shapes, (2, 4, 3, 5))) == made_ground.CHORDS
    foot = [e for e in _edges(shapes, 0.0, (2, 4, 3, 5)) if all(abs(math.hypot(p[0] - 3, p[1] - 4) - 1.0) < 2e-4 for p in e)]      # (the step's side ends at 0 too)
    assert len(foot) == made_ground.CHORDS, foot


@pytest.mark.parametrize('higher', [range(4), range(7)])
def test_the_higher_floor_reaches_the_rock(higher):
    tris = _level_tris(_shapes(_field(higher)))
    for x in (1.6, 1.85, 2.1, 2.3, 2.55, 2.9):
        for z in (3.9, 4.1, 4.35, 4.65, 4.9):
            assert _below(tris, x, z), (x, z, 'the empty ground')
    assert any(abs(y - 0.5) < 1e-6 and role != 'lid' for y, role in _below(tris, 2.15, 3.2)), 'the higher floor runs on under the leaning wall'


def _half(monkeypatch, height):
    """surface() as `height(x, z)` -> (height, role) lays each cell."""
    half = {(i, j): height(i // 2, j // 2) for i in range(16) for j in range(14)}
    monkeypatch.setattr(made_ground, 'surface', lambda z, t: dict(half))


def test_a_course_over_a_lower_course_beside_a_fall(monkeypatch):
    rows = ('........', '........', '...###..', '...###..', '...###..', '...###..', '........')
    zone = _cave(rows)

    def cell(x, z):
        if 3 <= x <= 5 and 2 <= z <= 4:
            return 2.31, 'lid'
        if 3 <= x <= 5 and z == 5:
            return 1.31, 'lid'
        return (0.31, 'waterfall') if x < 3 and z < 5 else (0.31, 'ground')
    _half(monkeypatch, cell)
    shapes = _shapes(zone)
    assert len(_crest(shapes, (3, 4, 4, 5), 2.31)) == made_ground.CHORDS, _crest(shapes, (3, 4, 4, 5), 2.31)
    assert len(_crest(shapes, (3, 5, 4, 6), 1.31)) == made_ground.CHORDS
    tris = _level_tris(shapes)
    assert any(abs(y - 1.31) < 1e-6 for y, _ in _below(tris, 3.7, 4.7)), 'the lower course s top reaches the upper cone'


def test_a_stair_beside_a_corner():
    floor = ['gggggggg'] * 7
    floor[5] = 'gsgggggg'
    zone = _field(range(5), floor=floor, kinds={'g': 'ground', 's': 'stairs'})
    shapes = _shapes(zone)
    assert len(_crest(shapes, (2, 4, 3, 5))) == made_ground.CHORDS
    tris = _level_tris(shapes)
    for x in (2.1, 2.55, 2.9):
        for z in (4.1, 4.65, 4.9):
            assert _below(tris, x, z), (x, z)


def test_no_walked_cell_changes():
    for z in range(7):      # every walked cell stays covered at its own floor's height
        for x in range(8):
            if FIELD[z][x] == '.':
                want = 0.5 if x < 2 else 0.0
                got = _below(_level_tris(_shapes(_field(range(7)))), x + 0.3, z + 0.3)
                assert got and all(abs(y - want) < 1e-6 for y, _ in got), (x, z, got)


def test_a_corner_at_a_way_s_gap_is_as_it_was():
    zone = _field(range(7))
    zone['notches'] = [[1, 4, 1, 0, 'd', 0, 1, 4]]      # the way's gap beside the corner
    assert len(_crest(_shapes(zone), (2, 4, 3, 5))) != made_ground.CHORDS


def test_the_pool_under_the_fall(monkeypatch):
    rows = ('........', '........', '..####..', '..####..', '..####..', '..~~....', '........')
    zone = _cave(rows, floor=['gggggggg', 'gggggggg', 'gggggggg', 'gfgggggg', 'gfgggggg', 'gggggggg', 'gggggggg'], kinds={'g': 'ground', 'f': 'waterfall'})
    zone['origin'] = [0, 0]

    def cell(x, z):
        if rows[z][x] == '#':
            return 1.31, 'lid'
        if rows[z][x] == '~':
            return -made_ground.BED + 0.31, 'bed'
        return (0.31, 'waterfall') if x < 2 else (0.31, 'ground')
    _half(monkeypatch, cell)
    found = {}
    _shapes(zone, found)
    assert found.get((2, 4)) == (1, -1), found
    wet = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '~'} | set(made_water.falls_of(zone))
    sheet, band = made_water.shapes(zone, wet, rock={(x, z): 1.31 for z in (2, 3, 4) for x in (2, 3, 4, 5)}, turns=found)
    level = made_water.levels(zone)[2, 5]
    fan = [p for p, _, _ in sheet if 2 < p[0] < 3 and 4 < p[2] < 5]
    assert fan and all(abs(p[1] - level) < 1e-6 for p in fan), (level, fan)


def test_the_second_dress_lays_the_higher_floor_under_the_leaning_wall(tmp_path, monkeypatch):
    """Diamond's dress takes the floor rows out of <zone>.json and lays its own floor in <zone>.glb: its walked cells from the plan, the
    ground under the rock from the first dress's floor faces of the shut cells. The walls stay Let's Go's rows."""
    import json
    import numpy
    import unseen
    import sinnoh_dress
    from test_sinnoh_dress import MESHES, piece
    zone = _field(range(7))
    first = [t for _, t in _level_tris(_shapes(zone))]
    listed = tmp_path / 'models' / 'z.letsgo.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[dict(model='pieces/floor.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
    monkeypatch.setattr(unseen, 'parts', lambda path: [('m', numpy.array(first, float))])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, first=sinnoh_dress.outdoor_floor(str(tmp_path), 'z', zone))
    tris = [('floor', [at[i] for i in t]) for _, at, _, _, triangles in drawn for t in triangles]
    assert any(abs(y - 0.5) < 0.02 for y, _ in _below(tris, 2.15, 3.2)), _below(tris, 2.15, 3.2)


# BUG-5e1a7c83 (design/cave-corner-steps-design-1231.md): a nose of rock two cells wide, water on its west, floor on its south and east
NOSE = ('........', '........', '...##...', '...##...', '...##...', '........', '........')


def _nose(monkeypatch):
    def cell(x, z):
        if NOSE[z][x] == '#':
            return 2.0, 'lid'
        return (0.29, 'bed') if x < 3 and z < 5 else (1.0, 'ground')
    _half(monkeypatch, cell)
    return _shapes(_cave(NOSE))


def _east_foot(shapes):
    """The points of the east corner's foot, from the end it shares with the west corner, (4, 5), to its own, (5, 4)."""
    found = {(round(p[0], 4), round(p[2], 4)): p[1] for left, right in shapes['course_cave'] for p in (left[0], right[0])
             if abs(math.hypot(p[0] - 4, p[2] - 4) - 1.0) < 2e-4 and p[0] >= 4 - 1e-6 and p[2] >= 4 - 1e-6 and p[1] < 1.5}
    return [found[k] for k in sorted(found)]


def test_both_corners_of_a_nose_two_cells_wide_are_round(monkeypatch):
    shapes = _nose(monkeypatch)
    assert len(_crest(shapes, (3, 4, 4, 5), 2.0)) == made_ground.CHORDS
    assert len(_crest(shapes, (4, 4, 5, 5), 2.0)) == made_ground.CHORDS, _crest(shapes, (4, 4, 5, 5), 2.0)


def test_the_foot_climbs_back_to_its_own_floor(monkeypatch):
    got = _east_foot(_nose(monkeypatch))
    assert len(got) == made_ground.CHORDS + 1 and got == sorted(got), got
    assert abs(got[0] - 0.29) < 1e-6 and abs(got[-1] - 1.0) < 1e-6, got


def test_the_turn_past_a_joined_corner_is_round_and_its_floor_covered(monkeypatch):
    shapes = _nose(monkeypatch)
    assert len(_crest(shapes, (4, 2, 5, 3), 2.0)) == made_ground.CHORDS, _crest(shapes, (4, 2, 5, 3), 2.0)
    tris = _level_tris(shapes)
    for x in (4.1, 4.5, 4.9, 5.1):
        for z in (4.1, 4.5, 4.9, 5.1):
            assert _below(tris, x, z), (x, z, 'the empty ground')


def _stair():
    floor = ['gggggggg'] * 7
    floor[4] = 'gsgggggg'
    zone = _field(range(4), floor=floor, kinds={'g': 'ground', 's': 'stairs'})
    zone['heights'][4][1] = 25
    return zone


def test_a_stair_keeps_its_side():
    shapes = _shapes(_stair())
    slope = [(role, t) for role, items in shapes.items() if role == 'stairs' for it in items for t in (it,) if any(p[0] > 2 + 1e-6 for p in it)]
    assert not slope, slope
    side = [s for s in shapes['course_cave'] if all(abs(p[0] - 2.0) < 1e-6 for line in s for p in line)
            and all(4 - 1e-6 <= p[2] <= 4.5 + 1e-6 for line in s for p in line)]
    assert side, 'the stair s upright side'
    tris = _level_tris(shapes)
    for degrees in range(10, 90, 10):
        x, z = 3 - 1.02 * math.cos(math.radians(degrees)), 4 + 1.02 * math.sin(math.radians(degrees))
        if x > 2.02:
            got = _below(tris, x, z)
            assert got and max(y for y, _ in got) < 1e-6, (degrees, got)


def test_no_walked_cell_changes_by_a_stair_or_a_nose(monkeypatch):
    tris = _level_tris(_shapes(_stair()))
    for x, z, want in ((0, 4, 0.0), (1, 5, 0.0), (2, 5, 0.0), (1, 3, 0.5)):
        got = _below(tris, x + 0.3, z + 0.7)
        assert got and all(abs(y - want) < 1e-6 for y, _ in got), (x, z, got)
    nose = _level_tris(_nose(monkeypatch))
    for x, z, want in ((5, 4, 1.0), (4, 5, 1.0), (1, 2, 0.29)):
        got = _below(nose, x + 0.6, z + 0.6)
        assert got and all(abs(y - want) < 1e-6 for y, _ in got), (x, z, got)

