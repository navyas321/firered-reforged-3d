"""find-building-doors-black-holes: door panels from Let's Go's placement file (door_panels.py).
Hand-made data shaped like the game's: a placement file built here as a flatbuffer (zones, warps, door model path, transform) and the numbers
of Pallet Town's three and Viridian City's five doors read from the game's own placement file. No game file is read.
usage: python test_door_panels.py   (or pytest)
"""
import os
import pytest
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import door_panels as dp  # noqa: E402


class Flat:
    """A flatbuffer made by hand: tables hold 8-byte slots, references are patched once every target has its place."""

    def __init__(self):
        self.b = bytearray(4)
        self.patches = []

    def _at(self, n):
        while len(self.b) % 8:
            self.b.append(0)
        p = len(self.b)
        self.b += bytes(n)
        return p

    def table(self, fields):
        """fields {slot: ('f', float) | ('q', int) | ('ref', target position)}: returns the table's position."""
        slots = max(fields) + 1
        later = []
        v = self._at(4 + 2 * slots)
        t = self._at(4 + 8 * slots)
        struct.pack_into('<HH', self.b, v, 4 + 2 * slots, 4 + 8 * slots)
        struct.pack_into('<i', self.b, t, t - v)
        for k, (kind, val) in fields.items():
            at = t + 4 + 8 * k
            struct.pack_into('<H', self.b, v + 4 + 2 * k, at - t)
            if kind == 'f':
                struct.pack_into('<f', self.b, at, val)
            elif kind == 'q':
                struct.pack_into('<Q', self.b, at, val)
            else:
                later.append((at, val))   # a target is made after the table that holds it: offsets run forward
        for at, val in later:
            self.patches.append((at, val()))
        return t

    def string(self, text):
        raw = text.encode()
        p = self._at(4 + len(raw) + 1)
        struct.pack_into('<I', self.b, p, len(raw))
        self.b[p + 4:p + 4 + len(raw)] = raw
        return p

    def vector(self, targets):
        p = self._at(4 + 4 * len(targets))
        struct.pack_into('<I', self.b, p, len(targets))
        for i, t in enumerate(targets):
            self.patches.append((p + 4 + 4 * i, t()))
        return p

    def done(self, root):
        for at, target in self.patches:
            struct.pack_into('<I', self.b, at, target - at)
        struct.pack_into('<I', self.b, 0, root)
        return bytes(self.b)


def placement(zones):
    """zones: [(zone hash, [(model name, x, y, z)])] as the game's file holds them."""
    f = Flat()

    def warp(name, x, y, z, scale=(1.0, 1.0, 1.0)):
        def make():
            if name is None:      # a warp with no table
                return f.table({5: ('f', 0.0)})
            def wt():
                def tr():
                    fields = {0: ('f', x), 1: ('f', y), 2: ('f', z)}
                    if scale is not None:
                        fields.update({6: ('f', scale[0]), 7: ('f', scale[1]), 8: ('f', scale[2])})
                    return f.table(fields)
                fields = {10: ('ref', lambda: f.string(dp.MODEL_DIR + name + '.gfbmdl'))}
                if x is not None:      # x None: a warp with no transform
                    fields[0] = ('ref', tr)
                return f.table(fields)
            return f.table({0: ('ref', wt)})
        return make

    def zone(h, doors, collision=None):
        """h None: a zone whose row has no name hash (no row at all when there is no collision file either); doors None: a zone with no warps;
        collision: the path of the zone's collision file."""
        def make():
            fields = {}
            if h is not None or collision is not None:
                row = {} if h is None else {1: ('q', h)}
                if collision is not None:
                    row[3] = ('ref', lambda: f.string(collision))
                fields[0] = ('ref', lambda: f.table(row))
            if doors is not None:
                fields[4] = ('ref', lambda: f.vector([warp(*d) for d in doors]))
            return f.table(fields)
        return make
    root = f.table({0: ('ref', lambda: f.vector([zone(*z) for z in zones]))})
    return f.done(root)


def test_the_door_instances_of_a_placement_file_are_read():
    data = placement([(11, [('town001_door01', 1588.0, 0.0, 595.0), ('town001_door02', 2629.0, 0.0, 1285.0), ('town001_cave01', 1.0, 2.0, 3.0)]),
                      (22, [('combldg_pc_door01', 2350.0, 350.0, -5250.0)]), (33, None)])
    got = dp.instances_of(data, {11: 'town001', 22: 'town002', 33: 'other'})
    assert sorted(got) == ['other', 'town001', 'town002']       # a zone with no warps is listed with no door; a warp to a cave names no door
    assert got['other'] == []
    assert [(i['model'], i['x'], i['y'], i['z']) for i in got['town001']] == [('town001_door01', 1588.0, 0.0, 595.0), ('town001_door02', 2629.0, 0.0, 1285.0)]
    assert [(i['model'], i['x'], i['y'], i['z']) for i in got['town002']] == [('combldg_pc_door01', 2350.0, 350.0, -5250.0)]
    assert got['town001'][0]['rot'] == (0.0, 0.0, 0.0) and got['town001'][0]['scale'] == (1.0, 1.0, 1.0)


def raises(fn, text):
    try:
        fn()
    except dp.DoorPanelError as e:
        assert text in str(e), str(e)
    else:
        raise AssertionError('no DoorPanelError for ' + text)


def test_a_placement_that_does_not_say_what_a_door_needs_stops_with_a_name():
    names = {11: 'town001'}
    raises(lambda: dp.instances_of(placement([(11, [('town001_door01', 1.0, 0.0, 2.0, None)])]), names), 'no scale')
    raises(lambda: dp.instances_of(placement([(None, [('town001_door01', 1.0, 0.0, 2.0)])]), names), 'no name hash')
    raises(lambda: dp.instances_of(placement([(0, [('town001_door01', 1.0, 0.0, 2.0)])]), names), 'ZoneNameHashTable')
    raises(lambda: dp.instances_of(placement([(11, [('town001_door01', None, 0.0, 2.0)])]), names), 'no transform')
    raises(lambda: dp.instances_of(placement([(11, [(None, 0.0, 0.0, 0.0)])]), names), 'has no table')
    assert dp.instances_of(placement([(11, [('town001_cave01', None, 0.0, 2.0)])]), names) == {'town001': []}   # a warp that is no door needs no transform
    raises(lambda: dp.instances_of(placement([(99, [('town001_door01', 1.0, 0.0, 2.0)])]), names), 'ZoneNameHashTable')


def frame(x0, x1, z0, z1):
    return dict(opening='down', centre=((x0 + x1) / 2, (z0 + z1) / 2), bbox=(x0, x1, z0, z1))


def inst(model, x, z):
    return dict(model=model, x=x, y=0.0, z=z, rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))


# The game's own numbers (its placement file and the area models' doorway frames' boxes, model units).
PALLET_FRAMES = [frame(1487.8, 1585.8, 504.1, 597.3), frame(2287.0, 2385.0, 504.1, 597.3), frame(2530.0, 2628.0, 1200.4, 1293.6)]
PALLET_DOORS = [inst('town001_door01', 1588.0, 595.0), inst('town001_door01', 2386.0, 595.0), inst('town001_door02', 2629.0, 1285.0)]
VIRIDIAN_FRAMES = [frame(2200.0, 2300.0, -7430.1, -7336.9), frame(2200.0, 2300.0, -6330.1, -6236.9), frame(3184.0, 3316.0, -7532.9, -7420.2),
                   frame(3250.0, 3350.0, -6323.2, -6230.0), frame(2284.0, 2416.0, -5384.5, -5246.4)]
VIRIDIAN_DOORS = [inst('town002_door01', 2300.0, -7338.0), inst('town002_door01', 2300.0, -6238.0), inst('combldg_gym_door01', 3250.0, -7425.0),
                  inst('combldg_shop_door01', 3300.0, -6233.0), inst('combldg_pc_door01', 2350.0, -5250.0)]
