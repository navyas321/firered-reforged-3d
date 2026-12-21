"""BUG-268a6413: an entry no drawn door pairs takes a door Let's Go sets with no doorway of its own (the zone's door instance no doorway frame
holds: import_letsgo_field.instance_doors), within the same reach, and the building round that door is placed by it. Saffron's Fighting Dojo
(town011_00_obj/bldg_kakutou: body, glass, roof, wall, no doorway node) has its door as the zone's town011_door03 at (40.25, 12.24); with no
door the Dojo's parts left with the entry a stand-in took, and a house stood in for it. A building the node rule splits off that then fits at
its entry at no scale stays with the building that carried it before (D-1125, join_split_buildings): the Dojo with the Gym.

No game files: made-up parts and a made-up model record.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402
import world_fit  # noqa: E402

WALL = 'bldg_pc_wall01_com'      # a building's material (letsgo_kinds.json)


def part(group, path, box, y=2.0):
    x0, x1, z0, z1 = box
    verts = [(x0, 0.0, z0), (x1, 0.0, z0), (x1, y, z1), (x0, y, z1)]
    return dict(group=group, first=0, path=path, mats=[WALL], verts=verts, centre=((x0 + x1) / 2, (z0 + z1) / 2))


DOJO = [part(30, 'town011_00_obj/bldg_kakutou/kakutou_body', (37.0, 42.6, 9.0, 12.0)),
        part(31, 'town011_00_obj/bldg_kakutou/kakutou_wall', (37.0, 42.6, 9.0, 12.0))]
ENTRY = dict(at=(40.0, 12.0), cells=[(40, 12)], kind='house', map='saffron_city_dojo')
DOOR03 = dict(centre=(40.25, 11.95), bbox=(39.75, 40.75, 11.9, 12.0), opening='down', found=False, node='town011_door03', kind=None, parts=[], instance=5,
              building_box=(37.0, 42.6, 9.0, 12.0))


def fit(spare):
    return world_fit.fit_moves(DOJO, {'tiles': ['.' * 60] * 30}, {}, 'saffron', log=lambda *a: None, entry_list=[ENTRY], limit=imp.PAIR_REACH,
                               spare=spare)


def test_an_entry_with_no_drawn_door_takes_the_door_lets_go_sets_and_its_building_moves_with_it():
    shift, rep = fit([])
    assert rep['unmatched_tiles'] == [[40.0, 12.0]] and not rep['paired'], "today's rule: no doorway node, no door"
    assert all(shift(p) == (0.0, 0.0) for p in DOJO)
    shift, rep = fit([DOOR03])
    assert not rep['unmatched_tiles'] and [(d['node'], t) for d, t in rep['paired']] == [('town011_door03', (40.0, 12.0))]
    dx, dz = shift(DOJO[0])
    assert abs(dx - (40.0 - 40.25)) < 1e-9 and abs(dz - (12.5 - 12.0)) < 1e-9, (dx, dz)    # its face onto the entry's south face
    assert shift(DOJO[1]) == (dx, dz) and not rep['unmatched_doors'], 'the whole building moves; a spare door is no unmatched door'


def test_a_spare_door_never_takes_an_entry_a_drawn_door_pairs():
    drawn = part(40, 'town011_00_obj/com_doorway03/doorway_01', (39.6, 40.4, 11.8, 12.0))
    shift, rep = world_fit.fit_moves(DOJO + [drawn], {'tiles': ['.' * 60] * 30}, {}, 'saffron', log=lambda *a: None, entry_list=[ENTRY],
                                     limit=imp.PAIR_REACH, spare=[dict(DOOR03, centre=(40.0, 12.0))])
    nodes = [d['node'] for d, _ in rep['paired']]
    assert len(nodes) == 1 and nodes[0] != 'town011_door03', nodes


def test_a_spare_door_takes_no_entry_beside_or_away_from_its_building():
    # Saffron's (27, 21): the door of a row of houses (area07_minka, x 17.2..41.3) 4.3 cells beside the entry; (22, 14): a house whose box ends
    # two cells short of the entry. Neither is the entry's building: the entry keeps today's outcome.
    row = dict(DOOR03, centre=(22.66, 23.04), building_box=(17.2, 41.3, 20.2, 23.3))
    short = dict(DOOR03, centre=(21.66, 12.04), building_box=(12.2, 28.2, 9.2, 12.3))
    assert not world_fit.spare_takes(row, (27.0, 21.0)) and not world_fit.spare_takes(short, (22.0, 14.0))
    assert world_fit.spare_takes(DOOR03, (40.0, 12.0)) and not world_fit.spare_takes(dict(DOOR03, building_box=None), (40.0, 12.0))
    _, rep = world_fit.fit_moves(DOJO, {'tiles': ['.' * 60] * 30}, {}, 'saffron', log=lambda *a: None,
                                 entry_list=[dict(ENTRY, at=(27.0, 21.0), cells=[(27, 21)])], limit=imp.PAIR_REACH, spare=[row])
    assert rep['unmatched_tiles'] == [[27.0, 21.0]] and not rep['paired']


def test_a_spare_doors_box_keeps_no_other_group_of_the_model():
    # Saffron: Silph Co.'s door (town011_door02, 5.3 cells south of its entry (33, 30)) and its groups (x 28.3..37.3), and the group of every
    # house of the town (x 9..57, z 13..50, two drawn doors in it) whose middle lies in Silph Co.'s box. That group has no door of its own:
    # it is not drawn (gone), as when Silph Co. had no door, and not kept by the spare door's box.
    silph = part(15, 'town011_00_obj/yamabuki_buil/yamabuki_body', (28.3, 37.3, 24.6, 35.9))
    houses = part(87, 'town011_00_obj/area07_minka/minka_wall', (9.1, 57.4, 13.2, 50.5))
    drawn = part(40, 'town011_00_obj/com_doorway03/doorway_01', (19.6, 20.4, 19.8, 20.0))
    other = part(41, 'town011_00_obj/com_doorway04/doorway_01', (49.6, 50.4, 39.8, 40.0))
    door02 = dict(DOOR03, node='town011_door02', centre=(32.74, 35.30), bbox=(32.24, 33.24, 35.2, 35.4), instance=1,
                  building_box=(28.3, 37.3, 24.6, 35.9))
    ents = [dict(ENTRY, at=(33.0, 30.0), cells=[(33, 30)], map='silph_co_1f'), dict(ENTRY, at=(20.0, 20.0), cells=[(20, 20)], map='house_a'),
            dict(ENTRY, at=(50.0, 40.0), cells=[(50, 40)], map='house_b')]
    _, rep = world_fit.fit_moves([silph, houses, drawn, other], {'tiles': ['.' * 70] * 60}, {}, 'saffron', log=lambda *a: None, entry_list=ents,
                                 limit=imp.PAIR_REACH, spare=[door02])
    assert sorted(t for _, t in rep['paired']) == [(20.0, 20.0), (33.0, 30.0), (50.0, 40.0)], rep['paired']
    gone_groups = {g for g, _ in rep['gone_parts']}
    assert 87 in gone_groups and 15 not in gone_groups, gone_groups


class Models:
    """A model whose zone sets two doors: one in its doorway frame (paired, never spare), one with no frame (the Dojo's)."""

    def boxes(self, rec):
        return [dict(key=(30, 0), kind='building', path='town011_00_obj/bldg_kakutou/kakutou_body', bbox=(37.0, 42.6, 9.0, 12.4))]

    def door_instances_of_model(self, name):
        return [dict(model='town011_door01', x=10.0, y=0.0, z=5.0, rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0)),
                dict(model='town011_door03', x=4100.0, y=0.0, z=2699.0, rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0)),
                dict(model='town011_door03', x=900.0, y=0.0, z=900.0, rot=(0.0, 1.5, 0.0), scale=(1.0, 1.0, 1.0))]

    def door_model(self, mid, name):
        return dict(centre_x=0.0, bounds=[[-50.0, 0.0, -10.0], [50.0, 200.0, 0.0]], unit=imp.SCALE)


