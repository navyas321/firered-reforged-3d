import json
import math
import struct

import pytest

import gf2glb
import make_zone
import made_water
from test_make_zone import folder, part, read

POND = dict(zone='pond', origin=[6, 0], width=6, height=5, cells=['......', '.~~~~.', '.~~~~.', '.~~~~.', '......'], heights=[[0] * 6] * 5)
WET = {(x, z) for z in (1, 2, 3) for x in (1, 2, 3, 4)}


def test_a_water_cell_with_no_sheet_gets_one_in_let_s_go_s_form():
    sheet, _ = made_water.shapes(POND, WET)
    assert len(sheet) > 6 * len(WET), 'a cell at the bank is cut where its rim ends'
    for (x, y, z), uv, alpha in sheet:
        assert y == -0.12 and uv == ((6 + x) / 6.0, -z / 6.0)
        assert alpha == (127 if x in (1, 5) or z in (1, 4) else 229), (x, z)


def test_every_land_edge_of_made_water_has_one_band_strip_of_three_rows():
    _, band = made_water.shapes(POND, WET)
    assert len(band) == 12 * 14, 'two quads an edge, 14 edges round a 4 by 3 pond'
    assert {alpha for _, _, alpha in band} == {153}
    assert {(uv[1], y) for (_, y, _), uv, _ in band} == {(0.15, -0.1), (0.54, -0.1), (0.85, 0.0)}


def test_water_at_the_level_of_let_s_go_s_sheet_keeps_it():
    low = dict(POND, heights=[[-50 if c == '~' else 0 for c in row] for row in POND['cells']])
    sheet, band = made_water.shapes(low, WET)
    assert {y for (_, y, _), _, _ in sheet} == {-0.5} and max(y for (_, y, _), _, _ in band) == -0.31


def sea(tmp_path, names):
    """A made-up water source: materials `names` [(name, shader)], one picture each."""
    model = dict(textures=['foam'], materials=[dict(name=n, shader=s, maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n, s in names],
                 groups=[], meshes=[], bones=[part()])
    settings = [dict(name=n, shader=s, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='foam', sampler={})]) for n, s in names]
    return model, settings, folder(tmp_path / 'tex', foam=(1, 2, 3, 255))


def made(tmp_path, monkeypatch, zone, kinds):
    asked = []

    def read_source(romfs, source, work):
        asked.append(source)
        return kinds[json.dumps(source, sort_keys=True)]
    monkeypatch.setattr(make_zone, 'read_source', read_source)
    monkeypatch.setattr(make_zone, 'kind_dress', lambda *a: None)
    monkeypatch.setattr(make_zone.source_, 'locate', lambda romfs, name: ('f', {'room': 'f/' + name}))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'pond.json').write_text(json.dumps(dict(zone, kind='cave')))
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None) == ['pond']
    return json.loads((tmp_path / 'models' / 'pond.json').read_text()), asked


def test_a_zone_says_water_only_when_every_water_cell_is_under_a_sheet_and_the_made_water_wears_its_kind_s_material(tmp_path, monkeypatch):
    """W5 of the water design: the added places have no water of Let's Go's (BUG-18d92d0a). Seafoam's kind takes Seafoam's materials."""
    zone = dict(POND, water_kind='poolice')
    water = sea(tmp_path, [('sea_com2', 'FieldWaterShader01'), ('wave_com', 'FieldWaterShader02')])
    said, asked = made(tmp_path, monkeypatch, zone, {json.dumps({'room': 'f/r020d0104_1'}, sort_keys=True): water})
    assert said['water'] == 1 and asked == [{'room': 'f/r020d0104_1'}]
    worn = set()
    for row in said['pieces']:
        j, _ = read((tmp_path / row['model']).read_bytes())
        worn |= {m['name'] for m in j['materials']}
    assert {'sea_com2', 'wave_com'} <= worn


