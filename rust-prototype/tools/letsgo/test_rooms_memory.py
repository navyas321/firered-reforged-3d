"""rooms-pool-memory-each: a room model's vertex columns are read one attribute at a time, when asked for, and are the columns a
whole decode gives (gf2glb.decode_vertices), value for value, in the same order; normals likewise (import_letsgo_kit.norms); and
a model's polygon lists hold the vertex numbers of the file.
The made-up mesh runs in CI; the check over every room model of the game needs your own Let's Go files (FIRERED_LETSGO_ROMFS)."""
import json
import os
import random
import struct
import sys
import types

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
from import_letsgo_kit import norms  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def a_mesh(n=37, seed=3):
    """A position (floats), a normal and a tangent (half floats), a UV (floats), a colour (bytes) and a second position-typed
    attribute (decode_vertices keeps the first of a type)."""
    rnd = random.Random(seed)
    rows = []
    for _ in range(n):
        rows.append(struct.pack('<3f4e4e2f4B3f', *[rnd.uniform(-900, 900) for _ in range(3)], *[rnd.uniform(-1, 1) for _ in range(8)],
                                *[rnd.random() for _ in range(2)], *[rnd.randrange(256) for _ in range(4)], *[rnd.uniform(-9, 9) for _ in range(3)]))
    return dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=1, fmt=1, count=4), dict(type=2, fmt=1, count=4),
                       dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4), dict(type=0, fmt=0, count=3)],
                data=b''.join(rows), polys=[])


def same_as_whole_decode(mesh):
    n, whole = gf2glb.decode_vertices(mesh)
    cols = rooms.Columns(mesh)
    assert cols.cols == {}, 'nothing is read before it is asked for'
    assert list(cols) == list(whole) and len(cols) == len(whole), 'the attributes, in the order a whole decode gives them'
    assert cols[0] == whole[0] and cols.cols.keys() == {0}, 'positions read alone'
    for kind in whole:
        assert cols[kind] == whole[kind], kind
        assert kind in cols
    assert cols.get(99, 'none') == 'none' and 99 not in cols
    assert list(rooms.Normals(lambda: norms(cols, n))) == norms(whole, n)
    moved = cols.moved([(p[0] + 1.0, p[1], p[2]) for p in cols[0]])
    assert moved[0] == [(p[0] + 1.0, p[1], p[2]) for p in whole[0]]
    assert all(moved[k] is cols[k] for k in whole if k != 0), 'a moved copy shares the other columns, read once'
    assert dict(moved) == {**whole, 0: moved[0]} and list(dict(moved)) == list(whole)
    return n


def test_columns_read_one_at_a_time_are_the_whole_decode():
    same_as_whole_decode(a_mesh())


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_every_room_model_reads_the_columns_and_normals_a_whole_decode_gives():
    import gfbmdl
    base = os.path.join(ROMFS, 'bin', 'field', 'model')
    count = 0
    for folder in sorted(os.listdir(base)):
        for name in sorted(os.listdir(os.path.join(base, folder))):
            if not name.endswith('.gfbmdl'):
                continue
            m = gfbmdl.load(open(os.path.join(base, folder, name), 'rb').read())
            model = rooms.Model(ROMFS, folder + '/' + name[:-len('.gfbmdl')])
            for mesh, kept in zip(m['meshes'], model.m['meshes']):
                assert [list(p['faces']) for p in kept['polys']] == [p['faces'] for p in mesh['polys']], 'the same vertex numbers'
                count += same_as_whole_decode(mesh)
    assert count, 'room models with vertices'


def test_each_room_starts_with_no_model_an_earlier_room_read():
    """A room is made from models read for it alone: make_rooms empties the process's model cache as each room begins, so no model,
    and nothing an earlier room worked out on it, reaches the next room (the Safari Zone Office took one table made alone and another
    after other rooms in one process). Through make_rooms itself, over the rows of the repository's rooms.json it passes over (rows
    with a status); each room leaves a model in the cache as a room that reads one does. The rows are the test's own: the repository's
    rooms.json keeps ever fewer rooms with a status as rooms are built (one since the Rocket Warehouse, BUG-a75f8d23)."""
    proto = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    rows = [{'map': 'RoomA', 'letsgo': 't001r01/t001r0101_00', 'status': 'not built'},
            {'map': 'RoomB', 'letsgo': 't001r02/t001r0201_00', 'status': 'not built'}]
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    run = types.SimpleNamespace(romfs=None, proto=proto, rooms_data=None, plans={}, pinned={}, table={}, world={}, work=None, dest=None,
                                folders=[], cache={'before': 'a model read before the first room'}, lent=set())
    seen = []

    def announce(name):
        seen.append((name, dict(run.cache)))
        run.cache[name] = 'a model this room read'
    made = rooms.make_rooms(run, rows, log=lambda *a: None, announce=announce)
    assert seen == [(r['map'], {}) for r in rows], 'each room began with no model in the cache'
    assert made['rooms'] == {}, 'a row with a status is not built'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_a_piece_from_another_pack_gets_a_folder_of_that_pair_and_no_pack_folder_is_written(tmp_path):
    """A piece of another pack placed in a room (the Safari Zone Office, pack s001r01, takes its bookshelf from t007r06) reads its
    pictures from a folder of that pair alone: the two packs' pictures, the piece's own kept where both have a name. Neither pack's own
    folder gains a picture, so what a later room of the same process finds in its own folder is its own pack's."""
    own, other = 's001r01', 't007r06'
    work = str(tmp_path)
    own_dir, other_dir = rooms.textures_for(ROMFS, own, work), rooms.textures_for(ROMFS, other, work)
    before = {d: sorted(os.listdir(d)) for d in (own_dir, other_dir)}
    assert before[own_dir] and before[other_dir], 'both packs have pictures'
    lent = rooms.lent_textures(ROMFS, own, other, work)
    assert {d: sorted(os.listdir(d)) for d in (own_dir, other_dir)} == before, 'no pack folder is written into'
    assert sorted(os.listdir(lent)) == sorted(set(before[own_dir]) | set(before[other_dir]))
    for name in os.listdir(lent):
        src = other_dir if name in before[other_dir] else own_dir
        with open(os.path.join(lent, name), 'rb') as a, open(os.path.join(src, name), 'rb') as b:
            assert a.read() == b.read(), name
    assert rooms.lent_textures(ROMFS, own, other, work) == lent
