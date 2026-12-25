"""Let's Go's trade scene (bin/demo, sd9130_trade) -> assets/letsgo_effects/trade/ : the scene the game's in-game trades play (D-567, the owner's
order "redo it with modern design").

usage: python import_letsgo_trade.py <Let's Go RomFS root> <out dir>
Writes into <out dir> (Setup's group `letsgo_effects`, run at the end of import_letsgo_effects.py: assets/letsgo_effects/trade):
  trade.json        the scene: frames per second, the length in frames, each part's span (start and end frame at that rate), every effect model
                    with its first and last frame, the cameras (per frame position and rotation, field of view, near and far planes), and
                    the particle files and sound cues the sequence names, each with its start frame
  models/<name>.glb the effect models of the sequence (the backdrops, the light pipes, the balls) with their animation, by the existing
                    model path (char2glb), their pictures as far as the decoder reads them
Read only from the player's own Let's Go files; nothing of them is copied whole. The sequence (sd9130_trade.bseq) is not walked record by
record (its opcodes are not all known): each path in it is a text, and the record it belongs to is the nearest record head before it (a
head is start frame, end frame, track and an opcode word whose low half is 0), which is proved by the camera and model paths of the same
part naming the same frames. The camera files' tracks are the animation tracks of gfbanm.py (kinds 1 fixed, 2 one a frame, 3 and 4 keyed).
"""
import bisect
import hashlib
import io
import functools
import json
import math
import os
import re
import struct
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

DEMO = os.path.join('bin', 'demo')
SEQUENCE = 'sequence/sd9130_trade.bseq'
FPS = 60            # the camera files' own rate (their config's third number); the sequence's frames are counted at it
CM = 0.01           # Let's Go's units are centimetres: the models are made in metres (char2glb's scale), the camera positions the same


def heads_of(d):
    """Every plausible record head of the sequence: (offset, start, end, track, opcode)."""
    n = len(d) // 4
    w = struct.unpack('<%dI' % n, d[:n * 4])
    last = w[3]
    out = []
    for i in range(4, n - 3):
        s, e, t, op = w[i:i + 4]
        if op & 0xFFFF == 0 and 0 < (op >> 16) < 0x200 and s <= e <= last and t < 1000:
            out.append((i * 4, s, e, t, op >> 16))
    return out


def places(d):
    """Where each track's thing stands and how large it is, {track: [(frame, 'at' | 'scale', [x, y, z])]}: the records 0xd (centimetres
    of the room) and 0xf."""
    out = {}
    for offset, start, _end, track, op in heads_of(d):
        if op in (0xd, 0xf):
            values = struct.unpack_from('<3f', d, offset + 16)
            kind, by = ('at', CM) if op == 0xd else ('scale', 1)
            out.setdefault(track, []).append((start, kind, [round(v * by, 4) for v in values]))
    return out


# The file says the slide's smoke has run 280 frames at its start. With that it stands before the near Pokemon and hides it, which Let's Go's
# own stills do not show: where this smoke stands is still with its designer, so until that is read it starts new.
NEW_AT_ITS_START = 'ev0330_SlideSmoke.ptcl'


def ahead(d):
    """The frames each effect has already run when the sequence starts it, {(frame, track): frames}: 260 bytes on from the head of its
    record 0x1d (280 for the slide's smoke, 300 for the fade's, else 0)."""
    heads = heads_of(d)
    out = {}
    for n, (offset, start, _end, track, op) in enumerate(heads):
        end = heads[n + 1][0] if n + 1 < len(heads) else len(d)
        if op == 0x1d and offset + 16 + 262 <= end:
            out[start, track] = struct.unpack_from('<H', d, offset + 16 + 260)[0]
    return out


def scene(d):
    """A demo sequence as a player of it needs it: each effect with its frames, place and size, each motion with the frame it
    begins, and each sound cue with its frame."""
    named, at, run = sequence(d), places(d), ahead(d)
    def first(track, kind, none):
        return next((values for _frame, k, values in at.get(track, []) if k == kind), none)
    base = lambda p: p['path'].split('/')[-1]
    return {'effects': [{'name': base(p), 'start': p['start'], 'end': p['end'], 'at': first(p['track'], 'at', [0.0, 0.0, 0.0]),
                         'scale': first(p['track'], 'scale', [1.0, 1.0, 1.0]),
                         'ahead': 0 if base(p) == NEW_AT_ITS_START else run.get((p['start'], p['track']), 0)}
                        for p in named['paths'] if p['path'].endswith('.ptcl')],
            'clips': [{'name': base(p), 'start': p['start'], 'track': p['track']} for p in named['paths'] if p['path'].endswith('.gfbanmcfg')],
            'cues': [(c['start'], c['name']) for c in named['cues'] if c['name'].startswith('Play_')]}


PATH = re.compile(rb'data:/bin/demo/res/([^\x00]+)')
NAME = re.compile(rb'(locator[_a-z0-9]*|Play_[A-Za-z0-9_]+)\x00')


def sequence(d):
    """What the sequence names: {frames, paths: [{path, start, end, track}], cues: [{name, start, end, track}]}."""
    heads = heads_of(d)
    offs = [h[0] for h in heads]

    def record(p):
        k = bisect.bisect_right(offs, p) - 1
        assert k >= 0, f'no record head before offset {p}'
        _o, s, e, t, op = heads[k]
        return dict(start=s, end=e, track=t, opcode=op)
    paths = [dict(path=m.group(1).decode(), **record(m.start())) for m in PATH.finditer(d)]
    cues = [dict(name=m.group(1).decode(), **record(m.start())) for m in NAME.finditer(d)]
    return dict(frames=struct.unpack_from('<I', d, 12)[0], paths=paths, cues=cues)


