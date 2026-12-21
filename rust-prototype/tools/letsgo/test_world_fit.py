"""own-buildings (1.3.1, OWN-BUILDINGS-1221 OB-2, OB-3, OB-4 i): an entry no door pairs takes the nearest building of the map's own model that no door holds,
by the gap between its cell and the building's box; the building's door is its own door node (however far) or the middle of the front of its walls.
No game files: made-up parts."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import world_fit  # noqa: E402
import scenery_kinds  # noqa: E402

WALL = 'bldg_pc_wall01_com'
FM = {'tiles': ['.' * 30] * 24}


def part(group, path, box, y=2.5, first=0):
    x0, x1, z0, z1 = box
    verts = [(x0, 0.0, z0), (x1, 0.0, z0), (x1, y, z1), (x0, y, z1), (x0, 0.0, z1), (x1, 0.0, z1)]
    return dict(group=group, first=first, path=path, mats=[WALL], verts=verts, centre=((x0 + x1) / 2, (z0 + z1) / 2))


def entry(at, kind='house', arrow=None):
    return dict(at=at, cells=[at], kind=kind, map='x', arrow=arrow)


def fit(parts, entries, **kw):
    return world_fit.fit_moves(parts, FM, {}, 'test', log=lambda *a: None, entry_list=entries, limit=8.0, own_buildings=True, **kw)


MANSION = lambda: [part(1, 'town009_00_obj/p_yashiki/base', (4.0, 12.0, 0.0, 6.0)), part(2, 'town009_00_obj/p_yashiki/roof', (4.5, 11.5, 0.0, 5.5))]
LAB = lambda: [part(3, 'town009_00_obj/town009_lab/wall', (2.0, 7.0, 14.0, 18.0)), part(4, 'town009_00_obj/town009_lab/town009_00_doorway', (5.5, 6.5, 17.5, 17.9))]


def test_entry_with_no_door_takes_the_nearest_unpaired_building_by_its_box():
    """The Mansion's shape: no door part anywhere in it, the entry (8, 3) inside its box."""
    parts = MANSION()
    shift, rep = fit(parts, [entry((8, 3))])
    assert [(o['tile'], o['groups']) for o in rep['own_buildings']] == [([8, 3], [1, 2])], rep
    assert not rep['unmatched_tiles'] and not rep['buildings_without_door'] and not rep['gone_parts'], 'no stand-in and no group dropped'
    assert shift(parts[0]) == shift(parts[1]) != (0.0, 0.0), 'the whole building moves with its door'


def test_two_entries_two_buildings_nearest_first_one_to_one():
    """The Mansion (box holds (8, 3), gap 0) and the Lab (its box 4.6 from (8, 9), its door node 8.6 away: past the reach of 8) against two entries."""
    parts = MANSION() + LAB()
    shift, rep = fit(parts, [entry((8, 3)), entry((8, 9))])
    taken = {tuple(o['tile']): o['groups'] for o in rep['own_buildings']}
    assert taken == {(8, 3): [1, 2], (8, 9): [3]}, rep['own_buildings']
    lab = [o for o in rep['own_buildings'] if o['tile'] == [8, 9]][0]
    assert lab['door'] == 'town009_00_doorway', 'the Lab sets its own door node, however far'
    assert not rep['unmatched_doors'] and not rep['gone_parts']


def test_front_middle_door_is_the_door_nodes_x():
    """A walled box with a porch: the rule's door (middle of the front of the walls on the south side) is where a door part would stand, within 0.05."""
    walls = part(1, 'town009_00_obj/b/wall', (10.0, 15.0, 0.0, 4.0), y=3.0)
    porch = part(2, 'town009_00_obj/b/porch', (11.5, 13.5, 4.0, 5.0), y=0.3)      # steps in front: not walls (higher than 1.5? no, lower: within the band's reach)
    door = world_fit.front_door(walls['verts'], 'down')
    assert abs(door['centre'][0] - 12.5) < 0.05 and door['opening'] == 'down'
    assert abs(door['bbox'][3] - 4.0) < 0.05
    assert abs(world_fit.door_face(door)[0] - 12.5) < 0.05
    assert porch['verts']


