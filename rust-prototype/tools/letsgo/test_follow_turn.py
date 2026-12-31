"""What a part takes from the point of a model it hangs on. An emitter's byte 0x753 says it: 0 place, turn and size, 1 nothing after
its birth, 2 the place alone (the particle library's follow type, a reading). The turn of the point was never given: BONEMERANG's
ring, a flat card on the bone's tumbling joint, lay level for the whole flight."""
import json
import math
import struct

from moves import lg_particles, points


def emitter(word):
    block = bytearray(lg_particles.BLOCK)
    block[0x753] = word
    return lg_particles.emitter('ring', bytes(block))


def test_the_word_that_takes_the_place_alone_is_told_apart():
    assert [emitter(w)['follows'] for w in (0, 1, 2)] == [True, False, True]
    assert [emitter(w).get('place_only', False) for w in (0, 1, 2)] == [False, False, True]


def glb(animations):
    """A .glb of the nodes Top > joint, each animation turning joint about x by the angles (degrees) at the seconds given."""
    data, views, accessors = bytearray(), [], []

    def accessor(rows, kind):
        views.append({'buffer': 0, 'byteOffset': len(data), 'byteLength': 4 * sum(map(len, rows))})
        data.extend(struct.pack('<%df' % sum(map(len, rows)), *[v for r in rows for v in r]))
        accessors.append({'bufferView': len(views) - 1, 'componentType': 5126, 'count': len(rows), 'type': kind})
        return len(accessors) - 1

    made = []
    for keys in animations:
        times = accessor([(t,) for t, _ in keys], 'SCALAR')
        turns = accessor([(math.sin(math.radians(a) / 2), 0.0, 0.0, math.cos(math.radians(a) / 2)) for _, a in keys], 'VEC4')
        made.append({'samplers': [{'input': times, 'output': turns}], 'channels': [{'sampler': 0, 'target': {'node': 1, 'path': 'rotation'}}]})
    head = json.dumps({'asset': {'version': '2.0'}, 'nodes': [{'name': 'Top', 'children': [1]}, {'name': 'joint'}],
                       'animations': made, 'accessors': accessors, 'bufferViews': views, 'buffers': [{'byteLength': len(data)}]}).encode()
    head += b' ' * (-len(head) % 4)
    body = struct.pack('<II', len(head), 0x4E4F534A) + head + struct.pack('<II', len(data), 0x004E4942) + bytes(data)
    return struct.pack('<4sII', b'glTF', 2, 12 + len(body)) + body


def move(point='joint', on_turn=1):
    return {'rate': 10, 'steps': [
        {'do': 'model', 'handle': 3, 'file': 'a.gfbmdl', 'at': 0, 'to': 6},
        {'do': 'model_state', 'handle': 3, 'file': None, 'state': 'back', 'at': 4},
        {'do': 'particle_follow_model', 'handle': 1, 'model': 3, 'on_pos': 1, 'on_turn': on_turn, 'point_of': point, 'at': 2}]}


def about_x(degrees):
    return [round(math.sin(math.radians(degrees) / 2), 4), 0.0, 0.0, round(math.cos(math.radians(degrees) / 2), 4)]


MODEL = {'a.gfbmdl': glb([[(0.0, 0), (0.2, 18), (0.3, 27), (1.0, 90)], [(0.0, 180), (1.0, 180)]])}
STATES = {'a.gfbmdl': ['a', 'back']}


def test_a_follower_is_given_its_point_s_turn_by_the_frame_under_the_motion_asked_for():
    got = move()
    points.turns(got, MODEL, STATES)
    # frames 2 to 6 of the move: the first motion from the model's start, then `back` from frame 4
    assert got['steps'][2]['point_turn'] == [about_x(18), about_x(27), about_x(180), about_x(180), about_x(180)]


def test_a_point_that_never_turns_and_a_follower_that_takes_no_turn_get_none():
    for made, models in ((move(), {'a.gfbmdl': glb([[(0.0, 0), (1.0, 0)]])}), (move(on_turn=0), MODEL), (move(point='gone'), MODEL)):
        points.turns(made, models, {})
        assert 'point_turn' not in made['steps'][2]