def camera(root_dir, stem):
    """One camera's frames from its animation file: {fps, frames, fov, near, far, position: [[x, y, z]] (metres), rotation: [[x, y, z, w]]}.
    Group 1 of the file holds the lens (near, far, field of view in radians, aspect, each a fixed track), group 2 the transform tracks
    (slot 0 the rotation, slot 2 the position, slot 4 the up, slot 6 the point looked at, each a track of the kinds gfbanm.py reads)."""
    return camera_of(open(os.path.join(root_dir, stem + '.gfbcama'), 'rb').read(), stem)


def in_metres(value):
    """A lens number in metres: one, or one a frame where its track moves."""
    return [v * CM for v in value] if isinstance(value, list) else value * CM


def camera_of(d, stem):
    """`camera` of a .gfbcama file's bytes (`stem` names it in a fault)."""
    import gfbanm
    from gfbmdl import T
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    cfg = root.table(0)
    frames, fps = cfg.scalar(1, 'I'), cfg.scalar(2, 'I')
    groups = root.table(1)
    lens, move = groups.table(1), groups.table(2)

    def lens_value(slot):
        """A lens number: one value when its track is fixed, one per frame when it moves."""
        kind, tt = lens.scalar(slot, 'B'), lens.table(slot + 1)
        track = scalar_track(kind, tt)
        values = [v for _f, v in expand(track, frames)]
        return values[0] if len(set(values)) == 1 else values
    rot = gfbanm._rot_track(move.scalar(0, 'B'), move.table(1))
    pos = gfbanm._vec_track(move.scalar(2, 'B'), move.table(3), frames)
    assert rot and pos, f'{stem}: a transform track is missing'
    fov = lens_value(4)
    position = [v for _f, v in expand(pos, frames)]
    turns = [q for _f, q in expand(rot, frames)]
    if move.scalar(6, 'B') and len(set(turns)) == 1:
        point = [v for _f, v in expand(gfbanm._vec_track(move.scalar(6, 'B'), move.table(7), frames), frames)]
        ups = gfbanm._vec_track(move.scalar(4, 'B'), move.table(5), frames)
        turns = aimed(turns[0], position, point, [v for _f, v in expand(ups, frames)] if ups else None)
    return dict(fps=fps, frames=frames, near=in_metres(lens_value(0)), far=in_metres(lens_value(2)), fov=round(fov, 6) if isinstance(fov, float) else [round(v, 6) for v in fov],
                position=[[round(c * CM, 5) for c in v] for v in position],
                rotation=[[round(c, 6) for c in q] for q in turns])


def aimed(start, position, point, ups):
    """A camera's turn at every frame: it looks from `position` to `point`. The file's one turn `start` is the first frame's pose;
    one that does not look at the point there is the file's own framing and is kept at every frame (the evolution's cameras).
    `ups` (where the file gives one that is not zero) is what the picture's up leans to; elsewhere the start's own lean is kept."""
    def turned(q, v):
        x, y, z, w = q
        t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
        return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])

    def dot(a, b):
        return sum(i * j for i, j in zip(a, b))

    def lean(flat, up):
        return math.atan2(-dot(up, turned(flat, (1, 0, 0))), dot(up, turned(flat, (0, 1, 0))))

    looks = [tuple(a - b for a, b in zip(at, eye)) for eye, at in zip(position, point)]
    if not all(math.hypot(*way) > 1e-6 for way in looks):
        return [start] * len(position)
    if dot(turned(start, (0, 0, -1)), looks[0]) < math.cos(math.radians(0.5)) * math.hypot(*looks[0]):
        return [start] * len(position)
    ups = ups if ups and any(math.hypot(*up) > 1e-6 for up in ups) else None
    own = lean(looking(looks[0]), turned(start, (0, 1, 0)))
    out, last = [], start
    for i, way in enumerate(looks):
        up = ups[i] if ups and math.hypot(*ups[i]) > 1e-6 else None
        if way == looks[0] and up is None:
            q = start
        else:
            flat = looking(way)
            half = (lean(flat, up) if up else own) / 2
            x, y, z, w = flat
            s, c = math.sin(half), math.cos(half)
            q = (x * c + y * s, y * c - x * s, z * c + w * s, w * c - z * s)
        if dot(q, last) < 0:
            q = tuple(-v for v in q)
        out.append(q)
        last = q
    if all(min(max(abs(a - b) for a, b in zip(q, start)), max(abs(a + b) for a, b in zip(q, start))) < 1e-3 for q in out):      # never a tenth of a degree from the file's one turn: its own numbers
        return [start] * len(position)
    return out


def scalar_track(kind, tt):
    """A track of one number a frame (gfbanm.py's kinds: 1 fixed, 2 one a frame, 3 and 4 keyed by 16 and 8 bit frames): [(frame, value)]."""
    assert kind and tt is not None, 'a lens track is missing'
    if kind == 1:
        return [(0, tt.scalar(0, 'f'))]
    n, b = tt._vec(0)
    if kind == 2:
        return [(i, struct.unpack_from('<f', tt.d, b + 4 * i)[0]) for i in range(n)]
    frames = struct.unpack_from('<%d%s' % (n, 'H' if kind == 3 else 'B'), tt.d, b) if n else ()
    m, vb = tt._vec(1)
    return [(frames[i] if i < len(frames) else i, struct.unpack_from('<f', tt.d, vb + 4 * i)[0]) for i in range(m)]


def expand(track, frames):
    """A track's keys as one per frame 0..frames-1 (a fixed track repeats; a keyed one holds each key until the next)."""
    track = sorted(track)
    out = []
    k = 0
    for f in range(frames):
        while k + 1 < len(track) and track[k + 1][0] <= f:
            k += 1
        out.append((f, track[k][1]))
    return out