def test_no_building_within_the_reach_is_left_to_the_stand_in():
    parts = [part(1, 'town009_00_obj/b/wall', (22.0, 26.0, 0.0, 4.0))]
    shift, rep = fit(parts, [entry((2, 20))])
    assert not rep['own_buildings'] and rep['unmatched_tiles'] == [[2, 20]]


def test_a_building_a_door_holds_is_no_ones_to_take():
    parts = [part(1, 'town009_00_obj/b/wall', (10.0, 15.0, 0.0, 4.0)), part(2, 'town009_00_obj/b/town009_00_doorway', (12.0, 13.0, 4.0, 4.4))]
    shift, rep = fit(parts, [entry((12, 7)), entry((12, 2))])
    assert [o['tile'] for o in rep['own_buildings']] == [], 'the building has its door paired with (12, 7); (12, 2) gets no second building out of it'


def test_hut_door_takes_a_hut_entry_and_no_gate_entry():
    """OB-4 (i): the door of a hut of the Underground Path (`gate02_entrance`) is of kind hut, not gate: a hut entry takes it; a gate entry never does, and
    a hut entry never takes a gate's door."""
    hut = [part(1, 'road008_00_obj/bldg_gate02/body', (4.0, 8.0, 0.0, 4.0)), part(2, 'road008_00_obj/bldg_gate02/gate02_entrance', (5.5, 6.5, 4.0, 4.4))]
    assert scenery_kinds.door_kind('gate02_entrance') == 'hut' and scenery_kinds.door_kind('bldg_gate02') == 'hut'
    assert scenery_kinds.door_kind('route5_gate_entrance') == 'gate'
    _, rep = fit(hut, [entry((6, 6), kind='hut')])
    assert [(d['node'], t) for d, t in rep['paired']] == [('gate02_entrance', (6.0, 6.0))], rep['paired']
    _, rep2 = fit(hut, [entry((6, 6), kind='gate')])
    assert not rep2['paired'], 'a gate entry never takes the hut door'
    gate = [part(1, 'road008_00_obj/bldg_gate/body', (4.0, 8.0, 0.0, 4.0)), part(2, 'road008_00_obj/bldg_gate/gate_entrance', (5.5, 6.5, 4.0, 4.4))]
    _, rep3 = fit(gate, [entry((6, 6), kind='hut')])
    assert not rep3['paired'], 'a hut entry never takes a gate door'


def test_a_town_of_touching_houses_is_no_building_and_a_gate_entry_is_left_to_the_second_change():
    """Saffron: forty houses side by side are one box 41 x 48 (no building: D-1126a's (22, 14) stays a stand-in); a gate's entry takes no building here."""
    row = [part(g, 'town011_00_obj/area07_minka/h%d' % g, (2.0 + 5 * g, 7.0 + 5 * g, 2.0, 6.0)) for g in range(6)]
    _, rep = fit(row, [entry((8, 8))])
    assert not rep['own_buildings'] and rep['unmatched_tiles'] == [[8, 8]], rep['own_buildings']
    _, rep2 = fit(MANSION(), [entry((8, 3), kind='gate')])
    assert not rep2['own_buildings'], 'OB-2 asks no building for a gate entry in this change'


def test_a_small_prop_is_no_building_for_an_entry_to_take():
    """Saffron's (22, 14): the only unclaimed thing near it is a 1 x 0.9 part, which is no house (D-1126a: its stand-in stays)."""
    _, rep = fit([part(1, 'town011_00_obj/area07_minka/x', (21.2, 22.2, 11.1, 12.0))], [entry((22, 14))])
    assert not rep['own_buildings'] and rep['unmatched_tiles'] == [[22, 14]]