# A single door's origin is its right-hand hinge (its middle 50 units to the left); a pair of leaves is centred on it.
CENTRE_X = {'town001_door01': -50.0, 'town001_door02': -50.0, 'town002_door01': -50.0, 'combldg_gym_door01': 0.0, 'combldg_shop_door01': 0.0, 'combldg_pc_door01': 0.0}


def test_every_doorway_frame_has_exactly_one_door_instance_and_no_instance_stands_without_a_frame():
    for town, frames, doors in (('Pallet Town', PALLET_FRAMES, PALLET_DOORS), ('Viridian City', VIRIDIAN_FRAMES, VIRIDIAN_DOORS)):
        pairs, no_instance, no_frame = dp.pair(frames, doors, CENTRE_X)
        print('%s: %d doorway frame(s), %d door instance(s), %d paired' % (town, len(frames), len(doors), len(pairs)))
        assert no_instance == [] and no_frame == []
        assert sorted(pairs) == [(i, i) for i in range(len(frames))]     # frame i holds door i, each by itself (the two houses' doors are not swapped)
    pairs, _, _ = dp.pair(VIRIDIAN_FRAMES, VIRIDIAN_DOORS, CENTRE_X)
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 4} == {'combldg_pc_door01'}    # the Center's frame takes the Center's glass doors
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 2} == {'combldg_gym_door01'}   # the Gym's takes the Gym's
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 3} == {'combldg_shop_door01'}  # the Mart's takes the Mart's


def test_a_door_left_over_on_either_side_is_returned_not_guessed_at():
    pairs, no_instance, no_frame = dp.pair(PALLET_FRAMES, PALLET_DOORS[:2], CENTRE_X)
    assert len(pairs) == 2 and no_instance == [2] and no_frame == []
    pairs, no_instance, no_frame = dp.pair(PALLET_FRAMES[:2], PALLET_DOORS, CENTRE_X)
    assert len(pairs) == 2 and no_instance == [] and no_frame == [2]      # the lab's door is in no frame held: no frame is near enough to take it
    turned = [dict(frame(0.0, 100.0, 0.0, 10.0), opening='left')]
    assert dp.pair(turned, [inst('town001_door01', 50.0, 5.0)], CENTRE_X) == ([], [0], [0])
    # a door in two doorways (its depth reaches both; their boxes do not meet), a doorway holding two doors: none of them is paired
    apart = [frame(0.0, 100.0, 0.0, 10.0), frame(0.0, 100.0, 12.0, 20.0)]
    assert dp.pair(apart, [inst('combldg_pc_door01', 50.0, 8.0)], CENTRE_X, {'combldg_pc_door01': (0.0, 5.0)}) == ([], [0, 1], [0])
    assert dp.pair(apart[:1], [inst('combldg_pc_door01', 30.0, 5.0), inst('combldg_pc_door01', 60.0, 5.0)], CENTRE_X) == ([], [0], [0, 1])
    # two frames whose boxes meet are one doorway: a door in each of them is two doors in one doorway, none paired
    meet = [frame(0.0, 100.0, 0.0, 10.0), frame(0.0, 100.0, 10.0, 20.0)]
    assert dp.pair(meet, [inst('combldg_pc_door01', 50.0, 5.0), inst('combldg_pc_door01', 50.0, 15.0)], CENTRE_X) == ([], [0, 1], [0, 1])


def test_a_doorway_drawn_as_frames_whose_boxes_meet_is_one_doorway_and_its_door_is_the_door_of_each_frame():
    # the Pewter Museum's doorway (town003_00, the game's numbers): doorway_01_museum, the frame its building is drawn by for FireRed's (25, 4),
    # ends at z 466.002 where its surround nibi_m_entrance begins; Let's Go's door (town003_door02, its hinge at x 2500) stands at z 470, in the
    # surround and 4 units in front of the doorway
    museum, surround = frame(2399.999755859375, 2499.999755859375, 372.8185729980469, 466.00201416015625), frame(2395.00244140625, 2505.0, 466.00201416015625, 484.9999694824219)
    door = inst('town003_door02', 2500.0, 470.0)
    centre, depth = {'town003_door02': -50.0}, {'town003_door02': (0.0, 19.9)}
    assert dp.doorways([museum, surround]) == {0: [0, 1]}
    assert dp.pair([museum, surround], [door], centre, depth) == ([(0, 0), (1, 0)], [], [])
    assert dp.pair([museum], [door], centre, depth) == ([], [0], [0]), 'the doorway alone does not hold the door'
    # a frame facing another way is in no doorway; frames apart are doorways of their own; a chain of frames that meet is one
    assert dp.doorways([museum, dict(surround, opening='left')]) == {0: [0]}
    assert dp.doorways([frame(0.0, 10.0, 0.0, 10.0), frame(0.0, 10.0, 20.0, 30.0), frame(0.0, 10.0, 10.0, 20.0)]) == {0: [0, 1, 2]}
    assert dp.doorways([frame(0.0, 10.0, 0.0, 10.0), frame(20.0, 30.0, 0.0, 10.0)]) == {0: [0], 1: [1]}


# The doorways the rule before BUG-b7ca2646 left without their door, the game's own numbers (the area models' frames and the placement file's
# doors, model units; a door model's depth is its z bounds from its origin): (model, frame box, door, its middle's offset, its depth).
LEFT_OUT = {
    # Cinnabar's Gym (FireRed (20, 4)): the box ends at z 12779.76, the Gym's glass doors' face at 12785, their back at 12760.8
    'cinnabar gym': ('town009_00', (2584.041259765625, 2715.958740234375, 12667.06640625, 12779.759765625), inst('combldg_gym_door01', 2650.0, 12785.0), 0.0, (-24.2, 10.0)),
    # a Cinnabar house: the box ends at 13848.95, the door's face at 13859, its back at 13840
    'cinnabar house': ('town009_00', (1137.56884765625, 1262.43115234375, 13731.921875, 13848.9453125), inst('town009_door01', 1200.0, 13859.0), 0.0, (-19.0, 0.0)),
    # the Safari Zone office (Fuchsia (28, 16)): the box ends at 6219.9985, the door's origin at 6220
    'safari zone office': ('town008_00', (16200.0, 16300.0, 6126.81494140625, 6219.99853515625), inst('combldg_shop_door01', 16250.0, 6220.0), 0.0, (-3.3, 8.0)),
    # Route 22's north gate ((8, 5)): its door stands between the gate's doorway (ends at -6540) and its frame (begins at -6530), at -6531
    'route 22 north gate': ('road022_00', (-4440.0, -4060.0, -6530.0, -6400.0), inst('road022_door01', -4250.0, -6531.0), 0.0, (0.0, 15.8)),
}


def test_the_doorways_the_rule_before_left_without_their_door_hold_it_by_its_own_depth():
    for name, (model, box, door, cx, depth) in LEFT_OUT.items():
        pairs = dp.pair([frame(*box)], [door], {door['model']: cx}, {door['model']: depth})
        assert pairs == ([(0, 0)], [], []), name
        assert dp.pair([frame(*box)], [door], {door['model']: cx}) == ([], [0], [0]), name + ': by its origin alone the box misses it'
    # Route 22's gate is drawn as two frames that do not meet (its doorway ends 10 units before its frame begins): the door is in the frame the
    # entry's building is drawn by (area02_road022_build01_door_frame) and in no other
    gate = [frame(-4347.77490234375, -4152.1416015625, -6633.187011718751, -6540.0), frame(-4440.0, -4060.0, -6530.0, -6400.0)]
    assert dp.pair(gate, [inst('road022_door01', -4250.0, -6531.0)], {'road022_door01': 0.0}, {'road022_door01': (0.0, 15.8)}) == ([(1, 0)], [0], [])
    # the nearest door elsewhere is never taken for a frame that holds none
    assert dp.pair(PALLET_FRAMES[:1], [PALLET_DOORS[1]], CENTRE_X) == ([], [0], [0])


