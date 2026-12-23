"""The battle's waiting clips: the table read from a made-up parameter file, and what is written for the game."""
import battle_waiting
from test_arenas import Ints, Table, build


def wait_table(rows):
    """A wait table of `rows` [(stem, [next indices])]: a tree of nodes over a list of typed values, its records list the last node."""
    nodes, values = [Table({1: Ints()})], []

    def leaf(kind, value):
        values.append(Table({0: kind, 1: Table({0: value})}))
        nodes.append(Table({2: len(values) - 1}))
        return len(nodes) - 1

    def group(kids):
        nodes.append(Table({1: Ints(kids)}))
        return len(nodes) - 1
    records = []
    for stem, after in rows:
        cam = leaf(3, 'data:/bin/battle/waza/camera/wait/%s.gfbcam' % stem)
        anm = leaf(3, 'data:/bin/battle/waza/camera/wait/%s.gfbcama' % stem)
        records.append(group([cam, anm, group([leaf(1, i) for i in after] + [leaf(1, 0xffffffff)])]))
    nodes[0] = Table({1: Ints([group(records)])})
    return build(Table({0: nodes, 1: values}))


def test_the_records_name_their_clips_and_what_may_not_follow():
    got = battle_waiting.records(wait_table([('w_f_101', [0, 2]), ('w_p1_101', [1]), ('w_f_default', [2, 0])]))
    assert got == [('w_f_101', [0, 2]), ('w_p1_101', [1]), ('w_f_default', [2, 0])]


def test_the_table_holds_the_arenas_clips_with_their_lens_and_way():
    def camera(stem):
        return dict(fps=60, frames=2, near=0.1, far=100.0, fov=[0.36, 0.5], position=[[0.0, 1.0, 9.0], [1.0, 1.0, 9.0]], rotation=[[0.0, 0.0, 0.0, 1.0]] * 2)
    got = battle_waiting.table([('w_f_default', [0, 1]), ('w_p1_101', [1]), ('w_f_101', [2, 0])], camera)
    assert [c['name'] for c in got['clips']] == ['w_f_101', 'w_f_default']
    assert got['clips'][1] == {'name': 'w_f_default', 'avoid': ['w_f_default', 'w_p1_101'], 'fps': 60, 'fov': [0.36, 0.5],
                               'position': [[0.0, 1.0, 9.0], [1.0, 1.0, 9.0]], 'rotation': [[0.0, 0.0, 0.0, 1.0]] * 2}
    assert got['clips'][0]['avoid'] == ['w_f_101', 'w_f_default']