class Town:
    """Saffron's Gym and Fighting Dojo side by side in one model, as the model names them: the Gym's parts under bldg_gym (its doorway among
    them), the Dojo's under bldg_kakutou, their walls touching at x 42.6. The Dojo's door is one Let's Go sets with no doorway (no parts)."""
    BOXES = [dict(key=(10, 0), kind='building', path='town011_00_obj/bldg_gym/gym_body', bbox=(42.6, 49.0, 8.0, 12.0)),
             dict(key=(11, 0), kind='door', path='town011_00_obj/bldg_gym/gym_door', bbox=(45.5, 46.5, 11.9, 12.0)),
             dict(key=(30, 0), kind='building', path='town011_00_obj/bldg_kakutou/kakutou_body', bbox=(37.0, 42.6, 9.0, 12.0)),
             dict(key=(31, 0), kind='building', path='town011_00_obj/bldg_kakutou/kakutou_roof', bbox=(36.8, 42.4, 8.8, 12.4))]

    def __init__(self, apart=0.0):
        self.apart = apart      # how far the Dojo stands west of the Gym (cells): 0, they touch

    def boxes(self, rec):
        out = []
        for b in self.BOXES:
            x0, x1, z0, z1 = b['bbox']
            dx = -self.apart if 'kakutou' in b['path'] else 0.0
            out.append(dict(b, bbox=(x0 + dx, x1 + dx, z0, z1)))
        return out