def test_a_door_set_turned_stops_with_its_name_and_its_own_scale_is_applied():
    dp.check_rotation(inst('town001_door01', 1.0, 2.0))
    dp.check_rotation(dict(inst('town001_door01', 1.0, 2.0), scale=(1.05, 1.0, 1.0)))       # Route 12's door is scaled 1.05 along x by the game's own data
    raises(lambda: dp.check_rotation(dict(inst('town001_door01', 1.0, 2.0), rot=(0.0, 90.0, 0.0))), 'town001_door01')
    # the middle of a scaled door stands scaled from its hinge: a frame holds it by that middle
    scaled = dict(inst('town001_door01', 1636.0, 595.0), scale=(1.05, 1.0, 1.0))
    assert dp.pair([frame(1487.8, 1585.8, 504.1, 597.3)], [scaled], CENTRE_X) == ([(0, 0)], [], [])      # 1636 - 50 * 1.05 = 1583.5
    assert dp.pair([frame(1487.8, 1585.8, 504.1, 597.3)], [dict(scaled, scale=(1.0, 1.0, 1.0))], CENTRE_X) == ([], [0], [0])      # unscaled the middle is 1586, outside the frame


def test_a_doorway_of_the_importer_is_read_in_the_models_own_units():
    door = dict(opening='down', centre=(30.0, 12.0), bbox=(29.5, 30.5, 11.0, 12.5))
    f = dp.frame_raw(door, (10.0, 2.0, 0.01))
    assert f['opening'] == 'down'
    assert [round(v, 6) for v in f['centre']] == [2000.0, 1000.0]
    assert [round(v, 6) for v in f['bbox']] == [1950.0, 2050.0, 900.0, 1050.0]


def test_an_area_model_is_tied_to_the_zone_whose_row_names_its_collision_file():
    data = placement([(11, None, 'bin/field/model/area02/town001_00_zone.gfbcol'), (22, None, 'bin/field/model/gogo_park/gogo_park_00_zone.gfbcol'),
                      (33, None, 'bin/field/model/area_test/outdoor.gfbcol'), (44, None)])
    real_read, real_names = dp.gfpak.read, dp.zone_names
    dp.gfpak.read = lambda path: [(0, data)]
    dp.zone_names = lambda romfs: {11: 'town001', 22: 'gogo_park01', 33: 'outdoor', 44: 'road012'}
    try:
        assert dp.zone_models('romfs') == {'town001_00': 'town001', 'gogo_park_00': 'gogo_park01'}     # road012's row names no area model here
    finally:
        dp.gfpak.read, dp.zone_names = real_read, real_names


def test_a_part_of_an_area_model_is_in_its_models_zone():
    """BUG-b7ca2646: Route 12 is drawn by road012_00, road012_2_00 and road012_3_00 at one root; the placement file places it as one zone,
    road012, whose row names road012_00's collision file alone (the game's own files). The fishing house, road012_3_00's doorway005_03, holds
    the zone's door town008_door01 (its hinge at 8704, scaled 1.05: its middle at 8655.2) in the game's own numbers."""
    zones = {'road012_00': 'road012', 'road016_2_00': 'road016_2', 'town001_00': 'town001'}
    assert dp.zone_of(zones, 'road012_3_00') == dp.zone_of(zones, 'road012_2_00') == 'road012'
    assert dp.zone_of(zones, 'road016_2_00') == 'road016_2', 'a part named by its own row keeps its own zone'
    assert dp.zone_of(zones, 'town001_00') == 'town001' and dp.zone_of(zones, 'town002_00') is None and dp.zone_of(zones, 'road013_2_00') is None
    fishing_house = frame(8596.091796875, 8706.091796875, 11085.4697265625, 11176.91015625)
    door = dict(inst('town008_door01', 8704.0, 11170.0), scale=(1.0499999523162842, 1.0, 1.0))
    assert dp.pair([fishing_house], [door], {'town008_door01': -46.5}, {'town008_door01': (0.0, 19.2)}) == ([(0, 0)], [], [])


def test_a_zone_row_that_names_a_collision_file_but_has_no_name_hash_stops_the_import_by_name():
    data = placement([(None, None, 'bin/field/model/area02/town001_00_zone.gfbcol')])
    real_read, real_names = dp.gfpak.read, dp.zone_names
    dp.gfpak.read = lambda path: [(0, data)]
    dp.zone_names = lambda romfs: {}
    try:
        with pytest.raises(dp.DoorPanelError, match='the placement zone of town001_00_zone.gfbcol has no name hash'):
            dp.zone_models('romfs')
    finally:
        dp.gfpak.read, dp.zone_names = real_read, real_names


import import_letsgo_field as field  # noqa: E402


class FakeModels:
    """The two things door_panel_entry asks of the models read: a zone's door instances and a door model's file and middle."""

    def __init__(self, insts):
        self.insts = insts

    def door_instances(self, zone):
        return self.insts

    def door_instances_of_model(self, name):
        return self.insts

    def door_model(self, mid, name):
        # a door 100 model units wide about its middle, 200 high, 10 deep, its origin where the model has it (a single door's is its right-hand hinge)
        cx = CENTRE_X[name]
        return dict(file='%s.glb' % name, centre_x=cx, bounds=[[cx - 50.0, 0.0, -5.0], [cx + 50.0, 200.0, 5.0]], unit=0.01)


def door_fm(normal=(), sliding=(), table=True, w=40, h=40, cave=()):
    """A made room's world data: metatile 61 (0x3d, METATILE_General_Door) at each `normal` cell, 98 (0x62, the sliding single door) at each
    `sliding` cell, metatile 1 elsewhere; each door cell is MB_WARP_DOOR (0x69), every other cell MB_NORMAL; a `cave` cell has the door metatile
    61 and MB_CAVE_DOOR (0x60), as Cerulean's bike shop has a metatile of the table on a cave door; `door_metatiles` a made table (not
    FireRed's: the real one is checked by the test below)."""
    cells = [1] * (w * h)
    behaviors = [0] * (w * h)
    for x, z in normal:
        cells[z * w + x] = 61 | (3 << 10)      # the other bits of a cell (its collision, its height) are not the metatile's
        behaviors[z * w + x] = dp.MB_WARP_DOOR
    for x, z in sliding:
        cells[z * w + x] = 98
        behaviors[z * w + x] = dp.MB_WARP_DOOR
    for x, z in cave:
        cells[z * w + x] = 61
        behaviors[z * w + x] = 0x60
    fm = dict(id='town', tiles=['.' * w] * h, cells=cells, behaviors=behaviors)
    if table:
        fm['door_metatiles'] = dict(normal=[61, 678], sliding=[98, 347])
    return fm


def test_every_map_carries_firereds_door_table_exactly():
    """FireRed's sDoorGraphics (src/field_door.c, 32 rows: 19 DOOR_SOUND_NORMAL, 13 DOOR_SOUND_SLIDING) as the importer wrote it into the game's
    data (world.json, made from the decomp before this test runs): the exact metatile numbers of each sound, on every map."""
    import json
    import game_data
    proto = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    with open(game_data.data_file('world.json', proto), encoding='utf-8') as f:
        maps = json.load(f)['maps']
    want = dict(normal=[61, 641, 644, 663, 664, 665, 666, 670, 674, 675, 684, 685, 687, 697, 703, 718, 737, 747, 780],
                sliding=[98, 347, 653, 660, 662, 667, 683, 700, 707, 722, 734, 738, 854])
    assert maps
    for m in maps:
        assert m['door_metatiles'] == want, m['id']


def importer_door(i, fr, kind='house'):
    """The importer's own door of a model read with root (0, 0, 0.01): in cells."""
    x0, x1, z0, z1 = [v * 0.01 for v in fr['bbox']]
    return dict(node='door%d' % i, centre=((x0 + x1) / 2, (z0 + z1) / 2), bbox=(x0, x1, z0, z1), opening='down', kind=kind)


