"""find-building-doors-black-holes: door panels from Let's Go's placement file (door_panels.py).
Hand-made data shaped like the game's: a placement file built here as a flatbuffer (zones, warps, door model path, transform) and the numbers
of Pallet Town's three and Viridian City's five doors read from the game's own placement file. No game file is read.
usage: python test_door_panels.py   (or pytest)
"""
import os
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

    def warp(name, x, y, z):
        def make():
            def wt():
                def tr():
                    return f.table({0: ('f', x), 1: ('f', y), 2: ('f', z)})
                return f.table({0: ('ref', tr), 10: ('ref', lambda: f.string(dp.MODEL_DIR + name + '.gfbmdl'))})
            return f.table({0: ('ref', wt)})
        return make

    def zone(h, doors):
        def make():
            return f.table({0: ('ref', lambda: f.table({1: ('q', h)})), 4: ('ref', lambda: f.vector([warp(*d) for d in doors]))})
        return make
    root = f.table({0: ('ref', lambda: f.vector([zone(h, d) for h, d in zones]))})
    return f.done(root)


def test_the_door_instances_of_a_placement_file_are_read():
    data = placement([(11, [('town001_door01', 1588.0, 0.0, 595.0), ('town001_door02', 2629.0, 0.0, 1285.0)]), (22, [('combldg_pc_door01', 2350.0, 350.0, -5250.0)])])
    got = dp.instances_of(data, {11: 'town001', 22: 'town002', 33: 'other'})
    assert sorted(got) == ['town001', 'town002']
    assert [(i['model'], i['x'], i['y'], i['z']) for i in got['town001']] == [('town001_door01', 1588.0, 0.0, 595.0), ('town001_door02', 2629.0, 0.0, 1285.0)]
    assert [(i['model'], i['x'], i['y'], i['z']) for i in got['town002']] == [('combldg_pc_door01', 2350.0, 350.0, -5250.0)]
    assert got['town001'][0]['rot'] == (0.0, 0.0, 0.0) and got['town001'][0]['scale'] == 1.0


def frame(cx, cz, front):
    return dict(opening='down', centre=(cx, cz), bbox=(cx - 50, cx + 50, front - 100, front))


def inst(model, x, z):
    return dict(model=model, x=x, y=0.0, z=z, rot=(0.0, 0.0, 0.0), scale=1.0)


# The game's own numbers (its placement file and the area models' doorway frames, model units): where each door stands and where its frame's middle and front are.
PALLET_FRAMES = [frame(1536.80, 550.71, 597.3), frame(2336.02, 550.71, 597.3), frame(2578.99, 1247.02, 1293.6)]
PALLET_DOORS = [inst('town001_door01', 1588.0, 595.0), inst('town001_door01', 2386.0, 595.0), inst('town001_door02', 2629.0, 1285.0)]
VIRIDIAN_FRAMES = [frame(2250.0, -7383.52, -7336.93), frame(2250.0, -6283.52, -6236.93), frame(3250.0, -7476.59, -7420.24), frame(3300.0, -6276.59, -6230.0), frame(2350.0, -5315.46, -5246.41)]
VIRIDIAN_DOORS = [inst('town002_door01', 2300.0, -7338.0), inst('town002_door01', 2300.0, -6238.0), inst('combldg_gym_door01', 3250.0, -7425.0),
                  inst('combldg_shop_door01', 3300.0, -6233.0), inst('combldg_pc_door01', 2350.0, -5250.0)]
# A single door's origin is its right-hand hinge (its middle 50 units to the left); a pair of leaves is centred on it.
CENTRE_X = {'town001_door01': -50.0, 'town001_door02': -50.0, 'town002_door01': -50.0, 'combldg_gym_door01': 0.0, 'combldg_shop_door01': 0.0, 'combldg_pc_door01': 0.0}


def test_every_doorway_frame_has_exactly_one_door_instance_and_no_instance_stands_without_a_frame():
    for town, frames, doors in (('Pallet Town', PALLET_FRAMES, PALLET_DOORS), ('Viridian City', VIRIDIAN_FRAMES, VIRIDIAN_DOORS)):
        pairs, no_instance, no_frame = dp.pair(frames, doors, CENTRE_X)
        print('%s: %d doorway frame(s), %d door instance(s), %d paired' % (town, len(frames), len(doors), len(pairs)))
        assert no_instance == [] and no_frame == []
        assert sorted(f for f, _ in pairs) == list(range(len(frames))) and sorted(i for _, i in pairs) == list(range(len(doors)))
    pairs, _, _ = dp.pair(VIRIDIAN_FRAMES, VIRIDIAN_DOORS, CENTRE_X)
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 4} == {'combldg_pc_door01'}    # the Center's frame takes the Center's glass doors
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 2} == {'combldg_gym_door01'}   # the Gym's takes the Gym's
    assert {VIRIDIAN_DOORS[i]['model'] for f, i in pairs if f == 3} == {'combldg_shop_door01'}  # the Mart's takes the Mart's


def test_a_door_left_over_on_either_side_is_returned_not_guessed_at():
    pairs, no_instance, no_frame = dp.pair(PALLET_FRAMES, PALLET_DOORS[:2], CENTRE_X)
    assert len(pairs) == 2 and no_instance == [2] and no_frame == []
    pairs, no_instance, no_frame = dp.pair(PALLET_FRAMES[:2], PALLET_DOORS, CENTRE_X)
    assert len(pairs) == 2 and no_instance == [] and no_frame == [2]
    turned = [dict(frame(0.0, 0.0, 10.0), opening='left')]
    assert dp.pair(turned, [inst('town001_door01', 50.0, 10.0)], CENTRE_X) == ([], [0], [0])


def test_a_door_set_turned_or_scaled_stops_with_its_name():
    dp.check_rotation(inst('town001_door01', 1.0, 2.0))
    for bad in (dict(inst('town001_door01', 1.0, 2.0), rot=(0.0, 90.0, 0.0)), dict(inst('town001_door01', 1.0, 2.0), scale=2.0)):
        try:
            dp.check_rotation(bad)
        except dp.DoorPanelError as e:
            assert 'town001_door01' in str(e)
        else:
            raise AssertionError('a turned or scaled door was taken')


def test_a_doorway_of_the_importer_is_read_in_the_models_own_units():
    door = dict(opening='down', centre=(30.0, 12.0), bbox=(29.5, 30.5, 11.0, 12.5))
    f = dp.frame_raw(door, (10.0, 2.0, 0.01))
    assert f['opening'] == 'down'
    assert [round(v, 6) for v in f['centre']] == [2000.0, 1000.0]
    assert [round(v, 6) for v in f['bbox']] == [1950.0, 2050.0, 900.0, 1050.0]


def test_zone_of_an_area_model():
    assert dp.zone_of('town001_00') == 'town001' and dp.zone_of('road002_1_00') == 'road002_1'


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
