"""The battle's waiting clips: the table read from a made-up parameter file, and what is written for the game."""
import struct

import battle_waiting
from test_arenas import Ints, Table, build


def f32(v):
    """A number's four bytes, as the table holds them."""
    return struct.unpack('<I', struct.pack('<f', v))[0]


def wait_table(rows):
    """A wait table of `rows` [(stem, [next indices], subject, anchor, [size numbers])] (the last three may be left off: 0, 0, ones): a tree of
    nodes over a list of typed values, its records list the last node."""
    nodes, values = [Table({1: Ints()})], []

    def leaf(kind, value):
        values.append(Table({0: kind, 1: Table({0: value})}))
        nodes.append(Table({2: len(values) - 1}))
        return len(nodes) - 1

    def group(kids):
        nodes.append(Table({1: Ints(kids)}))
        return len(nodes) - 1
    records = []
    for stem, after, *by in rows:
        subject, anchor, sizes = by or (0, 0, [1.0] * 4)
        cam = leaf(3, 'data:/bin/battle/waza/camera/wait/%s.gfbcam' % stem)
        anm = leaf(3, 'data:/bin/battle/waza/camera/wait/%s.gfbcama' % stem)
        # a record's parts in the file's order: the clip, its motion, a number, three weights, who it is by, the point it is by, the four
        # size numbers, a flag, what may not follow it
        records.append(group([cam, anm, leaf(1, 1), group([]), leaf(1, subject), leaf(1, anchor), group([leaf(2, f32(v)) for v in sizes]),
                              leaf(1, 1), group([leaf(1, i) for i in after] + [leaf(1, 0xffffffff)])]))
    nodes[0] = Table({1: Ints([group(records)])})
    return build(Table({0: nodes, 1: values}))


def test_the_records_name_their_clips_and_what_may_not_follow():
    # A record says whom its clip is by since the Pokemon's and trainers' clips are played: the three after the next ones are new.
    got = battle_waiting.records(wait_table([('w_f_101', [0, 2]), ('w_p1_101', [1], 5, 1, [1.0, 1.0, 1.5, 2.0]), ('w_f_default', [2, 0])]))
    assert got == [('w_f_101', [0, 2], 0, 0, [1.0] * 4), ('w_p1_101', [1], 5, 1, [1.0, 1.0, 1.5, 2.0]), ('w_f_default', [2, 0], 0, 0, [1.0] * 4)]


def test_the_table_holds_every_clip_with_its_lens_its_way_and_whom_it_is_by():
    def camera(stem):
        return dict(fps=60, frames=2, near=0.1, far=100.0, fov=[0.36, 0.5], position=[[0.0, 1.0, 9.0], [1.0, 1.0, 9.0]], rotation=[[0.0, 0.0, 0.0, 1.0]] * 2)
    got = battle_waiting.table([('w_f_default', [0, 1], 0, 0, [1.0] * 4), ('w_p1_101', [1], 5, 1, [1.0, 1.0, 1.5, 2.0]), ('w_f_101', [2, 0], 0, 0, [1.0] * 4)], camera)
    assert [c['name'] for c in got['clips']] == ['w_f_101', 'w_f_default', 'w_p1_101']
    assert (got['clips'][2]['subject'], got['clips'][2]['anchor'], got['clips'][2]['size']) == (5, 1, [1.0, 1.0, 1.5, 2.0])
    assert got['clips'][1] == {'name': 'w_f_default', 'avoid': ['w_f_default', 'w_p1_101'], 'fps': 60, 'fov': [0.36, 0.5], 'subject': 0, 'anchor': 0, 'size': [1.0] * 4,
                               'position': [[0.0, 1.0, 9.0], [1.0, 1.0, 9.0]], 'rotation': [[0.0, 0.0, 0.0, 1.0]] * 2}
    assert got['clips'][0]['avoid'] == ['w_f_101', 'w_f_default']