class merging:
    """glb_merge.merge replaced by a function that records what it is asked to merge (the pictures of the doors are read from the game's own files)."""

    def __init__(self, seen):
        self.seen = seen

    def __enter__(self):
        self.real = field.glb_merge.merge

        def merge(sources, path):
            self.seen.update(sources=sources)
            open(path, 'wb').write(b'glb')
            # as the real one numbers them: each point is two nodes (the door's own, then the `fill` that holds it)
            nodes, n = [], 0
            for _, points in sources:
                nodes.append([n + 2 * i + 1 for i in range(len(points))])
                n += 2 * len(points)
            return nodes
        field.glb_merge.merge = merge

    def __exit__(self, *a):
        field.glb_merge.merge = self.real


def run_entry(name, frames, doors, monkeypatch_log):
    rec = dict(name=name, root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(frames)])
    seen = {}
    with merging(seen):
        import tempfile
        with tempfile.TemporaryDirectory() as out:
            cells = [(3 + 2 * i, 4) for i in range(len(rec['doors']))]
            jobs = [(rec, d, (10.0, 20.0, 0.01), 0.5, None, (cells[i],)) for i, d in enumerate(rec['doors'])]
            return field.door_panel_entry('town', jobs, FakeModels(doors), out, monkeypatch_log.append, door_fm(normal=cells)), seen


def test_every_drawn_doorway_of_pallet_and_viridian_gets_its_panel_through_the_one_function():
    for town, name, frames, doors in (('Pallet Town', 'town001_00', PALLET_FRAMES, PALLET_DOORS), ('Viridian City', 'town002_00', VIRIDIAN_FRAMES, VIRIDIAN_DOORS)):
        log = []
        (scene, rep), seen = run_entry(name, frames, doors, log)
        print(town, log[-1])
        assert rep['paired'] == len(frames) == len(doors) and rep['frames_without'] == [] and rep['instances_without'] == [] and rep['not_drawn'] == []
        # the transform of the building: cell = (10, 20) + 0.01 * unit, height 0.01 * unit + 0.5; each door model's file holds its own doors' points
        want = {}
        for d in doors:
            want.setdefault('%s.glb' % d['model'], []).append((10.0 + 0.01 * d['x'], round(0.01 * d['y'] + 0.5, 3), 20.0 + 0.01 * d['z'], (1.0, 1.0, 1.0)))
        assert {path: sorted(pts) for path, pts in seen['sources']} == {path: sorted(pts) for path, pts in want.items()}


def test_an_entry_on_a_building_placed_for_another_gets_its_own_panel_and_every_entry_exactly_one():
    """The wiring import_map has for a made room: one placement per building drawn (meet_jobs), an entry whose own door is on that building
    takes shared_panel_job; panel_jobs(meet_jobs + shared) gives one job per entry's door, and door_panel_entry sets one panel each."""
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    pl = dict(scale=1.0, src=(0.5, 0.5), dst=(11.0, 22.0), dy=0.0, keep={(1, 0), (2, 0)})
    first = dict(at=(3, 4), cells=[(3, 4)], kind='house')
    second = dict(at=(5, 4), cells=[(5, 4)], kind='house')
    meet_jobs = [(pl, rec, first, rec['doors'][0])]
    shared = [field.shared_panel_job(meet_jobs, (rec, rec['doors'][1]), {(2, 0)}, 'town', second)]
    jobs = field.panel_jobs(meet_jobs + shared)
    assert [j[1]['node'] for j in jobs] == ['door0', 'door1'], 'one job per entry, each its own door'
    log, seen = [], {}
    with merging(seen):
        import tempfile
        with tempfile.TemporaryDirectory() as out:
            _, rep = field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS), out, log.append, door_fm(normal=[(3, 4), (5, 4)]))
    assert rep['paired'] == 2
    # each entry's door once, at its own place: the building moved from (0.5, 0.5) to (11, 22), the door's cell 0.01 * its units, height 0
    assert [(path, sorted((round(x, 6), y, round(z, 6), k) for x, y, z, k in pts)) for path, pts in seen['sources']] == [
        ('town001_door01.glb', [(26.38, 0.0, 27.45, (1.0, 1.0, 1.0)), (34.36, 0.0, 27.45, (1.0, 1.0, 1.0))])], 'two panels in all, none doubled'


def test_a_door_given_two_panels_at_one_place_stops_the_import_by_name():
    import pytest
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    job = (rec, rec['doors'][0], (11.0, 22.0, 1.0), 0.0, None, ((3, 4),))
    with tempfile.TemporaryDirectory() as out:
        with pytest.raises(field.door_panels.DoorPanelError, match=r'town: the door door0 of town001_00 is given two panels'):
            field.door_panel_entry('town', [job, job], FakeModels(PALLET_DOORS), out, [].append, door_fm(normal=[(3, 4)]))


def test_an_entry_on_a_shared_building_with_no_placement_stops_the_import_by_name():
    import pytest
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    with pytest.raises(field.door_panels.DoorPanelError, match=r'town001_00.*\(entry \[5, 4\]\).*no placement'):
        field.shared_panel_job([], (rec, rec['doors'][1]), {(2, 0)}, 'town', dict(at=(5, 4), cells=[(5, 4)], kind='house'))


def test_an_entry_given_in_whole_number_floats_is_a_whole_cell_and_a_fraction_stops_the_import():
    import pytest
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    pl = dict(scale=1.0, src=(0.5, 0.5), dst=(11.0, 22.0), dy=0.0)
    jobs = field.panel_jobs([(pl, rec, dict(at=(3.0, 4.0), cells=[(3.0, 4.0)], kind='house'), rec['doors'][0])])
    assert jobs[0][5] == ((3, 4),) and all(type(c) is int for c in jobs[0][5][0])
    with pytest.raises(field.door_panels.DoorPanelError, match=r'\[3.5, 4.0\].*town001_00.*not a whole cell'):
        field.panel_jobs([(pl, rec, dict(at=(3.5, 4.0), cells=[(3.5, 4.0)], kind='house'), rec['doors'][0])])
    with pytest.raises(field.door_panels.DoorPanelError, match=r'nan.*town001_00.*not a whole cell'):
        field.panel_jobs([(pl, rec, dict(at=(float('nan'), 4.0), cells=[(float('nan'), 4.0)], kind='house'), rec['doors'][0])])


def test_a_building_drawn_at_twice_the_size_gets_its_panels_at_twice_the_size():
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    # the building's model unit (50, 50) from its root stands at (11, 22) in a map: scale 2, so cell = groot + 0.02 * unit
    placed = [(dict(scale=2.0, src=(0.5, 0.5), dst=(11.0, 22.0), dy=0.25), rec, dict(at=(3, 4), cells=[(3, 4)], kind='house'), rec['doors'][0])]
    jobs = field.panel_jobs(placed)
    assert len(jobs) == 1 and jobs[0][0] is rec and jobs[0][1] is rec['doors'][0] and jobs[0][3] == 0.25 and jobs[0][4] is None and jobs[0][5] == ((3, 4),)
    assert [round(v, 6) for v in jobs[0][2]] == [10.0, 21.0, 0.02]
    log, seen = [], {}
    with merging(seen):
        import tempfile
        with tempfile.TemporaryDirectory() as out:
            _, rep = field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS), out, log.append, door_fm(normal=[(3, 4)]))
    assert rep['paired'] == 1
    (path, pts), = seen['sources']
    assert path == 'town001_door01.glb'
    assert [(round(x, 6), y, round(z, 6), k) for x, y, z, k in pts] == [(round(10.0 + 0.02 * 1588.0, 6), 0.25, round(21.0 + 0.02 * 595.0, 6), (2.0, 2.0, 2.0))]