def convert(model_dir, name, out_path, folder=None, motion=None):
    """One effect model with its animation to .glb (the effects importer's way, from a folder of the demo's own layout;
    `folder`: its directory where that is not named as the model is; `motion`: its motion's file where that is not anm/<name>)."""
    import bntx
    import gfbanm
    import gfbmdl
    import gfpak
    import char2glb
    home = folder or name
    folder = os.path.join(model_dir, home, 'model')
    parts = [(name + '.gfbmdl', open(os.path.join(folder, name + '.gfbmdl'), 'rb').read())]
    for f in sorted(os.listdir(folder)):
        if f.endswith('.bntx'):
            parts.append((f, open(os.path.join(folder, f), 'rb').read()))
    clips = {}
    anim = motion or os.path.join(model_dir, home, 'anm', name + '.gfbanm')
    if os.path.exists(anim):
        clips['Play'] = gfbanm.load(open(anim, 'rb').read())
    original = gfpak.read
    gfpak.read = lambda path: [(i, data) for i, (_n, data) in enumerate(parts)]
    try:
        with tempfile.TemporaryDirectory() as tex:
            return char2glb.convert(f'effects/{name}.gfpak', out_path, texdir=os.path.join(tex, name), clips=clips)
    finally:
        gfpak.read = original


def glb_read(path):
    """A .glb's document and its binary chunk."""
    with open(path, 'rb') as f:
        data = f.read()
    size = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + size]), bytearray(data[28 + size:])


def glb_write(path, doc, body):
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    body = bytes(body) + b'\0' * (-len(body) % 4)
    chunk = struct.pack('<I4s', len(body), b'BIN\0') + body if body else b''
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(chunk)) + struct.pack('<I4s', len(text), b'JSON') + text + chunk)


def rows_of(doc, body, index):
    """The values of the accessor `index`, one tuple a row."""
    a = doc['accessors'][index]
    view = doc['bufferViews'][a['bufferView']]
    form = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
    wide = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
    at = view.get('byteOffset', 0) + a.get('byteOffset', 0)
    step = view.get('byteStride') or wide * struct.calcsize(form)
    return [struct.unpack_from('<%d%s' % (wide, form), body, at + i * step) for i in range(a['count'])]


def cut_below(doc, body, primitive, cut):
    """Takes from a mesh what lies under `cut`: each triangle cut at that height, the corners' other values between."""
    names = [n for n in primitive['attributes'] if doc['accessors'][primitive['attributes'][n]]['componentType'] == 5126]
    values = {n: rows_of(doc, body, primitive['attributes'][n]) for n in names}
    index = [r[0] for r in rows_of(doc, body, primitive['indices'])] if 'indices' in primitive else list(range(len(values['POSITION'])))
    out, triangles = {n: [] for n in names}, []
    for t in range(0, len(index) - 2, 3):
        corners = [{n: values[n][i] for n in names} for i in index[t:t + 3]]
        kept = []
        for a, b in zip(corners, corners[1:] + corners[:1]):
            high_a, high_b = a['POSITION'][1] - cut, b['POSITION'][1] - cut
            if high_a >= 0:
                kept.append(a)
            if high_a * high_b < 0:
                u = high_a / (high_a - high_b)
                kept.append({n: tuple(x + (y - x) * u for x, y in zip(a[n], b[n])) for n in names})
        first = len(out['POSITION'])
        for corner in kept:
            for n in names:
                out[n].append(corner[n])
        for i in range(1, len(kept) - 1):
            triangles += [first, first + i, first + i + 1]

    def add(data, accessor):
        body.extend(b'\0' * (-len(body) % 4))
        doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(body), 'byteLength': len(data)})
        body.extend(data)
        doc['accessors'].append(dict(accessor, bufferView=len(doc['bufferViews']) - 1))
        return len(doc['accessors']) - 1

    attributes = {}
    for n in names:
        rows = out[n]
        accessor = {'componentType': 5126, 'count': len(rows), 'type': doc['accessors'][primitive['attributes'][n]]['type']}
        if n == 'POSITION':
            accessor['min'], accessor['max'] = [min(c) for c in zip(*rows)], [max(c) for c in zip(*rows)]
        attributes[n] = add(struct.pack('<%df' % (len(rows) * len(rows[0])), *[v for r in rows for v in r]), accessor)
    primitive['attributes'] = attributes
    primitive['indices'] = add(struct.pack('<%dI' % len(triangles), *triangles), {'componentType': 5125, 'count': len(triangles), 'type': 'SCALAR'})
    doc['buffers'][0]['byteLength'] = len(body)


# The made room's walls end at 3.2 m (the room's centimetres): Let's Go's wall and its frame go on above that.
WALL_TOP = 320.0
WALL_MATERIALS = ('wall', 'flame')


def wall_parts(doc, node):
    """The primitives of a node that is a wall or its frame standing from the made room's floor to above the made wall."""
    if 'mesh' not in node or 'meshes' not in doc:
        return []
    found = []
    for p in doc['meshes'][node['mesh']].get('primitives', []):
        if 'material' not in p or not doc['materials'][p['material']].get('name', '').startswith(WALL_MATERIALS):
            return []
        a = doc['accessors'][p['attributes']['POSITION']]
        if not a['min'][1] < WALL_TOP < a['max'][1]:
            return []
        found.append(p)
    return found


def keep_nodes(path, names):
    """Takes the mesh from every node of the .glb not named in `names`, but for the room's walls above the made wall's top."""
    doc, body = glb_read(path)
    for node in doc.get('nodes', []):
        if node.get('name', '') not in names:
            walls = wall_parts(doc, node)
            for primitive in walls:
                cut_below(doc, body, primitive, WALL_TOP)
            if not walls:
                node.pop('mesh', None)
                node.pop('skin', None)
    glb_write(path, doc, body)


def turned(q, v):
    """`v` turned by the quaternion `q` [x, y, z, w]."""
    n = math.sqrt(sum(c * c for c in q)) or 1.0
    x, y, z, w = (c / n for c in q)
    t = [2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])]
    return [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]


