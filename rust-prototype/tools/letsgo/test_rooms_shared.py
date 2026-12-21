"""rooms-shared: the models a worker reads for its rooms (the parse, the bone tables, the vertices decoded and placed) are read once and shared by the rooms
it makes, while each room's own state (the objects it splits, its extents, surfaces, candidates) is made new for each room. Held by the importer's own Model
on made-up models, in ONE process: the same rooms made the old way (nothing shared) and the new way give the same answers, in any order of the rooms, and
nothing one room worked out reaches the next.
usage: python -I -m pytest -q test_rooms_shared.py"""
import os
import random
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def made_up_model(seed):
    """A parsed room model (gfbmdl.load's shape): a root, a floor part and a part of four separate rocks standing on a bone with a rest turn."""
    rnd = random.Random(seed)
    verts, polys = [], []

    def quad(x, z, size, y):
        i = len(verts)
        for dx, dz in ((0, 0), (size, 0), (size, size), (0, size)):
            verts.append((x + dx + rnd.uniform(-1, 1), y + rnd.uniform(0, 5), z + dz))
        return [i, i + 1, i + 2, i, i + 2, i + 3]
    floor = quad(0, 0, 900, 0)
    rocks = sum((quad(100 + 300 * k, 100, 100, 20) for k in range(4)), [])
    data = b''.join(struct.pack('<3f', *v) for v in verts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data,
                polys=[dict(material=0, faces=list(floor)), dict(material=1, faces=list(rocks))])
    bone = lambda name, parent, rot=(0.0, 0.0, 0.0), trans=(0.0, 0.0, 0.0): dict(name=name, parent=parent, trans=trans, rot=rot, scale=(1.0, 1.0, 1.0))
    return dict(bones=[bone('root', -1), bone('floor01', 0), bone('rocks', 0, rot=(0.0, 0.3, 0.0), trans=(5.0, 0.0, 7.0))],
                groups=[dict(bone=1, mesh=0), dict(bone=2, mesh=0)], meshes=[mesh],
                materials=[dict(name='floor_a', shader='Standard'), dict(name='rock_a', shader='Standard')])


def a_romfs(tmp_path, names):
    for folder, name in names:
        d = tmp_path / 'bin' / 'field' / 'model' / folder
        d.mkdir(parents=True, exist_ok=True)
        (d / (name + '.gfbmdl')).write_bytes(('%s/%s' % (folder, name)).encode())
    return str(tmp_path)


class Loads:
    """gfbmdl.load as a counted stand-in: every call makes the model afresh (as a parse of the file does)."""

    def __init__(self):
        self.count, self.real = 0, rooms.gfbmdl.load

    def __call__(self, data):
        self.count += 1
        return made_up_model(sum(data))

    def __enter__(self):
        rooms.gfbmdl.load = self
        return self

    def __exit__(self, *a):
        rooms.gfbmdl.load = self.real


def snapshot(mdl):
    """Everything a room reads of a model, as plain values (floats by repr)."""
    out = []
    n, cols, nr = mdl.mesh(0, 2)
    out.append(('placed', n, repr(cols[0][:6]), repr(list(nr)[:3])))
    out.append(('plain', repr(mdl.mesh(0)[1][0][:6])))
    out.append(('extent', repr(mdl.extent([1])), repr(mdl.extent([2])), mdl.surface('floor')))
    ids = mdl.split(2)
    out.append(('split', ids, [repr(mdl.extent([i])) for i in ids], [len(mdl.objects[i][1]) for i in ids]))
    out.append(('tris', [(t[0], t[1]) for t in mdl.triangles([1, 2])][:20]))
    out.append(('named', [mdl.name(i) for i in [0, 1, 2] + ids]))
    return out


def make_room(romfs, keys):
    """One room, as make_rooms does: each model asked for from a cache made new for the room (`cache.clear()` after every room)."""
    cache = {}
    got = []
    for key in keys:
        cache[key] = rooms.Model(romfs, key)
        assert not cache[key].objects and not cache[key].splits and not cache[key].extents and not cache[key].surfaces, 'a model starts a room clean'
        got.append(snapshot(cache[key]))
    return got


ROOMS = [['a/x', 'b/y'], ['b/y', 'c/z', 'a/x'], ['c/z'], ['a/x', 'a/x']]