def test_the_released_map_pass_lays_each_panel_by_the_released_fits_own_move():
    import json
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])

    class Models(FakeModels):
        def get(self, area, name, root):
            return rec

    fx, fz = field.world_fit.door_face(rec['doors'][1])
    tile = (3, 4)
    want = field.world_fit.tile_face(tile, 'down')
    move = [round(w - a, 3) for a, w in zip((fx, fz), want)]      # the move that puts the frame's face on the entry tile's south face
    with tempfile.TemporaryDirectory() as out:
        def write(m):
            json.dump({'pallet': dict(scenes=[], fit=dict(doors=[dict(tile=list(tile), opening='down', move=m)]))}, open(os.path.join(out, 'scenery.json'), 'w'))
        seen = {}
        write(move)
        with merging(seen):
            field.add_door_panels(out, 'pallet', Models(PALLET_DOORS), (0.0, 0.0), 'a', 'town001_00', door_fm(normal=[tile]), log=lambda *a: None)
        entry = json.load(open(os.path.join(out, 'scenery.json')))['pallet']
        assert [sc.get('doors') for sc in entry['scenes']] == [True] and entry['fit']['door_panels']['paired'] == 1
        assert [(r['cells'], r['facing'], r['sliding'], r['node'], r['root']) for r in entry['fit']['door_panels']['doors']] == [([[3, 4]], [0, 1], False, 1, 0)], 'the record is written with the scene'
        (path, pts), = seen['sources']
        assert path == 'town001_door01.glb'
        assert [(round(x, 6), y, round(z, 6), k) for x, y, z, k in pts] == [(round(move[0] + 0.01 * 2386.0, 6), 0.0, round(move[1] + 0.01 * 595.0, 6), (1.0, 1.0, 1.0))]
        write([0.5, 0.5])         # a move that puts no frame's face on the entry's: the import stops
        raises(lambda: field.add_door_panels(out, 'pallet', Models(PALLET_DOORS), (0.0, 0.0), 'a', 'town001_00', door_fm(normal=[tile]), log=lambda *a: None), 'doorway frame')


def test_a_map_with_no_panel_keeps_its_manifest_entry_byte_for_byte():
    """A map where FireRed draws no door at any paired doorway gets no door scene and no fit.door_panels: its entry (and so the whole manifest
    file) is what it was without the door work, so Setup's update need not remake it (door_report_kept). A map with panels gets both; a map
    whose door step failed keeps the reason."""
    import json
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])

    class Models(FakeModels):
        def get(self, area, name, root):
            return rec

    fx, fz = field.world_fit.door_face(rec['doors'][1])
    tile = (3, 4)
    move = [round(w - a, 3) for a, w in zip((fx, fz), field.world_fit.tile_face(tile, 'down'))]
    with tempfile.TemporaryDirectory() as out:
        path = os.path.join(out, 'scenery.json')
        json.dump({'route1': dict(scenes=[dict(path='letsgo/route1_0.glb')], fit=dict(doors=[dict(tile=list(tile), opening='down', move=move)]))}, open(path, 'w'), indent=1)
        before = open(path, 'rb').read()
        with merging({}):
            # the entry's cell is a cave door: an entrance FireRed draws open
            field.add_door_panels(out, 'route1', Models(PALLET_DOORS), (0.0, 0.0), 'a', 'town001_00', door_fm(cave=[tile]), log=lambda *a: None)
        assert open(path, 'rb').read() == before, 'no door: the manifest file is not written again'
        assert not os.path.exists(os.path.join(out, 'route1_doors.glb'))
    assert field.door_report_kept(None, dict(paired=0, doors=[])) is False
    assert field.door_report_kept(dict(path='letsgo/x_doors.glb'), dict(paired=1)) is True
    assert field.door_report_kept(None, dict(failed='DoorPanelError: why')) is True


def test_a_map_whose_manifest_already_holds_a_door_scene_stops_the_import_by_name():
    import json
    import tempfile
    with tempfile.TemporaryDirectory() as out:
        json.dump({'pallet': dict(scenes=[dict(doors=True)], fit=dict(doors=[]))}, open(os.path.join(out, 'scenery.json'), 'w'))
        raises(lambda: field.add_door_panels(out, 'pallet', None, (0.0, 0.0), 'a', 'town001_00', door_fm(normal=[(3, 4)]), log=lambda *a: None), 'already holds a door scene')


def test_a_zone_that_is_in_no_row_of_the_placement_file_stops_the_import():
    models = field.Models('no-romfs', 'no-work')
    real = field.door_panels.instances
    field.door_panels.instances = lambda romfs: {'town001': PALLET_DOORS}
    try:
        assert models.door_instances('town001') == PALLET_DOORS
        raises(lambda: models.door_instances('town009'), 'town009')
    finally:
        field.door_panels.instances = real


def test_a_part_of_an_area_model_reads_its_models_door_instances():
    models = field.Models('no-romfs', 'no-work')
    real_zones, real_insts = field.door_panels.zone_models, field.door_panels.instances
    field.door_panels.zone_models = lambda romfs: {'road012_00': 'road012'}
    field.door_panels.instances = lambda romfs: {'road012': PALLET_DOORS[:1]}
    try:
        assert models.door_instances_of_model('road012_3_00') == models.door_instances_of_model('road012_00') == PALLET_DOORS[:1]
        assert models.door_instances_of_model('road013_00') == []
    finally:
        field.door_panels.zone_models, field.door_panels.instances = real_zones, real_insts


def test_a_building_fitted_along_one_axis_has_its_door_fitted_the_same_way():
    """BUG-b7ca2646: a building fitted along one axis (D-595, place_building's `axis`) was listed `not_drawn` and got no panel (Celadon's Dept.
    Store, two houses and hotel, Saffron's Gym and fan club, Route 8's hut, the Safari Zone's Center). Its door is now moved and scaled with it: its
    origin as scene_convert's pin moves the building's own vertex there (gf2glb.apply_shift), its width and depth scaled by the same kx, kz."""
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    pl = dict(scale=0.85, src=(15.368, 5.973), dst=(11.0, 14.5), dy=0.25, axis=(0.9, 1.0), keep={(1, 0)})
    (job,) = field.panel_jobs([(pl, rec, dict(at=(11, 14), cells=[(11, 14)], kind='house'), rec['doors'][0])])
    ux, uz = 15.368 / 0.01, 5.973 / 0.01
    assert job[4] == (0.9, 1.0, ux, uz)
    seen = {}
    with merging(seen), tempfile.TemporaryDirectory() as out:
        scene, rep = field.door_panel_entry('town', [job], FakeModels(PALLET_DOORS), out, [].append, door_fm(normal=[(11, 14)]))
    assert scene is not None and rep['paired'] == 1 and rep['not_drawn'] == [] and [r['cells'] for r in rep['doors']] == [[[11, 14]]]
    (path, (point,)), = seen['sources']
    door = PALLET_DOORS[0]
    (moved,) = field.gf2glb.apply_shift([(door['x'], door['y'], door['z'])], [[0]], 0, {(0, 0): (0.0, 0.0, 0.9, 1.0, ux, uz)})
    sk = job[2][2]
    assert path == 'town001_door01.glb'
    assert [round(v, 9) for v in point[:3]] == [round(job[2][0] + sk * moved[0], 9), round(0.25, 3), round(job[2][1] + sk * moved[2], 9)], 'where the building has it'
    assert [round(v, 9) for v in point[3]] == [round(0.85 * 0.9, 9), 0.85, 0.85], 'scaled as the building is'
    # the record's box is the fitted panel's: 100 units wide about its middle, 0.9 of that wide on the map
    box = rep['doors'][0]['box']
    assert round(box['hi'][0] - box['lo'][0], 3) == round(sk * 0.9 * 100.0, 3) and round(box['hi'][2] - box['lo'][2], 3) == round(sk * 10.0, 3)
    # a building at one scale: the door as before, untouched by any fit
    (job1,) = field.panel_jobs([(dict(pl, axis=(1.0, 1.0)), rec, dict(at=(11, 14), cells=[(11, 14)], kind='house'), rec['doors'][0])])
    assert job1[4] is None and job1[:4] == job[:4]