def joint_at(path, name, seconds):
    """Where the joint `name` of a made model stands `seconds` into its motion, in the room's metres; None where there is none."""
    doc, body = glb_read(path)
    nodes = doc.get('nodes', [])
    at = next((i for i, n in enumerate(nodes) if n.get('name') == name), None)
    if at is None:
        return None
    moved = {}
    for motion in doc.get('animations', [])[:1]:
        for channel in motion['channels']:
            sampler = motion['samplers'][channel['sampler']]
            times = [r[0] for r in rows_of(doc, body, sampler['input'])]
            values = rows_of(doc, body, sampler['output'])
            j = max(0, max((i for i, t in enumerate(times) if t <= seconds), default=0))
            k = min(j + 1, len(times) - 1)
            u = 0.0 if times[k] <= times[j] else max(0.0, min(1.0, (seconds - times[j]) / (times[k] - times[j])))
            b = values[k]
            if channel['target']['path'] == 'rotation' and sum(x * y for x, y in zip(values[j], b)) < 0:
                b = [-v for v in b]
            moved[(channel['target']['node'], channel['target']['path'])] = [x + (y - x) * u for x, y in zip(values[j], b)]
    parent = {c: i for i, n in enumerate(nodes) for c in n.get('children', [])}
    point = [0.0, 0.0, 0.0]
    while at is not None:
        scale, rotation, shift = (moved.get((at, key), nodes[at].get(key, none))
                                  for key, none in (('scale', [1, 1, 1]), ('rotation', [0, 0, 0, 1]), ('translation', [0, 0, 0])))
        point = [a + b for a, b in zip(turned(rotation, [p * s for p, s in zip(point, scale)]), shift)]
        at = parent.get(at)
    return point


def looking(way):
    """The turn of a camera (it looks along its -Z) that looks along `way`, with no roll."""
    yaw = math.atan2(-way[0], -way[2])
    pitch = math.asin(way[1] / math.hypot(*way))
    s, c, t, u = math.sin(yaw / 2), math.cos(yaw / 2), math.sin(pitch / 2), math.cos(pitch / 2)
    return [round(v, 6) for v in (c * t, s * u, -s * t, c * u)]


def motion_of(manifest, out_dir, who):
    """(the made model, the scene frame its motion starts at) of the actor `who`; None where it is not made."""
    for clip in manifest['clips']:
        stem = clip['name'].rsplit('.', 1)[0]
        path = os.path.join(out_dir, 'models', stem + '.glb')
        if stem.endswith(who) and os.path.isfile(path):
            return path, clip['start']
    return None


# The scene's frames of the face shot: Let's Go's camera frames the partner beside its player there, and FireRed has none.
FACE_SHOT = range(600, 714)


def face_shot(manifest, out_dir):
    """The camera, from its own place and with its own lens, turned onto RED's head for the face shot's frames."""
    red = motion_of(manifest, out_dir, 'tr0001')
    camera = manifest['camera']
    frames = [f for f in FACE_SHOT if f < min(len(camera['position']), len(camera['rotation']))]
    if not red or not frames:
        return
    turns = list(camera['rotation'])
    for frame in frames:
        head = joint_at(red[0], 'Head', (frame - red[1]) / 60.0)
        if head is None:
            return
        turns[frame] = looking([h - p for h, p in zip(head, camera['position'][frame])])
    camera['rotation'] = turns


CELL = 'sequence/ev0330_masaki.bseq'     # BILL's cell separator


def cell_manifest(seq, lens):
    """cell.json as `cell_scene` reads it, from the cell separator's sequence bytes and its one camera (`camera_of`)."""
    listed = scene(seq)
    return dict(frames=struct.unpack_from('<I', seq, 12)[0],
                camera={k: lens[k] for k in ('position', 'rotation', 'fov', 'near', 'far')}, **listed)


def slots_of(data, out_dir, shared=None, infos=None):
    """Each emitter of a particle file's bytes with its picture slots, the pictures saved in `out_dir`; one whose picture lies
    in another effect's file is given it from the files under `shared`."""
    import import_letsgo_effects as fx
    import lg_particle
    read = lg_particle.read(data)
    wanted = {(s['picture'], fx.form_of(s)) for e in read['emitters'] for s in e['slots']}
    os.makedirs(out_dir, exist_ok=True)
    files = fx.export_pictures(data, read, wanted, out_dir, {}, {}) if wanted and read['bntx'] else {}
    # (how a card thins by what stands behind it, and near the lens, goes with its pictures: left out, every card was drawn hard)
    out = [dict(name=e['name'], **{k: e[k] for k in ('soft', 'near_fade') if k in e},
                slots=[dict(s, file=files.get((s['picture'], fx.form_of(s)))) for s in e['slots']]) for e in read['emitters']]
    if shared:
        from moves import made
        for (i, _name), worn in made.give_borrowed(None, data, os.path.dirname(out_dir), {} if infos is None else infos, folder=shared).items():
            out[i]['slots'].insert(0, dict(slot=0, file=os.path.splitext(os.path.basename(worn['file']))[0], across=worn['across'], down=worn['down'], frames=worn['frames']))
    return out


def worn(name, emitters, slots, infos, out_dir):
    """The emitters of the particle file `name` with their pictures, as the moves' maker wears and draws them (`made.merge`,
    `made.lay`: a picture of one channel is its colour and cover, not a grey square); `infos` {picture: {map, fmt}}."""
    from moves import made
    files = made.merge({'steps': []}, {name: emitters}, {name: {'emitters': slots}})['files']
    for e, told in zip(files[name], slots):
        if told['name'] == e['name'] and 'near_fade' in told:     # nothing draws it yet
            e['near_fade'] = told['near_fade']
    made.lay(files, {name: infos}, out_dir)
    made.square_ends(files, out_dir)
    return files[name]


