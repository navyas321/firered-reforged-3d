"""Where a named point of an effect model stands, frame by frame: what a particle that follows it needs. In the model's own
space, from its bones and its animation (gfbmdl's `bones`, gfbanm's `bones`)."""
import math
import os
import struct

import gfbanm
import gfbmdl

import bdsp_reader as br


def _quat(rx, ry, rz):
    """Bind angles (radians) as a quaternion, x turned first, then y, then z (gf2glb.quat_xyz's order)."""
    cx, sx = math.cos(rx / 2), math.sin(rx / 2)
    cy, sy = math.cos(ry / 2), math.sin(ry / 2)
    cz, sz = math.cos(rz / 2), math.sin(rz / 2)
    return (sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz)


def _turn(q, v):
    x, y, z, w = q
    t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
    return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])


def _key(track, frame, bind):
    """The value of the last key at or before `frame`; the bind's where there is none."""
    value = bind
    for at, keyed in track or ():
        if at > frame:
            break
        value = keyed
    return value


def place(bones, tracks, name, frame):
    """The point `name` at `frame`, or None when the model has no such point."""
    i = next((n for n, b in enumerate(bones) if b['name'] == name), None)
    if i is None:
        return None
    at = (0.0, 0.0, 0.0)
    while i >= 0:
        b = bones[i]
        t = tracks.get(b['name'], {})
        scale = _key(t.get('scale'), frame, b['scale'])
        turn = _key(t.get('rot'), frame, _quat(*b['rot']))
        trans = _key(t.get('trans'), frame, b['trans'])
        at = tuple(p + d for p, d in zip(_turn(turn, tuple(a * s for a, s in zip(at, scale))), trans))
        i = b['parent']
    return at


def path(bones, tracks, name, start, at, to):
    """The point for each frame of the move from `at` to `to`, for a model whose animation began at frame `start`: one entry
    where it never moves, none where it is the model's own place throughout (or there is no such point)."""
    out = [place(bones, tracks, name, f - start) for f in range(at, to + 1)]
    if not out or out[0] is None:
        return []
    out = [[round(v, 3) for v in p] for p in out]
    if all(p == out[0] for p in out):
        return out[:1] if any(out[0]) else []
    return out


def bake(move, waza):
    """Each follow step that names a point of its model gets `point`: where that point stands, a frame a place from the step's
    start (the model's own animation from the frame the model starts; a motion asked for by name is not read)."""
    named = [s for s in move['steps'] if s['do'] == 'particle_follow_model' and s.get('point_of')]
    if not named:
        return
    found = {f: os.path.join(folder, f) for folder, _, files in os.walk(os.path.join(waza, 'model')) for f in files}
    for step in named:
        held = [m for m in move['steps'] if m['do'] == 'model' and m.get('handle') == step['model'] and m['at'] <= step['at']]
        if not held or held[-1]['file'] not in found:
            continue
        model = held[-1]
        with open(found[model['file']], 'rb') as f:
            bones = gfbmdl.load(f.read())['bones']
        tracks = {}
        motion = found.get(model['file'].rsplit('.', 1)[0] + '.gfbanm')
        if motion:
            with open(motion, 'rb') as f:
                tracks = gfbanm.load(f.read())['bones']
        if place(bones, tracks, step['point_of'], 0) is None:             # no such point: the record stays unfollowed
            continue
        step['point'] = path(bones, tracks, step['point_of'], model['at'], step['at'], max(model['to'], step['at']))


def _values(j, chunk, index):
    """An accessor of floats as a list of tuples."""
    acc = j['accessors'][index]
    wide = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[acc['type']]
    view = j['bufferViews'][acc['bufferView']]
    at = view.get('byteOffset', 0) + acc.get('byteOffset', 0)
    flat = struct.unpack_from('<%df' % (wide * acc['count']), chunk, at)
    return [flat[i:i + wide] for i in range(0, len(flat), wide)]


def _between(keys, t):
    """The value of (time, value) keys at `t`, straight between two."""
    if t <= keys[0][0]:
        return keys[0][1]
    for (a, va), (b, vb) in zip(keys, keys[1:]):
        if t <= b:
            k = (t - a) / (b - a)
            return tuple(x + (y - x) * k for x, y in zip(va, vb))
    return keys[-1][1]