GYM_DOOR = dict(node='doorway_01_gym', centre=(46.0, 11.95), bbox=(45.5, 46.5, 11.9, 12.0), opening='down', parts=[(11, 0)])
GYM_ENTRY = dict(at=(46.0, 12.0), cells=[(46, 12)], kind='gym', map='saffron_gym')
DOJO_DOOR = dict(DOOR03, bbox=(39.75, 40.75, 12.0, 12.3))


def joined(models, fits):
    imp._BUILDINGS.clear()
    rec = dict(name='town011_00', doors=[GYM_DOOR])
    said = []
    out = imp.join_split_buildings(models, [(GYM_ENTRY, rec, GYM_DOOR), (ENTRY, rec, DOJO_DOOR)], lambda r, d, e: fits, said.append)
    return rec, out, said


def test_a_building_split_off_that_fits_at_no_scale_stays_with_the_building_that_carried_it():
    # The node rule alone: the Gym is its own parts, the Dojo its own.
    rec, out, _ = joined(Town(), True)
    assert out == {} and not rec.get('joined'), 'a Dojo that fits at its entry is its own building'
    assert imp.building_of(Town(), rec, GYM_DOOR) == {(10, 0), (11, 0)}
    assert imp.building_of(Town(), rec, DOJO_DOOR) == {(30, 0), (31, 0)}
    # D-1125: it fits at no scale, so it stays with the Gym, whose parts its walls touch, and the Gym's building draws its entry.
    rec, out, said = joined(Town(), False)
    assert rec['joined'] == {'town011_00_obj/bldg_kakutou'}
    assert out == {imp.door_key(rec, DOJO_DOOR): (GYM_ENTRY, GYM_DOOR)}, out
    assert imp.building_of(Town(), rec, GYM_DOOR) == {(10, 0), (11, 0), (30, 0), (31, 0)}
    assert imp.building_of(Town(), rec, DOJO_DOOR) == {(30, 0), (31, 0)}, 'its own door still finds it (the entry it is drawn for)'
    assert 'stays with the building of entry (46.0, 12.0)' in said[0], said


def test_a_building_split_off_that_no_other_building_carried_keeps_todays_outcome():
    # Three cells apart, the Gym never carried the Dojo: nothing is joined, the entry keeps the outcome it has (a stand-in).
    rec, out, said = joined(Town(apart=3.0), False)
    assert out == {} and not rec.get('joined') and 'no other door of town011_00 carries it' in said[0], said
    assert imp.building_of(Town(apart=3.0), rec, GYM_DOOR) == {(10, 0), (11, 0)}
    # A door that is one of the model's doorway frames (its own parts) is never joined: its building was its own before the node rule too.
    imp._BUILDINGS.clear()
    rec = dict(name='town011_00', doors=[GYM_DOOR])
    framed = dict(DOJO_DOOR, instance=None, parts=[(30, 0)])
    assert imp.join_split_buildings(Town(), [(GYM_ENTRY, rec, GYM_DOOR), (ENTRY, rec, framed)], lambda r, d, e: False, lambda m: None) == {}


def test_instance_doors_are_the_frameless_unturned_instances_in_cells():
    rec = dict(name='town011_00', root=(-0.75, -14.75), doors=[dict(opening='down', centre=(-0.75 + 0.1, -14.75 + 0.04),
                                                                  bbox=(-0.75 - 0.4, -0.75 + 0.6, -14.75 + 0.0, -14.75 + 0.06))])
    got = imp.instance_doors(Models(), 'saffron', rec, log=lambda *a: None)
    assert [(d['node'], d['instance'], d['opening'], d['parts']) for d in got] == [('town011_door03', 1, 'down', [])], got
    (cx, cz), box = got[0]['centre'], got[0]['bbox']
    assert abs(cx - 40.25) < 1e-6 and abs(box[3] - 12.24) < 1e-6 and abs(box[2] - 12.14) < 1e-6, got[0]
    assert got[0]['building_box'] == (37.0, 42.6, 9.0, 12.4), 'the box of the building round it: the Dojo'