def test_a_building_is_drawn_whole_or_not_at_all():
    """OB-7: a tower whose back parts have their middle beyond the map's edge and whose node holds ivy of kind ground: the building goes as one set (its parts and
    the ivy under its node), and the set's middle is asked of the map, not each part's."""
    tower = [part(1, 'town009_00_obj/tower/front', (4.0, 8.0, 0.0, 3.0)), part(2, 'town009_00_obj/tower/back', (4.0, 8.0, -9.0, 0.0))]
    ivy = dict(part(3, 'town009_00_obj/tower/kusa01', (4.0, 8.0, -2.0, 2.0)), mats=['kusa01_ground'])
    _, rep = world_fit.fit_moves(tower + [ivy], FM, {}, 'test', log=lambda *a: None, entry_list=[], limit=8.0, own_buildings=True)
    assert len(rep['gone_buildings']) == 1, rep['gone_buildings']
    keys = {tuple(k) for k in rep['gone_buildings'][0]['keys']}
    assert keys == {(1, 0), (2, 0), (3, 0)}, 'every part of the building and the ivy under its node'
    assert (3, 0) not in {tuple(k) for k in rep['gone_parts']}, 'the importer reads gone_buildings; gone_parts stays as the fit has always listed it'
    assert rep['gone_buildings'][0]['box'][2] == -9.0 and rep['gone_buildings'][0]['box'][3] == 3.0, 'one box, so one middle for the map to judge'


def test_a_gate_entry_takes_the_gate_house_of_its_own_model_and_no_other_building():
    """Saffron's four gate houses (node `iriguti`): a gate's entry takes the one at it; a house that is no gate house is never a gate's (another route's gate stays a stand-in)."""
    gate = [part(1, 'town011_00_obj/iriguti/wall', (2.0, 8.0, 25.0, 30.0)), part(2, 'town011_00_obj/iriguti/roof', (2.5, 7.5, 25.5, 29.5))]
    shift, rep = fit(gate, [entry((8, 27), kind='gate')])
    assert [(o['tile'], o['groups']) for o in rep['own_buildings']] == [([8, 27], [1, 2])], rep['own_buildings']
    house = [part(1, 'town011_00_obj/area07_minka/h', (2.0, 8.0, 25.0, 30.0)), part(2, 'town011_00_obj/area07_minka/r', (2.5, 7.5, 25.5, 29.5))]
    _, rep2 = fit(house, [entry((8, 27), kind='gate')])
    assert not rep2['own_buildings'] and rep2['unmatched_tiles'] == [[8, 27]], 'a house is no gate house'


def test_an_entry_in_a_row_of_houses_that_is_one_big_group_takes_the_house_row_with_its_door_at_the_entry():
    """Saffron's (27, 21): every house of the town is three groups, so the groups are no building; the cluster of parts (four houses touching, 24 long) is."""
    row = [part(7, 'town011_00_obj/area07_minka/h%d' % i, (6.0 * i, 6.0 * i + 6.0, 20.0, 23.0), first=i) for i in range(4)]
    far = part(7, 'town011_00_obj/area07_minka/far', (40.0, 46.0, 40.0, 44.0), first=9)      # another house of the same group, far off: makes the group a town
    shift, rep = fit(row + [far], [entry((9, 21))])
    taken = [o for o in rep['own_buildings'] if o['tile'] == [9, 21]]
    assert taken, rep['own_buildings']
    assert abs(taken[0]['at'][0] - 9.0) <= 1.0, 'the door is at the entry\'s own house, not the row\'s middle (12): %s' % (taken[0]['at'],)
    assert taken[0]['groups'] == [] and str(taken[0]['door']).startswith('own_building:row'), taken[0]


def test_a_row_of_houses_that_holds_a_door_an_entry_took_is_not_taken_again():
    row = [part(7, 'town011_00_obj/area07_minka/h%d' % i, (6.0 * i, 6.0 * i + 6.0, 20.0, 23.0), first=i) for i in range(4)]
    far = part(7, 'town011_00_obj/area07_minka/far', (40.0, 46.0, 40.0, 44.0), first=9)
    door = part(9, 'town011_00_obj/area07_minka/town009_00_doorway', (11.5, 12.5, 23.0, 23.4), first=0)
    _, rep = fit(row + [far, door], [entry((12, 24)), entry((9, 21))])
    assert [o['tile'] for o in rep['own_buildings']] == [], 'the row has its door: the entry (12, 24) takes that door and (9, 21) no second building out of the row'


