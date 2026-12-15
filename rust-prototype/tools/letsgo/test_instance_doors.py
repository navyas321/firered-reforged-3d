"""BUG-268a6413: an entry no drawn door pairs takes a door Let's Go sets with no doorway of its own (the zone's door instance no doorway frame
holds: import_letsgo_field.instance_doors), within the same reach, and the building round that door is placed by it. Saffron's Fighting Dojo
(town011_00_obj/bldg_kakutou: body, glass, roof, wall, no doorway node) has its door as the zone's town011_door03 at (40.25, 12.24); with no
door the Dojo's parts left with the entry a stand-in took, and a house stood in for it.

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
DOOR03 = dict(centre=(40.25, 11.95), bbox=(39.75, 40.75, 11.9, 12.0), opening='down', found=False, node='town011_door03', kind=None, parts=[], instance=5)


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


class Models:
    """A model whose zone sets two doors: one in its doorway frame (paired, never spare), one with no frame (the Dojo's)."""
    def door_instances_of_model(self, name):
        return [dict(model='town011_door01', x=10.0, y=0.0, z=5.0, rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0)),
                dict(model='town011_door03', x=4100.0, y=0.0, z=2699.0, rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0)),
                dict(model='town011_door03', x=900.0, y=0.0, z=900.0, rot=(0.0, 1.5, 0.0), scale=(1.0, 1.0, 1.0))]

    def door_model(self, mid, name):
        return dict(centre_x=0.0, bounds=[[-50.0, 0.0, -10.0], [50.0, 200.0, 0.0]], unit=imp.SCALE)


def test_instance_doors_are_the_frameless_unturned_instances_in_cells():
    rec = dict(name='town011_00', root=(-0.75, -14.75), doors=[dict(opening='down', centre=(-0.75 + 0.1, -14.75 + 0.04),
                                                                  bbox=(-0.75 - 0.4, -0.75 + 0.6, -14.75 + 0.0, -14.75 + 0.06))])
    got = imp.instance_doors(Models(), 'saffron', rec, log=lambda *a: None)
    assert [(d['node'], d['instance'], d['opening'], d['parts']) for d in got] == [('town011_door03', 1, 'down', [])], got
    (cx, cz), box = got[0]['centre'], got[0]['bbox']
    assert abs(cx - 40.25) < 1e-6 and abs(box[3] - 12.24) < 1e-6 and abs(box[2] - 12.14) < 1e-6, got[0]
