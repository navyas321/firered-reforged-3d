"""Where a named point of an effect model stands, frame by frame: what a particle that follows it needs. In the model's own
space, from its bones and its animation (gfbmdl's `bones`, gfbanm's `bones`)."""
import math
import os

import gfbanm
import gfbmdl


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