def test_every_group_of_a_building_an_entry_took_moves_with_it_when_its_front_lies_beyond_their_boxes():
    """Cinnabar's Mansion: the door the rule sets is on the front of the lowest parts, and a porch group reaches 1.4 past the walls' boxes, so the door is more than
    0.6 from the box of the body groups. The building is the groups the entry took: all of them are its own, none is left where it is, none is gone."""
    body = part(1, 'town009_00_obj/p_yashiki/base', (4.0, 12.0, 0.0, 6.0))
    roof = part(2, 'town009_00_obj/p_yashiki/roof', (4.5, 11.5, 0.0, 5.5))
    porch = part(3, 'town009_00_obj/p_yashiki/porch', (7.0, 9.0, 6.0, 7.4), y=0.3)
    parts = [body, roof, porch]
    shift, rep = fit(parts, [entry((8, 3))])
    assert [(o['tile'], o['groups']) for o in rep['own_buildings']] == [([8, 3], [1, 2, 3])], rep['own_buildings']
    assert not rep['buildings_without_door'] and not rep['gone_parts'] and not rep['gone_buildings'], (rep['buildings_without_door'], rep['gone_parts'])
    assert shift(body) == shift(roof) == shift(porch) != (0.0, 0.0), 'the whole building moves with its door'
    assert {tuple(k) for k in rep['placed_parts']} == {(1, 0), (2, 0), (3, 0)}, 'and every group of it is a placed part'


def _tower():
    """A made-up tower the shape of Lavender's: a body whose box holds the drawn doorway, and a wing that touches the body's side but lies outside the body's box and
    beyond the doorway's reach. (A storey inside the body's box moves with it already: the building's rectangle takes every part in it.)"""
    body = part(1, 'town005_00_obj/p_tower/base', (14.5, 21.5, 0.0, 6.6), y=4.0)
    wing = part(2, 'town005_00_obj/p_tower/wing', (21.6, 25.0, 0.0, 5.0), y=17.0)
    door = part(9, 'town005_00_obj/p_tower/town005_00_doorway', (17.5, 18.5, 6.3, 6.7), y=2.0)
    return body, wing, door


def test_attach_groups_joins_a_group_that_touches_exactly_one_building_and_leaves_a_row_alone():
    groups = {1: [(0, 0, 0), (4, 0, 4)], 2: [(0, 0, 4.1), (4, 0, 8)], 3: [(10, 0, 0), (14, 0, 4)], 4: [(4.1, 0, 0), (9.9, 0, 4)], 5: [(0, 0, 20), (1, 0, 21)]}
    owner = world_fit.attach_groups({1: 0, 3: 1}, groups)
    assert owner[2] == 0, 'touches only the first building (a gap of 0.1)'
    assert 4 not in owner, 'touches two different buildings: stays where it is'
    assert 5 not in owner, 'touches none'
    chain = world_fit.attach_groups({1: 0}, {1: [(0, 0, 0), (1, 0, 1)], 2: [(1.1, 0, 0), (2, 0, 1)], 3: [(2.2, 0, 0), (3, 0, 1)]})
    assert chain == {1: 0, 2: 0, 3: 0}, 'outwards, storey by storey'


def test_a_wing_that_touches_the_tower_but_lies_outside_its_box_moves_with_it_when_the_rule_is_on():
    """The Lavender Tower's mend (ready, off by default): the wing is held by no door's box and lies outside the body's rectangle, so it stays behind (the building torn in
    two); with `attach` it moves with the body."""
    body, wing, door = _tower()
    shift, rep = fit([body, wing, door], [entry((18, 9))])
    assert shift(body) != (0.0, 0.0) and shift(wing) == (0.0, 0.0), 'today: the body moves to its entry, the wing stays'
    body, wing, door = _tower()
    shift, rep = fit([body, wing, door], [entry((18, 9))], attach=True)
    assert shift(wing) == shift(body) != (0.0, 0.0), 'with the rule: the whole tower moves'