def test_a_zone_whose_water_cannot_be_made_does_not_say_water(tmp_path, monkeypatch):
    water = sea(tmp_path, [('rock', 'FieldRockShader')])
    said, _ = made(tmp_path, monkeypatch, POND, {json.dumps({'pack': 'area02/sea_00'}, sort_keys=True): water})
    assert 'water' not in said


def test_a_hot_spring_s_sheet_lies_over_the_floor_one_walks_on():
    # A body's own level lies SINK under its land; a spa's cells are land, so its sheet's level is given.
    zone = {'cells': ['..', '..'], 'heights': [[100, 100], [100, 100]]}
    sheet, _ = made_water.shapes(zone, {(0, 0)}, {(0, 0): 1.05})
    assert {c[0][1] for c in sheet} == {1.05}


def test_a_hot_spring_has_no_shore_band_between_its_own_cells():
    """Stamps 12-24 (Ember Spa): a spring's cells are floor, so each took its neighbours for land and drew a shore band on all four
    sides: white grid lines over the pool."""
    zone = {'cells': ['..', '..'], 'origin': [0, 0]}
    wet = {(x, z) for x in range(2) for z in range(2)}
    sheet, band = made_water.shapes(zone, wet, {c: 0.08 for c in wet})
    assert not band
    assert {round(corner[2], 4) for corner in sheet} == {made_water.ALPHA}      # no rim either: nothing but spring round it


def test_water_that_runs_off_the_zone_at_the_ground_lies_as_water_with_a_shore_does():
    """Five Island's north edge: its sea lay 0.12 under the ground and the Water Labyrinth's, whose only land is a raised islet, at the ground: the
    step showed the bed as a thin green line across the sea."""
    islet = dict(zone='open', origin=[0, 0], width=3, height=2, cells=['~~~', '~#~'], heights=[[0, 0, 0], [0, 30, 0]])
    assert set(made_water.levels(islet).values()) == {-made_water.SINK} == set(made_water.levels(POND).values())


def test_a_hot_spring_s_water_runs_in_under_a_leaning_rock():
    """Design 12-25 step 5: the sheet's edge and the foam meet the slope where the water's height cuts it: no dry strip."""
    zone = dict(cells=['###', '#.#', '###'], origin=[0, 0], heights=[[0] * 3, [0, -40, 0], [0] * 3])
    wet, lies = {(1, 1)}, {(1, 1): 0.08}
    for top, past in ((1.0, 0.171), (2.0, 0.1), (None, 0.0)):
        rock = {(0, 1): top} if top else {}
        sheet, band = made_water.shapes(zone, wet, lies, rock)
        assert round(1 - min(c[0][0] for c in sheet), 3) == past, top
        assert round(1 - min(c[0][0] for c in band), 3) == past, top
        assert max(c[0][0] for c in sheet) == 2
    sheet, band = made_water.shapes(zone, wet, lies, {(x, z): 1.0 for x in range(3) for z in range(3) if (x, z) != (1, 1)})
    assert {(round(c[0][0], 3), round(c[0][2], 3)) for c in sheet} == {(x, z) for x in (0.829, 2.171) for z in (0.829, 2.171)}
    assert round(min(c[0][0] for c in band), 3) == round(min(c[0][2] for c in band), 3) == 0.829