def test_two_entries_drawn_at_two_frames_of_one_doorway_share_its_one_panel():
    import tempfile
    halves = [frame(1487.8, 1585.8, 504.1, 550.0), frame(1487.8, 1585.8, 550.0, 597.3)]      # one doorway drawn as two frames that meet
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(halves)])
    jobs = [(rec, rec['doors'][i], (10.0, 20.0, 0.01), 0.5, None, (cell,)) for i, cell in enumerate([(3, 4), (4, 4)])]
    seen = {}
    with merging(seen), tempfile.TemporaryDirectory() as out:
        _, rep = field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS[:1]), out, [].append, door_fm(normal=[(3, 4), (4, 4)]))
        assert rep['paired'] == 1 and [(path, len(points)) for path, points in seen['sources']] == [('town001_door01.glb', 1)]
        assert [r['cells'] for r in rep['doors']] == [[[3, 4], [4, 4]]], 'one record, opened from either entry'
        # at two places (two copies of the building) each is a panel of its own
        apart = [jobs[0], (rec, rec['doors'][1], (30.0, 20.0, 0.01), 0.5, None, ((4, 4),))]
        _, rep = field.door_panel_entry('town', apart, FakeModels(PALLET_DOORS[:1]), out, [].append, door_fm(normal=[(3, 4), (4, 4)]))
        assert rep['paired'] == 2 and [r['cells'] for r in rep['doors']] == [[[3, 4]], [[4, 4]]]
        # a sliding and a hinged door of FireRed on one Let's Go door: the import says so
        with pytest.raises(dp.DoorPanelError, match='one door of town001_00 is opened by entries'):
            field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS[:1]), out, [].append, door_fm(normal=[(3, 4)], sliding=[(4, 4)]))


def test_a_door_the_fit_gave_a_building_that_is_on_no_frame_stops_the_import():
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(0, PALLET_FRAMES[0])])
    other = dict(importer_door(0, PALLET_FRAMES[0]), centre=(1.0, 2.0))
    import tempfile
    with tempfile.TemporaryDirectory() as out:
        try:
            field.door_panel_entry('town', [(rec, other, (0.0, 0.0, 0.01), 0.0, None, ((3, 4),))], FakeModels(PALLET_DOORS), out, print, door_fm(normal=[(3, 4)]))
        except dp.DoorPanelError as e:
            assert 'town001_00' in str(e)
        else:
            raise AssertionError('a door on no frame was taken')


def test_a_building_with_no_doorway_of_its_own_has_no_panel_and_the_other_doors_keep_theirs():
    """12-21: Cinnabar's Mansion has no doorway node in Let's Go's town model: the entry takes it by the middle of its front wall (world_fit.own_building_pairs). There is no frame a panel
    could hang in: it gets none, and the map's other doors get theirs (the whole map was not made)."""
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    front = dict(importer_door(0, PALLET_FRAMES[0]), node=field.world_fit.MADE_FRONT + '82,83', centre=(1.0, 2.0))
    cells = [(3 + 2 * i, 4) for i in range(len(rec['doors']) + 1)]
    jobs = [(rec, d, (10.0, 20.0, 0.01), 0.5, None, (cells[i],)) for i, d in enumerate(rec['doors'] + [front])]
    import tempfile
    log = []
    with merging({}), tempfile.TemporaryDirectory() as out:
        _, rep = field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS), out, log.append, door_fm(normal=cells))
    assert rep['paired'] == len(PALLET_FRAMES) and rep['no_doorway'] == [['town001_00', [list(cells[-1])]]]
    src = open(os.path.join(os.path.dirname(os.path.abspath(field.__file__)), 'world_fit.py'), encoding='utf-8').read()
    assert "d.update(node=MADE_FRONT + " in src, 'the rule that makes such a door names it so'