def test_saffrons_dojo_is_lets_gos_own_with_no_stand_in_over_it():
    # The census of an import (FIRERED_LETSGO_ASSETS: the folder that holds letsgo\scenery.json), skipped without one: at the Dojo's entry
    # (40, 12) the building is Let's Go's own Dojo by its door town011_door03, drawn (bldg_kakutou's triangles stand round the entry's
    # face), and no stand-in stands there or draws over it. 0.20.5's import fails it (a town004_00 house stood in over the Dojo), and so does
    # the import of the node rule and instance doors alone (the Dojo fits at no scale: its porch roof, 1.9 up, over (40, 13), the cell in front
    # of its door; a town004_00 house with the Bike Shop sign stood in). By D-1125 (join_split_buildings) the Dojo stays with the Gym's
    # building, as in 0.20.5, and that building draws the entry: its record is the shared one of its own door.
    import json
    import pytest
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets or not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')):
        pytest.skip('no import named (FIRERED_LETSGO_ASSETS)')
    root = os.path.join(assets, 'letsgo')
    entry = json.load(open(os.path.join(root, 'scenery.json'), encoding='utf-8'))['saffron']
    at = [b for b in entry['fit']['buildings'] if [float(c) for c in b['tile']] == [40.0, 12.0]]
    assert [(b['model'], b['door'], b['own']) for b in at] == [('town011_00', 'town011_door03', True)], at
    assert not any('bikeshop' in p for scene in entry['scenes'] for p, _, _ in
                   world_fit.glb_triangles(os.path.join(root, os.path.basename(scene['path'])), materials=True)), 'no Bike Shop sign in Saffron'
    assert [40.0, 12.0] not in [[float(c) for c in s['tile']] for s in entry['fit'].get('standins', [])], entry['fit'].get('standins')
    dojo, others = [], []
    for scene in entry['scenes']:
        for path, _, tri in world_fit.glb_triangles(os.path.join(root, os.path.basename(scene['path'])), materials=True):
            (dojo if 'bldg_kakutou' in path else others).append((path, tri))
    assert dojo, "Let's Go's Dojo is drawn"
    xs = [v[0] for _, t in dojo for v in t]
    zs = [v[2] for _, t in dojo for v in t]
    box = (min(xs), max(xs), min(zs), max(zs))
    assert box[0] < 40.0 < box[1] and box[2] < 12.0 < box[3] + 0.5, box
    over = [p for p, t in others if 'town004_00_obj' in p and box[0] < sum(v[0] for v in t) / 3 < box[1] and box[2] < sum(v[2] for v in t) / 3 < box[3]]
    assert not over, 'a stand-in house draws over the Dojo: %s' % sorted(set(over))[:5]


class Terrace:
    """Saffron's houses side by side under ONE node (town011_00_obj/area07_minka/area07_minka03: 2357 parts), their walls touching, three doors Let's Go sets with no doorway."""
    def boxes(self, rec):
        return [dict(key=(g, 0), kind='building', path='town011_00_obj/area07_minka/area07_minka03', bbox=(6.0 * (g - 1), 6.0 * g, 0.0, 4.0)) for g in (1, 2, 3)]


def terrace_door(x):
    return dict(centre=(x, 3.95), bbox=(x - 0.5, x + 0.5, 3.9, 4.0), opening='down', found=False, node='town011_door01', kind=None, parts=[], instance=0)


def test_a_terrace_under_one_node_is_cut_between_the_doors_set_in_it():
    doors = [terrace_door(3.0), terrace_door(9.0), terrace_door(15.0)]
    imp._BUILDINGS.clear()
    rec = dict(name='town011_00', doors=[])
    assert imp.building_of(Terrace(), rec, doors[1]) == {(1, 0), (2, 0), (3, 0)}, 'no instance doors known: the whole terrace (the cut needs them)'
    imp._BUILDINGS.clear()
    rec = dict(name='town011_00', doors=[], instance_doors=doors)
    assert [sorted(imp.building_of(Terrace(), rec, d)) for d in doors] == [[(1, 0)], [(2, 0)], [(3, 0)]], 'a house each, by the nearest door'