def _fall_zone():
    """A pool at 3.0, a fall three wide and two long (the climb is half a cell a row), a pool at 2.0."""
    return dict(zone='isle', kind='town', origin=[0, 0], cells=['~~~', '...', '...', '~~~'], floor=['ggg', 'aaa', 'aaa', 'ggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 3, [275] * 3, [225] * 3, [200] * 3])


def test_a_fall_s_cells_are_under_the_zone_s_water_sheet_on_their_slope():
    zone = _fall_zone()
    falls = {(x, z) for z in (1, 2) for x in range(3)}
    wet = falls | {(x, z) for z in (0, 3) for x in range(3)}
    sheet, _ = made_water.shapes(zone, wet)
    assert len(sheet) == 6 * len(wet)
    at = {}
    for (x, y, z), _, _ in sheet:
        at.setdefault(z, set()).add(round(y, 3))
    assert at == {0: {3.0}, 1: {3.0}, 2: {2.5}, 3: {2.0}, 4: {2.0}}, at


def test_a_fall_out_of_the_rock_has_its_water_sheet_too():
    zone = dict(zone='cave', kind='cave', origin=[0, 0], cells=['###', '###', '###', '...'], floor=['   ', '   ', '   ', 'ggg'],
                floor_kinds={'g': 'ground'}, fall_shut=[[1, 1], [1, 2]], heights=[[200] * 3, [175] * 3, [125] * 3, [100] * 3])
    sheet, _ = made_water.shapes(zone, {(1, 1), (1, 2)})
    assert len(sheet) == 12
    assert {round(y, 3) for _, y, _ in [c[0] for c in sheet]} == {2.0, 1.5, 1.0}


def test_a_zone_s_pools_are_water_to_the_maker_and_stay_shut_to_the_walker():
    zone = dict(zone='spa', kind='cave', cells=['###', '###'], pools=[[1, 0]])
    assert made_water.under_rocks(zone)['cells'] == ['#~#', '###'] and zone['cells'] == ['###', '###']


def test_a_fall_s_water_runs_on_to_the_rock_faces_at_its_sides():
    # Cape Brink: rock on both sides of the fall, its faces standing half a cell back from the cell's line, the bed carried to them.
    zone = dict(kind='route', cells=['#~#', '#.#', '#~#'], floor=['ggg', 'gfg', 'ggg'], floor_kinds={'g': 'grass', 'f': 'waterfall'},
                heights=[[331, 300, 331], [331, 225, 331], [331, 150, 331]])
    sheet, band = made_water.shapes(zone, {(1, 1)})
    xs = {p[0] for p, _, _ in sheet}
    assert xs == {0.5, 2.5}, xs
    assert {a for _, _, a in sheet} == {made_water.ALPHA}, 'its sides are no thinner than its middle'
    across = {p[0] for p, _, _ in band}
    assert (min(across), max(across)) == (0.5, 2.5), 'the foam across it ends at the faces too'
    open_side = dict(zone, cells=['#~.', '#..', '#~.'])
    assert {p[0] for p, _, _ in made_water.shapes(open_side, {(1, 1)})[0]} == {0.5, 2.0}, 'no face there: the water keeps the line'


def test_a_cave_s_rock_is_no_low_shore_of_a_fall_s_pool():
    # Ember Spa: the pool a fall lands in lies at 0.69; a rock cell beside it whose height the grid leaves at 0 sank the sheet to -0.12,
    # under its own bed, and the fall's water ran into the ground half way down.
    zone = dict(kind='cave', cells=['##~#', '##~#'], heights=[[0, 100, 69, 0], [0, 100, 69, 0]])
    assert made_water.levels(zone) == {(2, 0): 0.69, (2, 1): 0.69}


def _fall_water():
    zone = _fall_zone()
    wet = {(x, z) for z in range(4) for x in range(3)}
    return zone, wet


def test_a_fall_s_picture_runs_down_its_slope_and_the_pool_s_stays():
    """Cape Brink: one net ran up the fall (falls design, section 8)."""
    zone, wet = _fall_water()
    fall = []
    sheet, _ = made_water.shapes(zone, wet, fall=fall)
    assert len(sheet) == 6 * 6 and len(fall) == 6 * 6, 'the fall apart from the pools'
    assert all(uv == (x / 6.0, -z / 6.0) for (x, _, z), uv, _ in sheet)
    length = math.hypot(2.0, 1.0)      # two cells, from 3.0 to 2.0
    for (x, y, z), (u, v), _ in fall:      # the net lies four times as often across as along: section 12 of the falls design
        assert u == 4 * x / 6.0 and abs(v - length * (z - 1) / 2 / 6.0) < 1e-6, (x, y, z, v)


def test_a_fall_s_water_wears_the_sheet_with_let_s_go_s_current_s_rate(tmp_path, monkeypatch):
    zone = dict(_fall_zone(), water_kind='poolice', width=3, height=4)
    water = sea(tmp_path, [('sea_com2', 'FieldWaterShader01'), ('wave_com', 'FieldWaterShader02')])
    said, _ = made(tmp_path, monkeypatch, zone, {json.dumps({'room': 'f/r020d0104_1'}, sort_keys=True): water})
    worn = {}
    for row in said['pieces']:
        j, _ = read((tmp_path / row['model']).read_bytes())
        worn.update({m['name']: m.get('extras', {}).get('lg', {}) for m in j['materials']})
    pool, fall = worn['sea_com2'], worn['sea_com2' + made_water.FALL_SHEET]
    assert fall.pop('rate') == [0, -0.25, 0, -0.125, 0, -0.225] and 'rate' not in pool
    assert fall == pool, 'every other key as the pool s'


def test_the_pool_wears_its_shore_band_along_a_fall_s_foot_and_the_fall_none_on_its_sides():
    zone, wet = _fall_water()
    _, band = made_water.shapes(zone, wet)
    low = round(2.0 + made_water.BAND_LIFT, 4)
    along = {x for (x, y, z), _, _ in band if y == low and 2.8 <= z <= 3.2}
    assert along >= {0.0, 1.0, 2.0, 3.0}, along


def test_a_fall_s_white_line_keeps_its_crest_downhill_under_the_bottom_read():
    zone = dict(zone='isle', kind='town', origin=[0, 0], cells=['~~~', '...', '...', '...', '~~~'], floor=['ggg', 'aaa', 'aaa', 'aaa', 'ggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 3, [275] * 3, [250] * 3, [225] * 3, [200] * 3])
    _, band = made_water.shapes(zone, {(x, z) for z in range(5) for x in range(3)})
    line = lambda z: [c for c in band if abs(c[0][2] - z) < 0.35 and c[1][1] in (0.25, 0.5, 0.75)
                      and abs(c[0][1] - (3.0 - (c[0][2] - 1) / 3) - made_water.BAND_LIFT) < 1e-3]
    for z in (1, 2, 3):
        got = line(z)
        assert {round(p[0]) for p, _, _ in got} >= {0, 1, 2, 3}, (z, got)
        assert all(abs(p[2] - (z + 0.27)) <= made_water.WAVE + 1e-6 for p, (_, v), _ in got if v == 0.75), 'the crest lies downhill'


def test_a_fall_s_row_band_bends_at_both_edges_and_thins_to_nothing_at_both():
    """FireRed's band at a fall's row is wavy and soft (BUG-5e1a7c23): neither edge is one height along the fall, both bend together
    about 0.12 of a cell, and the strip ends in nothing above and below."""
    zone = dict(zone='isle', kind='town', origin=[0, 0], cells=['~~~', '...', '...', '...', '~~~'], floor=['ggg', 'aaa', 'aaa', 'aaa', 'ggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 3, [275] * 3, [250] * 3, [225] * 3, [200] * 3])
    _, band = made_water.shapes(zone, {(x, z) for z in range(5) for x in range(3)})
    columns = {}
    for p, _, alpha in band:
        if abs(p[2] - 2.0) < 0.45 and 0 <= p[0] <= 3:
            columns.setdefault(p[0], []).append((p[2], alpha))
    top, low = ({x: f(z for z, _ in got) for x, got in columns.items()} for f in (min, max))
    for edge in (top, low):
        assert max(edge.values()) - min(edge.values()) >= 0.1, 'no straight edge'
    wide = [low[x] - top[x] for x in columns]
    assert max(wide) - min(wide) < 1e-3, 'both edges bend together'
    assert len(columns) >= 3 * 5, 'short pieces, to bend smoothly'
    for x, got in columns.items():
        assert dict(got)[top[x]] == 0 == dict(got)[low[x]], 'thinned to nothing at both sides'


def test_the_foot_s_foam_covers_the_fall_s_last_row_at_the_alpha_let_s_go_s_own_strips_wear():
    """BUG-5e1a7bd0: Let's Go's wave strips at a fall (r020d0105_1) wear vertex alpha 153 of 255; our foot wore 255, a broad plain white."""
    zone, wet = _fall_water()
    _, band = made_water.shapes(zone, wet)
    slope_at = lambda z: 3.0 - (z - 1) / 2
    at = 3.0 - made_water.BAND_UP
    top = [a for p, (_, v), a in band if v == 0.85 and abs(p[2] - at) < 1e-3 and abs(p[1] - slope_at(at) - made_water.BAND_LIFT) < 1e-3]
    assert top and set(top) == {153}, set(top)
    assert {a for _, _, a in band} == {0, made_water.FALL_ALPHA, 153}, 'a fall s foot and a shore wear one band; its rows their own, thinned to nothing'


def test_the_band_at_a_fall_s_foot_stands_no_higher_than_a_shore_s(monkeypatch):
    """BUG-5e1a7bd0, step 7: the foot's third row lay a whole cell up the slope; read from the bottom it holds the teeth, a cell long."""
    monkeypatch.setattr(made_water, 'WAVE', 0)      # the fall's own rows straight on their lines, to tell them from the foot's strip
    zone, wet = _fall_water()
    _, band = made_water.shapes(zone, wet)
    slope_at = lambda z: 3.0 - (z - 1) / 2      # the fall's cells run from z 1 to the pool's line at z 3
    third = [p for p, (_, v), _ in band if v == 0.85 and 1.0 < p[2] < 3.0]
    assert third, 'the foot has its third row on the slope'
    for p in third:
        assert abs(p[2] - (3.0 - made_water.BAND_UP)) < 1e-3 and abs(p[1] - slope_at(p[2]) - made_water.BAND_LIFT) < 1e-3, p
    low = round(2.0 + made_water.BAND_LIFT, 4)
    assert all(abs(p[1] - low) < 1e-3 for p, (_, v), _ in band if v in (0.15, 0.54) and p[2] >= 3.0), 'the first two rows as they were'


def test_a_fall_s_net_lies_four_times_as_often_across_as_along():
    zone, wet = _fall_water()
    fall = []
    sheet, _ = made_water.shapes(zone, wet, fall=fall)
    assert all(abs(u - 4 * x / 6.0) < 1e-9 for (x, _, _), (u, _), _ in fall) and all(abs(u - x / 6.0) < 1e-9 for (x, _, _), (u, _), _ in sheet)


def test_the_water_step_with_a_fall_s_bands_goes_on_without_a_band_material(tmp_path, monkeypatch):
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: sea(tmp_path, [('sea_com2', 'FieldWaterShader01')]))
    monkeypatch.setattr(make_zone.source_, 'locate', lambda romfs, name: ('f', {'room': 'f/' + name}))
    zone, said = dict(_fall_zone(), water_kind='poolice'), []
    cells = {(x, z) for z in range(4) for x in range(3)}
    made_ = make_zone.water_piece('no romfs', str(tmp_path), str(tmp_path), zone, cells, {}, log=said.append)
    assert made_ and len([line for line in said if 'no foam' in line]) == 1, said


def test_the_water_step_runs_to_its_end_over_a_fall_and_twice_gives_the_same_piece(tmp_path, monkeypatch):
    water = sea(tmp_path, [('sea_com2', 'FieldWaterShader01'), ('wave_com', 'FieldWaterShader02')])
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: water)
    monkeypatch.setattr(make_zone.source_, 'locate', lambda romfs, name: ('f', {'room': 'f/' + name}))
    lifted = dict(_fall_zone(), water_kind='poolice')
    rock = dict(zone='cave', kind='cave', water_kind='poolice', origin=[0, 0], cells=['###', '###', '###', '...'], floor=['   ', '   ', '   ', 'ggg'],
                floor_kinds={'g': 'ground'}, fall_shut=[[1, 1], [1, 2]], heights=[[200] * 3, [175] * 3, [125] * 3, [100] * 3])
    for zone, cells in ((lifted, {(x, z) for z in range(4) for x in range(3)}), (rock, {(1, 1), (1, 2)})):
        first = make_zone.water_piece('no romfs', str(tmp_path), str(tmp_path), zone, cells, {}, log=print)
        again = make_zone.water_piece('no romfs', str(tmp_path), str(tmp_path), zone, cells, {}, log=print)
        assert first and first == again
        j, _ = read((tmp_path / first[0]).read_bytes())
        assert 'sea_com2' + made_water.FALL_SHEET in {m['name'] for m in j['materials']}


def test_a_pond_of_a_few_cells_is_solid_up_to_its_bank():
    """Every corner of a small pond touches land, so all of it faded to the grass under it (BUG-5e1a7bba)."""
    zone = dict(cells=['....', '.~~.', '.~~.', '....'], heights=[[0] * 4 for _ in range(4)], origin=[0, 0])
    sheet, _ = made_water.shapes(zone, {(1, 1), (2, 1), (1, 2), (2, 2)}, lies={c: 0.1 for c in ((1, 1), (2, 1), (1, 2), (2, 2))})
    assert {a for _, _, a in sheet} == {made_water.ALPHA}



def test_in_a_cave_a_fall_s_water_hardly_runs_into_the_rock_beside_it():
    """Ember Spa: run half a cell into rock that stands in cell-high blocks, the sheet's edge was cut into steps."""
    zone = dict(cells=['###', '#.#', '#.#', '~~~'], floor=['   ', ' a ', ' a ', '   '], floor_kinds={'a': 'waterfall'}, fall_shut=[],
                heights=[[300] * 3, [300, 175, 300], [300, 125, 300], [100] * 3], kind='cave', origin=[0, 0])
    zone['cells'] = ['###', '#.#', '#.#', '~~~']
    fall = []
    lids = {(x, z): 3.0 for x in (0, 2) for z in (1, 2)}
    made_water.shapes(zone, {(1, 1), (1, 2)}, lies={(1, 1): 1.75, (1, 2): 1.25}, rock=lids, fall=fall)
    assert {round(p[0], 3) for p, _, _ in fall} == {round(1 - made_water.ROCK_IN, 3), round(2 + made_water.ROCK_IN, 3)}
    fall = []
    made_water.shapes(dict(zone, kind='route'), {(1, 1), (1, 2)}, lies={(1, 1): 1.75, (1, 2): 1.25}, fall=fall)
    assert {round(p[0], 3) for p, _, _ in fall} == {0.5, 2.5}, 'outdoors it runs on to the leaning face as before'


def test_a_pond_s_outer_corners_are_round_and_the_sea_s_stay():
    """A pond of a few cells ran into the lawn with square corners (ponds-flat-panes)."""
    zone = dict(cells=['....', '.~~.', '.~~.', '....'], heights=[[0] * 4 for _ in range(4)], origin=[0, 0])
    pond = {(1, 1), (2, 1), (1, 2), (2, 2)}
    sheet, band = made_water.shapes(zone, pond, lies={c: 0.1 for c in pond})
    at = {(p[0], p[2]) for p, _, _ in sheet}
    assert not at & {(1.0, 1.0), (3.0, 1.0), (1.0, 3.0), (3.0, 3.0)}, 'the four outer corners are cut'
    assert {(2.0, 1.0), (1.0, 2.0), (2.0, 2.0)} <= at, 'where its cells meet it is as it was'
    area = sum(abs((b[0][0] - a[0][0]) * (c[0][2] - a[0][2]) - (c[0][0] - a[0][0]) * (b[0][2] - a[0][2])) / 2
               for a, b, c in zip(sheet[0::3], sheet[1::3], sheet[2::3]))
    assert 3.8 < area < 3.95, area
    assert not [p for p, _, _ in band if (round(p[0]) in (1, 3) and abs(p[0] - round(p[0])) < 0.2) and (round(p[2]) in (1, 3) and abs(p[2] - round(p[2])) < 0.2)], 'no foam over a cut corner'
    wide = dict(cells=['~' * 4] * 4, heights=[[0] * 4 for _ in range(4)], origin=[0, 0])
    wide['cells'] = ['....', '.~~~', '.~~~', '.~~~']
    sea = {(x, z) for z in range(1, 4) for x in range(1, 4)}
    sheet, _ = made_water.shapes(wide, sea, lies={c: 0.1 for c in sea})
    assert (1.0, 1.0) in {(p[0], p[2]) for p, _, _ in sheet}, 'a larger water keeps its corners'


def test_a_pool_s_rim_is_two_tenths_of_a_cell_wide_at_every_bank():
    """Let's Go's own water (read in 33 sea zones): the low alpha lies on every bank, cliffs too, and the ramp to the sheet's own is 0.2 of a
    cell. A whole cell's ramp stood as a pale straight-edged pane along Cape Brink's pool."""
    sheet, _ = made_water.shapes(POND, WET)
    corners = {(x, z): a for (x, _, z), _, a in sheet}
    assert corners[1.0, 2.0] == 127 and corners[1.2, 2.0] == 229, 'clear at the bank, whole 0.2 of a cell out'
    assert corners[3.0, 1.0] == 127 and corners[3.0, 1.2] == 229
    assert corners[1.2, 1.2] == 229 and corners[4.8, 3.8] == 229      # the pool's own inner corners
    assert all(a == 229 for (x, z), a in corners.items() if 1.2 <= x <= 4.8 and 1.2 <= z <= 3.8)
    area = sum(abs((b[0][0] - a[0][0]) * (c[0][2] - a[0][2]) - (c[0][0] - a[0][0]) * (b[0][2] - a[0][2])) / 2
               for a, b, c in zip(sheet[0::3], sheet[1::3], sheet[2::3]))
    assert area == pytest.approx(len(WET)), 'the whole water, no hole and nothing laid twice'


def test_a_fall_s_band_comes_out_of_its_own_strength_not_the_shore_s():
    """BUG-5e1a7bd0: with the foam drawn as added light, a fall's row bands came out near white strings at the shore's own strength. FireRed's
    are pale blue-white and see-through, broad, light in the middle and paling out to both sides."""
    zone = dict(zone='isle', kind='town', origin=[0, 0], cells=['~~~', '...', '...', '...', '~~~'], floor=['ggg', 'aaa', 'aaa', 'aaa', 'ggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 3, [275] * 3, [250] * 3, [225] * 3, [200] * 3])
    wet = {(x, z) for z in range(5) for x in range(3)}
    _, band = made_water.shapes(zone, wet)
    row = [c for c in band if abs(c[0][2] - 2.0) < 0.45 and 0 <= c[0][0] <= 3]
    assert {a for _, _, a in row} == {0, made_water.FALL_ALPHA}, 'no corner of a row at a shore s strength'
    assert made_water.FALL_ALPHA * 3 < made_water.BAND_ALPHA
    columns = {}
    for p, _, alpha in row:
        columns.setdefault(p[0], []).append((p[2], alpha))
    for got in columns.values():
        got.sort()
        assert got[0][1] == 0 == got[-1][1], 'paling out to both sides'
        assert got[-1][0] - got[0][0] >= 0.28, 'broad'
    data = made_water.model_of([(row, 0)], (dict(textures=[], materials=[{}]), [{}]))[0]['meshes'][0]['data']
    colours = {struct.unpack_from('<4B', data, at + 32) for at in range(0, len(data), 36)}
    assert all(r < g < b == 255 for r, g, b, a in colours), ('pale blue-white', colours)