def test_the_released_maps_the_pass_touches_are_the_importers_own():
    released = sorted(m for m, v in field.MAPS.items() if v.get('released'))
    assert released == sorted(field.RELEASED_MODEL) == ['pallet', 'route1']
    text = open(os.path.join(HERE, '..', 'letsgo_released', 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'PALLET = %r' % (field.RELEASED_ROOT,) in text
    assert "('town001_00', None)" in text and "('road001_00', None)" in text


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)


def test_each_panel_at_a_door_firered_animates_has_its_record_hinged_or_sliding_with_its_cell_facing_box_and_node():
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    # Pallet's three doorways on cells (3, 4), (5, 4), (7, 4): a hinged door (the general door metatile), a sliding door (the sliding single door
    # metatile) and an entrance FireRed draws open (a cave door with a metatile of the table: no door, so no panel)
    cells = [(3, 4), (5, 4), (7, 4)]
    fm = door_fm(normal=[cells[0]], sliding=[cells[1]], cave=[cells[2]])
    log, seen = [], {}
    with merging(seen):
        import tempfile
        with tempfile.TemporaryDirectory() as out:
            jobs = [(rec, d, (10.0, 20.0, 0.01), 0.5, None, (cells[i],)) for i, d in enumerate(rec['doors'])]
            _, rep = field.door_panel_entry('town', jobs, FakeModels(PALLET_DOORS), out, log.append, fm)
    assert rep['paired'] == 2 and rep['not_animated'] == [] and rep['no_firered_door'] == [['town001_00', [[7, 4]]]]
    # door01's file holds the two points (nodes 1 and 3 of the merged scene); door02's doorway is left open, its model is not merged in
    assert [(f, len(points)) for f, points in seen['sources']] == [('town001_door01.glb', 2)], seen
    assert rep['doors'] == [
        dict(cells=[[3, 4]], facing=[0, 1], sliding=False, node=1, root=0, box=dict(lo=[24.88, 0.5, 25.9], hi=[25.88, 2.5, 26.0])),
        dict(cells=[[5, 4]], facing=[0, 1], sliding=True, node=3, root=1, box=dict(lo=[32.86, 0.5, 25.9], hi=[33.86, 2.5, 26.0])),
    ]


def test_a_door_cells_metatile_is_read_from_the_cell_alone_and_the_table_stops_the_import_when_the_data_has_none():
    import pytest
    fm = door_fm(normal=[(3, 4)], sliding=[(5, 4)], cave=[(7, 4)])
    assert dp.door_sound(fm, (3, 4)) == 'normal' and dp.door_sound(fm, (5, 4)) == 'sliding' and dp.door_sound(fm, (6, 4)) is None
    # A metatile of the table on a cell that is no MB_WARP_DOOR (a cave door): FieldAnimateDoorOpen animates nothing there
    assert dp.door_sound(fm, (7, 4)) is None
    with pytest.raises(dp.DoorPanelError, match='no door table'):
        dp.door_sound(door_fm(table=False), (3, 4))


def real_half_cell_entries():
    """The entries of FireRed's own maps (world.json, the data the importer reads) whose mean cell is a half cell, as world_fit.entries gives
    them to the importer: [(map, the entry's target map, its cells)], outdoor maps only (as the import's own loop). `real_half_cell_entries.fms`
    holds each map's world data."""
    import json
    import game_data
    proto = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    with open(game_data.data_file('world.json', proto), encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    out = []
    real_half_cell_entries.fms = maps
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        for e in field.world_fit.entries(fm, maps):
            if any(c != int(c) for c in e['at']):
                out.append((mid, e['map'], [tuple(c) for c in e['cells']]))
    return out


def test_the_seventeen_two_cell_entries_of_the_real_maps_all_pass_panel_jobs_with_every_cell_kept():
    """#964 stopped the import at each of these ('the entry at [8.5, 5.0] ... is not a whole cell'): the mean of a gate's two cells is a half cell.
    The 17 entries on 11 outdoor maps (the maps the Let's Go field import draws) now give each job both cells, as the world data has them."""
    want = [
        ('route22', 'route22_gate_north', [(8, 5), (9, 5)]),
        ('route2', 'route2_gate_north', [(5, 13), (6, 13)]), ('route2', 'route2_gate_south', [(5, 51), (6, 51)]),
        ('route2', 'route2_gate_east', [(18, 46), (19, 46)]), ('route2', 'route2_gate_east', [(18, 41), (19, 41)]),
        ('cerulean', 'cerulean_bike_shop', [(13, 28), (14, 28)]), ('cerulean', 'cerulean_house2', [(31, 8), (31, 9)]),
        ('route5', 'route5_gate_south', [(24, 32), (25, 32)]), ('route6', 'route6_gate_north', [(12, 5), (13, 5)]),
        ('route12', 'route12_gate_1f', [(14, 15), (15, 15)]), ('fuchsia', 'fuchsia_house2', [(39, 28), (39, 29)]),
        ('saffron', 'route5_gate_south', [(34, 5), (35, 5)]), ('saffron', 'route6_gate_north', [(34, 46), (35, 46)]),
        ('kindle_road', 'mt_ember_exterior', [(11, 6), (12, 6)]), ('bond_bridge', 'berry_forest', [(12, 6), (13, 6)]),
        ('green_path', 'pattern_bush', [(63, 10), (64, 10)]), ('green_path', 'pattern_bush', [(45, 10), (46, 10)]),
    ]
    got = real_half_cell_entries()
    assert sorted(got) == sorted(want), 'the 17 entries on 11 maps'
    assert len({m for m, _, _ in got}) == 11
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    pl = dict(scale=1.0, src=(0.5, 0.5), dst=(11.0, 22.0), dy=0.0)
    for mid, target, cells in got:
        e = dict(at=(sum(c[0] for c in cells) / len(cells), sum(c[1] for c in cells) / len(cells)), cells=cells, kind='house')
        (job,) = field.panel_jobs([(pl, rec, e, rec['doors'][0])])
        assert job[5] == tuple(cells), (mid, target)
    # FireRed's own door table (sDoorGraphics, the numbers the test of the table above reads from the data): what the door step makes of each, no stop
    table = dict(normal=[61, 641, 644, 663, 664, 665, 666, 670, 674, 675, 684, 685, 687, 697, 703, 718, 737, 747, 780],
                 sliding=[98, 347, 653, 660, 662, 667, 683, 700, 707, 722, 734, 738, 854])
    sounds = {(mid, target, tuple(cells)): dp.entry_door_sound(dict(real_half_cell_entries.fms[mid], door_metatiles=table), cells) for mid, target, cells in got}
    doors = {k: v for k, v in sounds.items() if v[0] is not None}
    # Only Route 22's north gate has a door FireRed animates: (8, 5) is MB_WARP_DOOR with the sliding metatile 347, (9, 5) is MB_NORMAL.
    # Cerulean's bike shop has metatile 662 (a number of the table) on two MB_CAVE_DOOR cells and Cerulean's house2 metatile 687 on an
    # MB_SOUTH_ARROW_WARP: FieldAnimateDoorOpen animates neither.
    assert doors == {
        ('route22', 'route22_gate_north', ((8, 5), (9, 5))): ('sliding', [(8, 5)], [(9, 5)]),
    }, 'the other 16 entries have no MB_WARP_DOOR cell with a door metatile: no record, no stop'
    w = len(real_half_cell_entries.fms['cerulean']['tiles'][0])
    assert [(real_half_cell_entries.fms['cerulean']['cells'][z * w + x] & 0x3ff, real_half_cell_entries.fms['cerulean']['behaviors'][z * w + x])
            for x, z in [(13, 28), (14, 28), (31, 8)]] == [(662, 0x60), (662, 0x60), (687, 0x65)]


def test_a_gate_of_two_cells_is_one_record_with_both_cells_and_a_cell_that_is_no_door_is_left_out_by_name():
    """Route 22's gate: (8, 5) is the sliding door metatile 347, (9, 5) is metatile 711 (no door in the table): one panel, one record, cells [(8, 5)]
    and (9, 5) listed in not_animated. A gate whose two cells are both doors is one record with both."""
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    import tempfile
    for cells, fm, want_cells, want_not in (
            ([(3, 4), (4, 4)], door_fm(normal=[(3, 4), (4, 4)]), [[3, 4], [4, 4]], []),
            ([(3, 4), (4, 4)], door_fm(normal=[(3, 4)]), [[3, 4]], [[4, 4]]),
            ([(3, 4), (3, 5)], door_fm(sliding=[(3, 4), (3, 5)]), [[3, 4], [3, 5]], [])):
        with merging({}):
            with tempfile.TemporaryDirectory() as out:
                job = (rec, rec['doors'][0], (10.0, 20.0, 0.01), 0.5, None, tuple(cells))
                _, rep = field.door_panel_entry('town', [job], FakeModels(PALLET_DOORS), out, [].append, fm)
        assert [d['cells'] for d in rep['doors']] == [want_cells] and rep['not_animated'] == want_not and len(rep['doors']) == 1


def test_a_gate_with_no_door_cell_has_no_record_and_a_sliding_and_a_normal_door_in_one_entry_stops_the_import():
    import pytest
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    job = (rec, rec['doors'][0], (10.0, 20.0, 0.01), 0.5, None, ((3, 4), (4, 4)))
    with merging({}):
        with tempfile.TemporaryDirectory() as out:
            scene, rep = field.door_panel_entry('town', [job], FakeModels(PALLET_DOORS), out, [].append, door_fm())
            # no cell of the entry is a door FireRed draws: no panel at all (the doorway stays open), no record
            assert scene is None and rep['paired'] == 0 and rep['doors'] == [] and rep['not_animated'] == []
            assert rep['no_firered_door'] == [['town001_00', [[3, 4], [4, 4]]]]
            with pytest.raises(dp.DoorPanelError, match='town: an entry with no warp cell'):
                dp.entry_door_sound(door_fm(), [])
            with pytest.raises(dp.DoorPanelError, match=r'town: the warp cells of one entry are a sliding and a normal door.*\[3, 4\], .normal.*\[4, 4\], .sliding'):
                field.door_panel_entry('town', [job], FakeModels(PALLET_DOORS), out, [].append, door_fm(normal=[(3, 4)], sliding=[(4, 4)]))


# Review 12-14: no door step stops a map or the field stage. A step that fails on the player's files is one line naming the step and the cause,
# and the map is made with no door panels; only a fault of the importer's own wiring (door_panels.DoorPanelBug) still stops.

def town_placed():
    """One building of Pallet's model placed for the entry at (3, 4), as import_map hands it to map_door_panels."""
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])
    pl = dict(scale=1.0, src=(0.5, 0.5), dst=(11.0, 22.0), dy=0.0)
    return [(pl, rec, dict(at=(3, 4), cells=[(3, 4)], kind='house'), rec['doors'][0])]


def test_a_broken_door_picture_is_one_line_and_the_map_is_made_with_no_door_panels():
    import tempfile
    real = dp.gfpak.read
    # buildmodel.gfpak holds a picture that is broken (a BNTX header and nothing a picture needs): bntx.export fails on it
    dp.gfpak.read = lambda path: [(1, b'BNTX' + bytes(40))]
    try:
        with tempfile.TemporaryDirectory() as work, tempfile.TemporaryDirectory() as out:
            log = []
            field.export_door_pictures('romfs', work, log.append)
            assert len(log) == 1 and log[0].startswith('door panels: every map: exporting the door pictures failed, so no door panels: '), log
            models = field.Models('romfs', work)
            models.door_instances_of_model = lambda name: PALLET_DOORS
            open(os.path.join(out, 'town_doors.glb'), 'wb').write(b'an earlier run')
            log.clear()
            scene, rep = field.map_door_panels('town', town_placed(), models, out, log.append, door_fm(normal=[(3, 4)]))
            assert scene is None and 'the door pictures were not exported' in rep['failed'], rep
            assert len(log) == 1 and log[0].startswith('door panels: town: the door panels of the map failed, so no door panels: DoorPanelError: the door pictures were not exported'), log
            assert not os.path.exists(os.path.join(out, 'town_doors.glb')), 'no door scene of an earlier run is left'
            dp._NOT_EXPORTED.pop(os.path.join(work, 'tex', 'doors'), None)
    finally:
        dp.gfpak.read = real