def turns(move, models, states):
    """Each follow step that takes the turn of a named point of its model gets `point_turn`: the point's turn inside the model
    as a quaternion, a frame a place from the step's start, under the motion asked for by then (`states`, the .glb's animations
    by name). None where the point never turns. `models` is {a model step's file: its .glb's bytes}."""
    for step in move['steps']:
        name = step.get('point_of', '')
        if step['do'] != 'particle_follow_model' or not step.get('on_turn') or not name or name.startswith('#'):
            continue
        held = [m for m in move['steps'] if m['do'] == 'model' and m.get('handle') == step['model'] and m['at'] <= step['at']]
        if not held or held[-1]['file'] not in models:
            continue
        model = held[-1]
        j, chunk = br.parse_glb(models[model['file']])
        node = next((i for i, n in enumerate(j['nodes']) if n.get('name') == name), None)
        if node is None:
            continue
        parent = {kid: i for i, n in enumerate(j['nodes']) for kid in n.get('children', ())}
        moving = [{c['target']['node']: list(zip([t for (t,) in _values(j, chunk, a['samplers'][c['sampler']]['input'])],
                                                 _values(j, chunk, a['samplers'][c['sampler']]['output'])))
                   for c in a['channels'] if c['target']['path'] == 'rotation'} for a in j.get('animations', ())]
        named = states.get(model['file']) or []
        asked = [p for p in move['steps'] if p['do'] == 'model_state' and p.get('handle') == model.get('handle') and p.get('state') in named]

        def turned(f):
            now = [p for p in asked if p['at'] <= f]
            clip, began = (named.index(now[-1]['state']), now[-1]['at']) if now else (0, model['at'])
            keys = moving[clip] if clip < len(moving) else {}
            i, q = node, (0.0, 0.0, 0.0, 1.0)
            while i is not None:
                own = _between(keys[i], (f - began) / move['rate']) if i in keys else j['nodes'][i].get('rotation', (0, 0, 0, 1))
                length = math.sqrt(sum(v * v for v in own)) or 1.0
                q = _times(tuple(v / length for v in own), q)
                i = parent.get(i)
            return [round(v, 4) + 0.0 for v in q]

        out = [turned(f) for f in range(step['at'], max(model['to'], step['at']) + 1)]
        if any(abs(q[3]) < 0.9999 for q in out):
            step['point_turn'] = out


def _times(a, b):
    """The turn `b` and then `a` (quaternions, x y z w)."""
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def numbered(nodes):
    """The nodes of a made model in the order its file numbers them: the root 0, the skeleton's 'Origin' 1, then down the tree
    (a mesh is no point). What the model lists under the root ahead of Origin (a dummy, the export's own nodes) is not counted.
    Without an Origin: the .glb's own order (BUG-5e1a7cc2, by the files of moves 208, 226, 246, 311, 501)."""
    under = nodes[0].get('children', [])
    first = next((k for k, i in enumerate(under) if nodes[i].get('name', '').split(':')[-1] == 'Origin'), None)
    if first is None:
        return list(range(len(nodes)))
    order, ahead = [0], under[first:][::-1]
    while ahead:
        i = ahead.pop()
        if 'mesh' not in nodes[i]:
            order.append(i)
            ahead += nodes[i].get('children', [])[::-1]
    return order


def bake_glb(move, models):
    """`bake` for Brilliant Diamond: its follow steps name a node of the made model by its number ('#N': `numbered`'s place N). `models` is {a model step's file: its .glb's bytes}. The point is where the
    node is drawn, in the game's units (100 to a metre)."""
    for step in move['steps']:
        name = step.get('point_of', '')
        if step['do'] != 'particle_follow_model' or not name.startswith('#'):
            continue
        held = [m for m in move['steps'] if m['do'] == 'model' and m.get('handle') == step['model'] and m['at'] <= step['at']]
        if not held or held[-1]['file'] not in models:
            continue
        j, chunk = br.parse_glb(models[held[-1]['file']])
        order, number = numbered(j['nodes']), int(name[1:])
        index = order[number] if number < len(order) else len(j['nodes'])
        parent = {kid: i for i, n in enumerate(j['nodes']) for kid in n.get('children', ())}
        if index >= len(j['nodes']) or 'mesh' in j['nodes'][index]:
            continue
        moving = {}
        for animation in j.get('animations', ()):
            for channel in animation['channels']:
                sampler = animation['samplers'][channel['sampler']]
                times = [t for (t,) in _values(j, chunk, sampler['input'])]
                moving[channel['target']['node'], channel['target']['path']] = list(zip(times, _values(j, chunk, sampler['output'])))

        def placed(t):
            i, at = index, (0.0, 0.0, 0.0)
            while i is not None:
                node = j['nodes'][i]
                value = lambda path, rest: _between(moving[i, path], t) if (i, path) in moving else node.get(path, rest)
                scale, turn = value('scale', (1, 1, 1)), value('rotation', (0, 0, 0, 1))
                length = math.sqrt(sum(v * v for v in turn)) or 1.0
                turned = _turn(tuple(v / length for v in turn), tuple(a * s for a, s in zip(at, scale)))
                at = tuple(p + d for p, d in zip(turned, value('translation', (0, 0, 0))))
                i = parent.get(i)
            return [round(v * 100, 3) + 0.0 for v in at]

        began = held[-1]['at']
        out = [placed((f - began) / move['rate']) for f in range(step['at'], max(held[-1]['to'], step['at']) + 1)]
        if all(p == out[0] for p in out):
            out = out[:1]
        step['point'] = out