def run(romfs, order, share):
    rooms.SHARE_MODELS = share
    rooms._SHARED.clear()
    rooms._ASKED.clear()
    rooms._SHARED_BYTES = 0
    with Loads() as loads:
        made = {i: make_room(romfs, ROOMS[i]) for i in order}
    return made, loads.count


def test_the_same_rooms_made_shared_and_not_shared_give_the_same_answers_in_any_order(tmp_path):
    romfs = a_romfs(tmp_path, [('a', 'x'), ('b', 'y'), ('c', 'z')])
    was = rooms.SHARE_MODELS
    try:
        old, old_reads = run(romfs, [0, 1, 2, 3], False)
        for order in ([0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1]):
            new, new_reads = run(romfs, order, True)
            assert new == old, order
            assert new_reads < old_reads, 'a model asked for again is held, not parsed again'
            assert new_reads >= 3, 'the first ask of each file parses it'
        assert old_reads == 8, 'not shared: every room parses every model it asks for'
        shared, _ = run(romfs, [0, 0, 0], True)        # the same room again and again: what it split the first time is not there the second
        assert shared[0] == old[0]
    finally:
        rooms.SHARE_MODELS = was
        rooms._SHARED.clear()
        rooms._ASKED.clear()
        rooms._SHARED_BYTES = 0


def test_a_room_that_splits_or_moves_a_model_leaves_the_next_room_the_models_as_read(tmp_path):
    romfs = a_romfs(tmp_path, [('a', 'x')])
    was = rooms.SHARE_MODELS
    rooms.SHARE_MODELS = True
    rooms._SHARED.clear()
    rooms._ASKED.clear()
    try:
        with Loads():
            first = rooms.Model(romfs, 'a/x')
            before = (repr(first.mesh(0)[1][0]), first.m['bones'][2]['rot'], list(first.meshes), dict(first.children))
            first.split(2)
            first.mesh(0, 2)
            mid = rooms.Model(romfs, 'a/x')       # asked a second time: held from here
            mid.split(2)
            mid.mesh(0, 2)
            second = rooms.Model(romfs, 'a/x')   # asked a third time: the held one
            assert rooms._SHARED, 'the table holds it now'
            assert second is not first and second.objects == {} and second.splits == {} and second.extents == {} and second.cand_cache == {}
            assert (repr(second.mesh(0)[1][0]), second.m['bones'][2]['rot'], list(second.meshes), dict(second.children)) == before
    finally:
        rooms.SHARE_MODELS = was
        rooms._SHARED.clear()
        rooms._ASKED.clear()
        rooms._SHARED_BYTES = 0


def test_the_table_of_shared_models_is_bounded_and_the_oldest_goes_first(tmp_path):
    names = [('a', 'x'), ('b', 'y'), ('c', 'z')]
    romfs = a_romfs(tmp_path, names)
    one = sum(len(m['data']) for m in made_up_model(1)['meshes'])
    cap, was = rooms.SHARE_CAP, rooms.SHARE_MODELS
    rooms.SHARE_MODELS = True
    rooms.SHARE_CAP = 2 * one + 1
    rooms._SHARED.clear()
    rooms._ASKED.clear()
    rooms._SHARED_BYTES = 0
    try:
        with Loads() as loads:
            for folder, name in names:
                rooms.Model(romfs, '%s/%s' % (folder, name))
            assert not rooms._SHARED, 'a model asked for once is not held'
            for folder, name in names:
                rooms.Model(romfs, '%s/%s' % (folder, name))
                assert rooms._SHARED_BYTES <= rooms.SHARE_CAP
            assert [k[1] for k in rooms._SHARED] == ['b/y', 'c/z']
            assert loads.count == 6
            rooms.Model(romfs, 'a/x')      # the first was let go: read again
            assert loads.count == 7
            # a model bigger than the whole table is never held
            rooms._SHARED.clear()
            rooms._ASKED.clear()
            rooms._SHARED_BYTES = 0
            rooms.SHARE_CAP = one - 1
            rooms.Model(romfs, 'b/y')
            assert not rooms._SHARED and rooms._SHARED_BYTES == 0
    finally:
        rooms.SHARE_CAP, rooms.SHARE_MODELS = cap, was
        rooms._SHARED.clear()
        rooms._ASKED.clear()
        rooms._SHARED_BYTES = 0