# The cottage's own room: the made cottage is already it (with its furniture), so its model is not written over it.
# BILL's room is the made world's own; of the scene's copy only what it adds for its cameras is drawn.
ROOM = 'r025r0101'


def with_pictures(emitters, slots):
    """The emitters with their first picture, as the moves' maker wears it (`pictures/<stem>.png`)."""
    for i, e in enumerate(emitters):
        told = slots[i]['slots'] if i < len(slots) and slots[i]['name'] == e['name'] else []
        first = next((s for s in told if s.get('file')), None)
        if first:
            e['picture'] = {'file': 'pictures/%s.png' % first['file'], 'across': first.get('across') or 1, 'down': first.get('down') or 1,
                            'frames': first.get('frames') or 1}
    return emitters


# Who the sequence's motions move, and the pack the game keeps each in (bin/archive/). Of the partner's two, PIKACHU (bd0001) is made,
# drawn when it follows RED; FireRed has no partner EEVEE. The two players are FireRed's own, RED and GREEN, as the field draws them.
ACTORS = {'tr0001': 'chara/data/tr/tr0022_00_red', 'tr0002': 'chara/data/tr/tr0023_00_green',
          'tr0006': 'chara/data/tr/tr0006_00_masaki', 'pm0033': 'pokemon/pm0033_00', 'bd0001': 'chara/data/bd/bd0001_00_pikachu', 'bd0002': 'chara/data/bd/bd0002_00_eievui'}
# FireRed's Pokemon is CLEFAIRY: it takes the path Let's Go's NIDORINO is moved on, with its own motions (their bones differ).
STANDS = {'pm0033': 'pokemon/pm0035_00'}


def path_of(motion, rest, bind):
    """[[x, y, z, yaw, walking]] a frame, in metres and radians: where a motion carries a Pokemon's Waist (`rest`: its height when
    standing, `bind`: its turn then), how high above that it is, the way it faces and whether it goes along. A jump of over 2 m in
    a frame ends it (the motion's last key puts the model back at the room's origin)."""
    waist = motion['bones']['Waist']

    def at(keys, frame):
        before = keys[0]
        for f, v in keys:
            if f > frame:
                u = (frame - before[0]) / max(1e-9, f - before[0])
                return [a + (b - a) * u for a, b in zip(before[1], v)]
            before = (f, v)
        return before[1]

    out, last = [], None
    for frame in range(motion['frames']):
        x, y, z = at(waist['trans'], frame)
        if last and math.hypot(x - last[0], z - last[1]) > 200:
            break
        ax, ay, az, aw = at(waist['rot'], frame)
        n = math.sqrt(ax * ax + ay * ay + az * az + aw * aw) or 1.0
        ax, ay, az, aw = ax / n, ay / n, az / n, aw / n
        bx, by, bz, bw = -bind[0], -bind[1], -bind[2], bind[3]
        qx = aw * bx + ax * bw + ay * bz - az * by
        qy = aw * by - ax * bz + ay * bw + az * bx
        qz = aw * bz + ax * by - ay * bx + az * bw
        qw = aw * bw - ax * bx - ay * by - az * bz
        # the way the turn from the standing pose points +Z, about turned (read: it is the way the Pokemon walks)
        yaw = math.atan2(-2 * (qx * qz + qw * qy), -(1 - 2 * (qx * qx + qy * qy)))
        walking = int(bool(last) and math.hypot(x - last[0], z - last[1]) > 0.5)
        out.append([x / 100, max(0.0, y - rest) / 100, z / 100, yaw, walking])
        last = (x, z)
    return out


def nidorino_path(motion, pack):
    """`path_of` the scene's motion file for the Pokemon whose pack that motion was made for."""
    import char2glb
    import gfbanm
    import gfbmdl
    import gfpak
    model = next(gfbmdl.load(d) for _, d in gfpak.read(pack) if d[:4] == b'\x20\x00\x00\x00')
    waist = next(b for b in model['bones'] if b['name'] == 'Waist')
    with open(motion, 'rb') as f:
        return path_of(gfbanm.load(f.read()), waist['trans'][1], char2glb.quat_xyz(*waist['rot']))


def stand_clips(named):
    """A Pokemon's standing and walking motions, in that order (the screen asks for them by place: 0 and 1)."""
    from import_letsgo_pokemon import clips_from_named
    clips = clips_from_named(named)
    return {'Idle': clips['FieldIdle'] or clips['Idle'], 'Walk': clips['Walk']}


def worn_by(motion, waist, own):
    """A scene's motion for a person it was not made for: the turns are the skeleton's they share, its Waist is raised by what the body is
    taller (`waist`: this body's height of it, `own`: the height the motion was made for), and no other joint is moved off its own body."""
    bones = {}
    for name, track in motion['bones'].items():
        keys = track.get('trans')
        if name == 'Waist' and keys:
            keys = [(f, (v[0], v[1] * waist / own, v[2])) for f, v in keys]
        elif name != 'Origin':
            keys = None
        bones[name] = dict(track, trans=keys)
    return dict(motion, bones=bones)


# How high the Waist of the two players stands whom the scene's motions were made for (tr0001, tr0002).
PLAYER_WAIST = 58.7


def waist_of(pack):
    import gfbmdl
    import gfpak
    model = next(gfbmdl.load(d) for _, d in gfpak.read(pack) if d[:4] == b'\x20\x00\x00\x00')
    return next(b for b in model['bones'] if b['name'] == 'Waist')['trans'][1]


def not_worn(names, standing):
    """The parts of a model that are not drawn: what its standing motion hides (PIKACHU's eyelids) and, of the partner's model, the parts
    Let's Go puts on only when the player dresses him: the hairstyles, and the second tail (the female's: a reading)."""
    hidden = {name for name in names if standing.get(name) is False}
    return hidden | {name for name in names if re.match(r'bd\d+_\d+_hair\d+Skin_vis$', name) or re.match(r'bd\d+_01_tailSkin_vis$', name)}