def test_a_map_whose_world_data_has_no_door_table_is_made_with_no_door_panels_and_a_line_says_why():
    import tempfile
    log, seen = [], {}
    with merging(seen), tempfile.TemporaryDirectory() as out:
        scene, rep = field.map_door_panels('town', town_placed(), FakeModels(PALLET_DOORS), out, log.append, door_fm(normal=[(3, 4)], table=False))
        assert scene is None and 'no door table (door_metatiles)' in rep['failed'], rep
        assert [line for line in log if line.startswith('door panels:')] == [
            'door panels: town: the door panels of the map failed, so no door panels: DoorPanelError: ' + rep['failed'].split(': ', 1)[1]]
        assert not os.path.exists(os.path.join(out, 'town_doors.glb'))
        # the same map with the table: its panel and record, as before
        scene, rep = field.map_door_panels('town', town_placed(), FakeModels(PALLET_DOORS), out, log.append, door_fm(normal=[(3, 4)]))
        assert scene['doors'] is True and rep['paired'] == 1 and [r['cells'] for r in rep['doors']] == [[[3, 4]]]


def test_a_released_map_whose_door_step_fails_keeps_its_entry_and_the_next_map_still_gets_its_panels():
    import json
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])

    class Models(FakeModels):
        def get(self, area, name, root):
            return rec

    fx, fz = field.world_fit.door_face(rec['doors'][1])
    tile = (3, 4)
    move = [round(w - a, 3) for a, w in zip((fx, fz), field.world_fit.tile_face(tile, 'down'))]
    log, seen = [], {}
    with merging(seen), tempfile.TemporaryDirectory() as out:
        entry = lambda: dict(scenes=[dict(path='letsgo/x_0.glb')], fit=dict(doors=[dict(tile=list(tile), opening='down', move=move)]))
        json.dump({'pallet': entry(), 'route1': entry()}, open(os.path.join(out, 'scenery.json'), 'w'))
        # Pallet's world data has no door table (a world.json made before it): Pallet is left as the released importer wrote it, Route 1 is done
        field.released_door_panels(out, Models(PALLET_DOORS), {'pallet': door_fm(normal=[tile], table=False), 'route1': door_fm(normal=[tile])}, log.append)
        manifest = json.load(open(os.path.join(out, 'scenery.json')))
    assert manifest['pallet'] == entry(), 'the failed map keeps its entry: no door scene, no records'
    assert [sc.get('doors') for sc in manifest['route1']['scenes']] == [None, True] and manifest['route1']['fit']['door_panels']['paired'] == 1
    assert [line for line in log if line.startswith('door panels:')] == [
        "door panels: pallet: the released map's door panels failed, so no door panels: DoorPanelError: the world data of town has no door table "
        "(door_metatiles): make the game data again (tools/import_world.py)"]


def test_a_released_map_with_a_door_scene_already_or_no_frame_for_its_door_is_one_line_not_a_stop():
    import json
    import tempfile
    rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[importer_door(i, fr) for i, fr in enumerate(PALLET_FRAMES)])

    class Models(FakeModels):
        def get(self, area, name, root):
            return rec

    log = []
    with tempfile.TemporaryDirectory() as out:
        held = {'pallet': dict(scenes=[dict(doors=True)], fit=dict(doors=[])), 'route1': dict(scenes=[], fit=dict(doors=[dict(tile=[3, 4], opening='down', move=[0.5, 0.5])]))}
        json.dump(held, open(os.path.join(out, 'scenery.json'), 'w'))
        field.released_door_panels(out, Models(PALLET_DOORS), {'pallet': door_fm(normal=[(3, 4)]), 'route1': door_fm(normal=[(3, 4)])}, log.append)
        assert json.load(open(os.path.join(out, 'scenery.json'))) == held
    assert len(log) == 2 and 'pallet' in log[0] and 'already holds a door scene' in log[0] and 'route1' in log[1] and 'doorway frame' in log[1], log


def test_a_fault_of_the_importers_own_wiring_still_stops_the_map():
    """The raises that stay: each is reached only by a wrong importer, never by the player's files. door_panel_entry is handed jobs by panel_jobs
    from import_map's placements, one per entry (the test above with a building placed for another proves that wiring): the same placement
    twice, or a door that is not a copy of its own model's frame, is the program's fault; shared_panel_job's host is put in the same two
    statements as its building, so a missing one is too."""
    import pytest
    import tempfile
    placed = town_placed()
    with tempfile.TemporaryDirectory() as out:
        with pytest.raises(dp.DoorPanelBug, match='is given two panels at one place'):
            field.map_door_panels('town', placed + placed, FakeModels(PALLET_DOORS), out, [].append, door_fm(normal=[(3, 4)]))
        pl, rec, e, d = placed[0]
        with pytest.raises(dp.DoorPanelBug, match="on none of the model's doorway frames"):
            field.map_door_panels('town', [(pl, rec, e, dict(d, centre=(1.0, 2.0)))], FakeModels(PALLET_DOORS), out, [].append, door_fm(normal=[(3, 4)]))
    with pytest.raises(dp.DoorPanelBug, match='no placement'):
        field.shared_panel_job([], (rec, rec['doors'][1]), {(2, 0)}, 'town', dict(at=(5, 4), cells=[(5, 4)], kind='house'))


def test_a_house_of_a_row_with_no_doorway_takes_the_towns_house_door_on_its_front(tmp_path, monkeypatch):
    """BUG-437c91de: a way in the block step opened on a house with no doorway there takes the town's house door on the wall's front (rule d)."""
    monkeypatch.setitem(CENTRE_X, 'town011_door01', -50.0)
    monkeypatch.setattr(field.glb_merge, 'merge', lambda sources, path: (open(path, 'wb').write(b'glb'), [list(range(len(pts))) for _, pts in sources])[1])
    rec = dict(name='town011_00', root=(0.0, 0.0, field.SCALE), doors=[])
    door = field.world_fit.front_door([(2.0, 1.0, 6.0), (12.0, 1.0, 6.0), (12.0, 1.0, 3.0), (2.0, 4.0, 6.0)], 'down')
    job = lambda node, **kw: (rec, dict(door, node=node, **kw), (10.0, 20.0, field.SCALE), 0.5, None, ((3, 4),))
    import inspect
    assert 'near' not in inspect.signature(field.world_fit.front_door).parameters, 'the made door is the middle of the front; the block step sets the way in'
    scene, rep = field.door_panel_entry('saffron', [job(field.world_fit.MADE_FRONT + 'leaf', leaf=True)], FakeModels([inst('town011_door01', 0.0, 0.0)]),
                                        str(tmp_path), lambda *a: None, door_fm(normal=[(3, 4)]))
    assert scene and rep['paired'] == 1 and rep['no_doorway'] == []
    lo, hi = rep['doors'][0]['box']['lo'], rep['doors'][0]['box']['hi']
    assert [round((lo[0] + hi[0]) / 2, 3), lo[1], hi[2]] == [17.0, 1.5, 26.03], (lo, hi)
    # a front no way in was opened on stays as the model has it
    scene, rep = field.door_panel_entry('saffron', [job(field.world_fit.MADE_FRONT + '45,46')], FakeModels([inst('town011_door01', 0.0, 0.0)]),
                                        str(tmp_path), lambda *a: None, door_fm(normal=[(3, 4)]))
    assert scene is None and len(rep['no_doorway']) == 1