def parts_not_worn(pack):
    import anim_names
    import gfbmdl
    import gfpak
    files = gfpak.read(pack)
    model = next(gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00')
    idle = stand_clips(anim_names.resolve(files, gfpak.name_hashes(pack))).get('Idle')
    idle = idle[0] if isinstance(idle, tuple) else idle
    return not_worn([bone['name'] for bone in model['bones']], (idle or {}).get('visible', {}))


def actor(pack, motion, out_path):
    """One of the scene's people or Pokemon: the game's own pack (model and pictures) with the scene's motion for it, to .glb; with
    no motion, its own standing and walking ones."""
    import char2glb
    import gfbanm
    if motion is None:
        import anim_names
        import gfpak
        clips = stand_clips(anim_names.resolve(gfpak.read(pack), gfpak.name_hashes(pack)))
    else:
        with open(motion, 'rb') as f:
            clips = {'Play': gfbanm.load(f.read())}
        if any(player in motion for player in ('tr0001', 'tr0002')):
            clips = {'Play': worn_by(clips['Play'], waist_of(pack), PLAYER_WAIST)}
    # Its Origin goes where the scene takes it: BILL comes out of the smoke, the player runs from the computer.
    return char2glb.convert(pack, out_path, clips=clips, travels=motion is not None, hide=parts_not_worn(pack))


def cell_waves(romfs, out_dir, cues, sounds=None):
    """The scene's cues as Let's Go's own waves (made/sounds/, the moves' way): {cue: files}. A cue that does not read (the music's
    switch back) and every cue where Setup brought no decoder have none."""
    from moves import made, wwise
    sounds = sounds or wwise.of_game(os.path.join(romfs, *made.LG_BANKS.split('/')), "Let's Go's")
    if not sounds:
        return {}
    steps = [{'do': 'sound', 'cue': name} for _, name in cues]
    wwise.give_waves({'steps': steps}, *sounds, out_dir, 'lg')
    return {s['cue']: s['waves'] for s in steps if s.get('waves')}


def placed_emitters(data, read):
    """The scene's emitters, each that does not move standing at its own place in the room (`read` with `world`): read from no
    place, the slide's smoke lay 7 m from where it rises. A part with a path keeps its own. A part its file does not mark to
    fire once goes on as long as its effect is shown (the machine's windows, lit for 20 frames, were then dark)."""
    emitters = read(data)
    for e, there in zip(emitters, read(data, world=True)):
        if 'path' not in e and 'path' in there:
            e['path'] = there['path']
        # Where the world's reading keeps a mesh that fires once going too, it gives it its life for its count of frames: not here.
        if there.get('loop') and there.get('every') == e.get('every'):
            e.update({k: there[k] for k in ('loop', 'every', 'duration') if k in there})
    return emitters


def unseen_offsets(emitters, out_dir):
    """An emitter whose picture holds two offsets (red and green, no blue, no see-through: where the screen behind it is bent
    from) is shown by nothing here: drawn as a colour it laid a yellow sheet over the whole picture. One the maker reads as
    bending the scene behind it (`bend`) is drawn so, and stays."""
    from PIL import Image
    for e in emitters:
        file = e.get('picture', {}).get('file')
        if 'bend' in e or not file or not os.path.isfile(os.path.join(out_dir, file)):
            continue
        with Image.open(os.path.join(out_dir, file)) as img:
            red, green, blue, alpha = img.convert('RGBA').getextrema()
        if blue == (0, 0) and alpha == (255, 255) and red[0] != red[1] and green[0] != green[1]:
            e['alpha'] = [[0.0, 0.0]]
    return emitters


# Of its colour, what the computer's light adds to the wall behind in Let's Go's own frame (+45, +57, +50 of 203, 255, 255: a reading).
SCREEN_LIGHT = 0.22


def screen_lights(emitters):
    """A light of the scene lights what is there: added, never laid over it, at the computer's light's share. A light card is told
    by its picture (the soft blur mask) under whatever name; the computer's own is a round one named `light`."""
    for e in emitters:
        card = 'blurmask' in e.get('picture', {}).get('file', '') and e.get('blend') in ('over', 'add')
        if card or (e.get('name') == 'light' and e.get('blend') == 'over'):
            e['blend'] = 'add'
            e['alpha'] = [[k[0], round(k[1] * SCREEN_LIGHT, 4)] for k in e['alpha']]
    return emitters


# The stage's own motion carries things off for its cameras: the made room's cup, lamp, east shelf and sofa set, and the parts it adds.
MOVERS = ('cup01_01', 'lamp01_01', 'r025r0101_shelf_01', 'r025r0101_sofa_set')
ADDED_UNDER = 'demo_model'      # the joint every added part hangs on
LAMP_IN_THE_ROOM = 'ddb4428f622967b767e4798de'      # the made room's name for the lamp, matched by its box (a reading)


def hung_on(model, joint):
    """The names of the parts of a model (gfbmdl.load) that hang on the joint `joint` or below it."""
    bones = model['bones']

    def under(i):
        while i is not None and i >= 0:
            if bones[i]['name'] == joint:
                return True
            i = bones[i].get('parent', -1)
        return False
    return [bones[g['bone']]['name'] for g in model['groups'] if under(g['bone'])]


def added_parts(model):
    """The nodes of the stage's .glb that Let's Go adds to the room for its cameras."""
    return {'mesh_' + name for name in hung_on(model, ADDED_UNDER)}


def stage_moves(model, motion):
    """[{nodes, keys: [[frame, x, y, z]]}]: what the stage's motion (gfbanm.load) moves off its place, the offsets in metres from each
    frame on; the made room's nodes, and the stage's own added parts."""
    rest = {b['name']: b.get('trans', (0.0, 0.0, 0.0)) for b in model['bones']}
    out = []
    for joint in MOVERS + (ADDED_UNDER,):
        track = motion['bones'].get(joint, {}).get('trans')
        if not track or joint not in rest:
            continue
        keys = []
        for frame, value in track:
            off = [round((v - r) * CM, 4) + 0.0 for v, r in zip(value, rest[joint])]
            if not keys or keys[-1][1:] != off:
                keys.append([int(frame)] + off)
        if not any(any(k[1:]) for k in keys):
            continue
        nodes = sorted(added_parts(model)) if joint == ADDED_UNDER else hung_on(model, joint)
        out.append(dict(nodes=nodes + ([LAMP_IN_THE_ROOM] if joint == 'lamp01_01' else []), keys=keys))
    return out


def dress_parts(path, pictures):
    """Gives the materials of the .glb their picture (`pictures`: {material name: image}), inside the file."""
    doc, body = glb_read(path)
    for material in doc.get('materials', []):
        image = pictures.get(material.get('name'))
        if image is None:
            continue
        held = io.BytesIO()
        image.save(held, format='PNG')
        body += b'\0' * (-len(body) % 4)
        doc.setdefault('bufferViews', []).append(dict(buffer=0, byteOffset=len(body), byteLength=len(held.getvalue())))
        body += held.getvalue()
        doc.setdefault('images', []).append(dict(bufferView=len(doc['bufferViews']) - 1, mimeType='image/png'))
        doc.setdefault('textures', []).append(dict(source=len(doc['images']) - 1))
        material['pbrMetallicRoughness'] = dict(baseColorTexture=dict(index=len(doc['textures']) - 1), metallicFactor=0.0, roughnessFactor=1.0)
        if image.mode == 'RGBA' and image.getextrema()[3][0] < 255:
            material['alphaMode'] = 'MASK'
    doc.setdefault('buffers', [{}])[0]['byteLength'] = len(body) + (-len(body) % 4)
    glb_write(path, doc, body)


def stage_pictures(model, folder):
    """{material name: its first picture} of the stage's materials, from the .bntx files beside the model."""
    import bntx
    found, read = {}, {}
    for material in model['materials']:
        maps = material.get('maps') or []
        if not maps:
            continue
        name = model['textures'][maps[0][1]]
        path = os.path.join(folder, name + '.bntx')
        if name not in read:
            read[name] = None
            if os.path.isfile(path):
                with open(path, 'rb') as f:
                    one = next((t for t in bntx.textures(f.read()) if t['name'] == name), None)
                if one and one['fmt'] >> 8 in bntx.FMTS:
                    read[name] = bntx.to_image(one)
        if read[name] is not None:
            found[material['name']] = read[name]
    return found


def stage_model(path):
    import gfbmdl
    with open(path, 'rb') as f:
        return gfbmdl.load(f.read())


def stage(folder, anime, name, out_path):
    """The stage's .glb with only what it adds (and the walls above the made wall), each part with its picture; returns what its motion
    moves (stage_moves)."""
    import gfbanm
    model = stage_model(os.path.join(folder, name + '.gfbmdl'))
    keep_nodes(out_path, added_parts(model))
    dress_parts(out_path, stage_pictures(model, folder))
    if not os.path.isfile(anime):
        return []
    with open(anime, 'rb') as f:
        return stage_moves(model, gfbanm.load(f.read()))


PLAYERS = ('tr0001', 'tr0002')


def motion_name(who, clip):
    """The motion file of an actor: the two players have one for each partner, and Pikachu's (_p) is taken, as its camera is."""
    return clip + ('_motion01_p.gfbanm' if who in PLAYERS else '_motion01.gfbanm')


def own_camera(manifest):
    """Keeps Let's Go's own turns of the face shot (`camera_own`), for when the partner is drawn there."""
    turns = manifest['camera']['rotation']
    manifest['camera_own'] = dict(first=FACE_SHOT[0], rotation=[turns[f] for f in FACE_SHOT if f < len(turns)])


def build_cell(romfs, out_dir, read_camera=camera, read_particles=None, read_slots=None, convert_model=None, convert_actor=None, sounds=None, read_path=None, read_infos=None):
    """assets/letsgo_effects/cell/: BILL's cell separator (`cell_scene`), from the player's own file: cell.json with the particle
    files' emitters, their pictures, the effect models the sequence names, and its people and Pokemon each with the sequence's own
    motion (models/<motion's name>.glb)."""
    convert_model = convert_model or convert
    convert_actor = convert_actor or actor
    read_path = read_path or nidorino_path
    if read_particles is None:
        from moves import lg_particles
        read_particles = lambda data: placed_emitters(data, functools.partial(lg_particles.read, first_speed=True))
    demo = os.path.join(romfs, DEMO)
    infos = {}
    real = read_slots is None
    read_slots = read_slots or (lambda data, out: slots_of(data, out, os.path.join(demo, 'res', 'effect'), infos))
    if read_infos is None:
        import lg_particle
        read_infos = (lambda data: dict(lg_particle.read(data)['pictures'])) if real else (lambda data: {})
    seq = open(os.path.join(demo, CELL), 'rb').read()
    paths = [p['path'] for p in sequence(seq)['paths']]
    lens = next(p for p in paths if p.endswith('_p.gfbcama'))
    manifest = cell_manifest(seq, read_camera(os.path.join(demo, 'res', os.path.dirname(lens)), os.path.basename(lens)[:-len('.gfbcama')]))
    # A following EEVEE has Let's Go, Eevee's version of the scene: its own camera and its own motions of the player.
    eevee = next((p for p in paths if p.endswith('_e.gfbcama')), None)
    if eevee:
        shot = cell_manifest(seq, read_camera(os.path.join(demo, 'res', os.path.dirname(eevee)), os.path.basename(eevee)[:-len('.gfbcama')]))
        manifest['camera_eevee'] = shot['camera']
    manifest['files'], manifest['models'], manifest['paths'] = {}, [], {}
    for p in paths:
        model = re.fullmatch(r'(.+)/([^/]+)/model/([^/]+)\.gfbmdl', p)
        if p.endswith('.ptcl'):
            data = open(os.path.join(demo, 'res', p), 'rb').read()
            infos.clear()
            infos.update(read_infos(data))
            slots = read_slots(data, os.path.join(out_dir, 'pictures'))
            manifest['files'][os.path.basename(p)] = screen_lights(unseen_offsets(worn(os.path.basename(p), read_particles(data), slots, infos, out_dir), out_dir))
        elif model:
            root, home, name = model.groups()
            # written under the name of the motion that moves it (`cell_screen` asks by the clip's), its own where none does
            clip = next((os.path.basename(q)[:-len('.gfbanmcfg')] for q in paths if q.startswith('%s/%s/' % (root, home)) and q.endswith('.gfbanmcfg')), name)
            if clip not in manifest['models']:
                os.makedirs(os.path.join(out_dir, 'models'), exist_ok=True)
                convert_model(os.path.join(demo, 'res', root), name, os.path.join(out_dir, 'models', clip + '.glb'), home,
                              os.path.join(demo, 'res', root, home, 'anime', clip + '.gfbanm'))
                if home == ROOM:
                    manifest['moved'] = stage(os.path.join(demo, 'res', root, home, 'model'), os.path.join(demo, 'res', root, home, 'anime', clip + '.gfbanm'),
                                              name, os.path.join(out_dir, 'models', clip + '.glb'))
                manifest['models'].append(clip)
    for p in paths:
        moved = re.fullmatch(r'(.+)/([^/]+)/anime/([^/]+)\.gfbanmcfg', p)
        if moved and moved.group(2) in ACTORS:
            root, who, clip = moved.groups()
            anime = os.path.join(demo, 'res', root, who, 'anime')
            motion = os.path.join(anime, motion_name(who, clip))
            os.makedirs(os.path.join(out_dir, 'models'), exist_ok=True)
            pack = os.path.join(romfs, 'bin', 'archive', *ACTORS[who].split('/')) + '.gfpak'
            if who in STANDS:
                manifest['paths'][clip + '.gfbanmcfg'] = read_path(motion, pack)
                pack, motion = os.path.join(romfs, 'bin', 'archive', *STANDS[who].split('/')) + '.gfpak', None
            convert_actor(pack, motion, os.path.join(out_dir, 'models', clip + '.glb'))
            manifest['models'].append(clip)
            if eevee and who in PLAYERS:
                convert_actor(pack, os.path.join(anime, clip + '_motion01_e.gfbanm'), os.path.join(out_dir, 'models', clip + '_e.glb'))
                manifest['models'].append(clip + '_e')
    own_camera(manifest)
    face_shot(manifest, out_dir)
    manifest['waves'] = cell_waves(romfs, out_dir, manifest['cues'], sounds)
    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, 'cell.json'), 'w', encoding='utf-8') as f:
        json.dump(manifest, f, separators=(',', ':'))
    return manifest


def build(romfs, out_dir):
    demo = os.path.join(romfs, DEMO)
    seq = sequence(open(os.path.join(demo, SEQUENCE), 'rb').read())
    res = os.path.join(demo, 'res')
    effect = os.path.join(res, 'effect', 'sd9130_trade')
    models, cameras, particles = [], {}, []
    os.makedirs(os.path.join(out_dir, 'models'), exist_ok=True)
    for p in seq['paths']:
        path = p['path']
        m = re.fullmatch(r'effect/sd9130_trade/([^/]+)/model/\1\.gfbmdl', path)
        if m and not any(x['name'] == m.group(1) for x in models):
            name = m.group(1)
            info = convert(effect, name, os.path.join(out_dir, 'models', name + '.glb'))
            models.append(dict(name=name, file=f'models/{name}.glb', start=p['start'], end=p['end'], track=p['track'],
                               clip='Play' if 'Play' in (info.get('clips') or []) else None, sha256=hashlib.sha256(open(os.path.join(out_dir, 'models', name + '.glb'), 'rb').read()).hexdigest()))
        c = re.fullmatch(r'sd9130_trade/camera/(sd9130_(p[12]_s0[123])_cam)\.gfbcama', path)
        if c:
            cameras[c.group(2)] = dict(start=p['start'], **camera(os.path.join(res, 'sd9130_trade', 'camera'), c.group(1)))
        if path.endswith('.ptcl'):
            particles.append(dict(name=os.path.basename(path)[:-5], start=p['start'], end=p['end'], track=p['track']))
    # The sound cues keep only their timing (Let's Go's sounds are not used).
    manifest = dict(fps=FPS, frames=seq['frames'], models=models, cameras=cameras, particles=particles,
                    cues=[dict(name=c['name'], start=c['start']) for c in seq['cues'] if c['name'].startswith('Play_')])
    with open(os.path.join(out_dir, 'trade.json'), 'w', encoding='utf-8') as f:
        json.dump(manifest, f, separators=(',', ':'))
        f.write('\n')
    return manifest


def build_if_present(romfs, out_dir):
    """build(), or None when this Let's Go file has no trade scene (then the game plays the plain one). A scene that is there and cannot be made
    raises: the caller must not go on as if it had been made (Setup would record the recipe and never try again)."""
    if os.path.isfile(os.path.join(romfs, DEMO, CELL)):     # BILL's cell separator stands beside the trade's folder
        build_cell(romfs, os.path.join(os.path.dirname(out_dir), 'cell'))
    if not os.path.isfile(os.path.join(romfs, DEMO, SEQUENCE)):
        return None
    return build(romfs, out_dir)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    m = build(sys.argv[1], sys.argv[2])
    print(f'Let\'s Go trade scene: {len(m["models"])} models, {len(m["cameras"])} cameras, {len(m["particles"])} particle files, {m["frames"]} frames')


if __name__ == '__main__':
    main()
