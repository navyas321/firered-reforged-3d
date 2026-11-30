"""Where every imported model stands against the floor, as the game places it (D-318: "no one is sinking").

usage: python floor_check.py [assets dir] [--json out.json]
The game stands a model's origin on the ground (src/models.rs: a person, a thing or a roaming Pokemon at the ground of
its tile plus 0.025; a Pokemon in battle at its stage spot) at the manifest's scale (1 unless the people table gives a
size), and plays its clips on the glb's own joints. So the lowest point of the drawn model, posed by the glb at each
moment of the clip the game plays there, against the origin, is where it stands against the floor. Clips measured:
- a person or a thing: Idle (its standing clip), or the bind pose when it has none;
- a Pokemon in the world: its world idle (FieldIdle when the manifest says field_idle, else Idle), Walk and Run;
- a Pokemon in battle: Idle.
Meshes the glb marks lg_hidden are not drawn by the game and not measured. Per clip: the usual lowest point (median
over the clip) and the deepest moment, metres, negative under the floor; for a Pokemon's walk and run, where what it
stands on stands as a whole (D-327): its standing vertices (those within 3 cm of its lowest point in the world idle's
median moment), each at its usual height over the clip (its median over the moments), and the median of those; the
standing vertices under the floor while the whole is not (a drip the walk parks under the ground, a tail tip that
drags), by mesh and joint; and every deepest moment more than 3 cm under, with the joint that carries the lowest vertex.
"""
import json, math, os, struct, sys
import numpy as np

FIELD_OFFSET_M = 0.025


def load(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    m = struct.unpack_from('<I', d, 20 + n)[0]
    return j, d[28 + n:28 + n + m]


def accessor(j, b, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    off = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    comps = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[a['type']]
    dt = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']]
    stride = v.get('byteStride')
    size = np.dtype(dt).itemsize * comps
    if stride and stride != size:
        raw = np.frombuffer(b, dtype='u1', count=stride * (a['count'] - 1) + size, offset=off)
        rows = np.stack([raw[k * stride:k * stride + size] for k in range(a['count'])])
        arr = rows.view(dt).astype(np.float64)
    else:
        arr = np.frombuffer(b, dtype=dt, count=a['count'] * comps, offset=off).astype(np.float64)
    return arr.reshape(a['count'], comps) if comps > 1 else arr


def quat_matrix(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def trs(t, q, s):
    m = np.eye(4)
    m[:3, :3] = quat_matrix(q) * np.asarray(s)[None, :]
    m[:3, 3] = t
    return m


def sample(times, vals, t, rotation):
    if t <= times[0]:
        return vals[0]
    if t >= times[-1]:
        return vals[-1]
    k = int(np.searchsorted(times, t)) - 1
    f = (t - times[k]) / (times[k + 1] - times[k])
    a, c = vals[k], vals[k + 1]
    if rotation:
        if np.dot(a, c) < 0:
            c = -c
        v = a + (c - a) * f
        return v / (np.linalg.norm(v) or 1.0)
    return a + (c - a) * f


class Model:
    def __init__(self, path):
        self.j, self.b = load(path)
        j = self.j
        self.parent = {c: i for i, nd in enumerate(j['nodes']) for c in nd.get('children', [])}
        self.anims = {a['name']: a for a in j.get('animations', [])}
        self.channels = {}
        for name, a in self.anims.items():
            chans = []
            for ch in a['channels']:
                s = a['samplers'][ch['sampler']]
                chans.append((ch['target']['node'], ch['target']['path'], accessor(j, self.b, s['input']), accessor(j, self.b, s['output'])))
            self.channels[name] = chans
        self.prims = []
        for ni, nd in enumerate(j['nodes']):
            if 'mesh' not in nd or (nd.get('extras') or {}).get('lg_hidden'):
                continue
            for p in j['meshes'][nd['mesh']]['primitives']:
                at = p['attributes']
                pos = accessor(j, self.b, at['POSITION'])
                skin = None
                if 'JOINTS_0' in at and 'skin' in nd:
                    sk = j['skins'][nd['skin']]
                    ibm = accessor(j, self.b, sk['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
                    skin = (sk['joints'], ibm, accessor(j, self.b, at['JOINTS_0']).astype(int), accessor(j, self.b, at['WEIGHTS_0']))
                self.prims.append((ni, np.hstack([pos, np.ones((len(pos), 1))]), skin))

    def length(self, clip):
        chans = self.channels.get(clip)
        return max(float(t.max()) for _, _, t, _ in chans) if chans else None

    def world(self, clip, t):
        nodes = self.j['nodes']
        local = [[np.array(nd.get('translation', [0, 0, 0]), float), np.array(nd.get('rotation', [0, 0, 0, 1]), float),
                  np.array(nd.get('scale', [1, 1, 1]), float)] for nd in nodes]
        for node, path, times, vals in self.channels.get(clip, []):
            local[node][{'translation': 0, 'rotation': 1, 'scale': 2}[path]] = np.asarray(sample(times, vals, t, path == 'rotation'), float)
        world = [None] * len(nodes)

        def w(i):
            if world[i] is None:
                m = trs(*local[i])
                world[i] = (w(self.parent[i]) @ m) if i in self.parent else m
            return world[i]
        return [w(i) for i in range(len(nodes))]

    def joint_names(self):
        """The name of the joint that carries most of each drawn vertex (the mesh's own node for a rigid mesh), in the
        order ys() gives the vertices."""
        names = [nd.get('name', '') for nd in self.j['nodes']]
        out = []
        for ni, hp, skin in self.prims:
            if skin is not None:
                joints, _, J, W = skin
                out += [names[joints[J[v, int(np.argmax(W[v]))]]] for v in range(len(hp))]
            else:
                out += [names[ni]] * len(hp)
        return out

    def mesh_names(self):
        """The mesh node's name of each drawn vertex, in the order ys() gives the vertices."""
        out = []
        for ni, hp, _ in self.prims:
            out += [self.j['nodes'][ni].get('name', '')] * len(hp)
        return out

    def ys(self, clip, t):
        """The height of every drawn vertex at moment t of the clip (the bind pose when the model has no such clip)."""
        world = self.world(clip, t)
        parts = []
        for ni, hp, skin in self.prims:
            if skin is not None:
                joints, ibm, J, W = skin
                jm = np.stack([world[jn] @ ibm[k] for k, jn in enumerate(joints)])
                y = np.zeros(len(hp))
                for k in range(4):
                    y += W[:, k] * np.einsum('nj,nj->n', jm[J[:, k]][:, 1, :], hp)
            else:
                y = hp @ world[ni][1, :]
            parts.append(y)
        return np.concatenate(parts) if parts else np.zeros(0)

    def clip_ys(self, clip, samples=60):
        """Every drawn vertex's height at evenly spaced moments of the clip: an array (moments, vertices)."""
        length = self.length(clip)
        if length is None:
            return self.ys(None, 0.0)[None, :]
        times = np.linspace(0.0, length, max(2, min(samples, int(round(length * 30)) + 1)))
        return np.stack([self.ys(clip, float(t)) for t in times])

    def lowest(self, clip, t):
        y = self.ys(clip, t)
        return float(y.min()) if len(y) else math.inf

    def clip_lows(self, clip, samples=60):
        """(usual lowest, deepest moment) over the clip, or over the bind pose when the model has no such clip."""
        lows = self.clip_ys(clip, samples).min(axis=1)
        return float(np.median(lows)), float(lows.min())


# D-318: a kind's standing parts are the vertices within this of its lowest point in its world idle's median moment
# (what it stands on); the floor allows this much under.
STANDING_BAND_M = 0.03
OFF_M = 0.03


def standing_whole(ys, stand, meshes, joints):
    """D-327: where what a kind stands on stands as a whole over a clip. ys: (moments, vertices) heights; stand: the
    standing vertices (a mask). Each standing vertex's usual height is its median over the moments; the whole stands at
    the median of those. Returns (whole, parts): parts are the standing vertices whose usual height is more than OFF_M
    under the floor, grouped as [mesh, joint, vertex count, deepest usual height]."""
    usual = np.median(ys[:, stand], axis=0)
    whole = float(np.median(usual))
    groups = {}
    for v, u in zip(np.flatnonzero(stand), usual):
        if u < -OFF_M:
            g = groups.setdefault((meshes[v], joints[v]), [0, 0.0])
            g[0] += 1
            g[1] = min(g[1], float(u))
    parts = [[mesh, joint, n, round(d, 4)] for (mesh, joint), (n, d) in sorted(groups.items(), key=lambda kv: kv[1][1])]
    return whole, parts


def check(assets):
    """Every manifest entry with a model file: {key: {kind, scale, float_m, clips: {place clip: [usual, deepest]},
    standing: {place clip: where its standing vertices stand as a whole (standing_whole)} (Pokemon walk and run),
    sunk_parts: [[place clip, mesh, joint, vertex count, depth]] (standing vertices under the floor, standing_whole),
    under: [[place clip, deepest, joint of the lowest vertex]] for every clip whose deepest moment is more than OFF_M
    under the floor}}."""
    manifest = json.load(open(os.path.join(assets, 'models', 'slice-models.json'), encoding='utf8'))
    out = {}
    for e in manifest:
        path = os.path.join(assets, *e['file'].split('/'))
        if not os.path.exists(path):
            continue
        m = Model(path)
        scale = e.get('scale', 1.0) or 1.0
        pokemon = bool(e.get('dex'))
        if pokemon:
            world_idle = 'FieldIdle' if e.get('field_idle') and 'FieldIdle' in m.anims else 'Idle'
            places = [('world ' + world_idle, world_idle)] + [('world ' + c, c) for c in ('Walk', 'Run') if c in m.anims] + [('battle Idle', 'Idle')]
        else:
            places = [('world ' + ('Idle' if 'Idle' in m.anims else 'bind pose'), 'Idle')]
        names = m.joint_names()
        meshes = m.mesh_names()
        clips, standing, sunk_parts, under = {}, {}, [], []
        stand = None
        for label, clip in places:
            ys = m.clip_ys(clip) * scale
            lows = ys.min(axis=1)
            usual, deepest = float(np.median(lows)), float(lows.min())
            clips[label] = [round(usual, 4), round(deepest, 4)]
            if stand is None:
                # The world idle's median moment: the one whose lowest point is nearest the usual lowest point.
                f = int(np.argmin(np.abs(lows - usual)))
                stand = ys[f] <= ys[f].min() + STANDING_BAND_M
            elif pokemon and label.split()[-1] in ('Walk', 'Run'):
                whole, parts = standing_whole(ys, stand, meshes, names)
                standing[label] = round(whole, 4)
                sunk_parts += [[label] + part for part in parts]
            if deepest < -OFF_M:
                f = int(np.argmin(lows))
                under.append([label, round(deepest, 4), names[int(np.argmin(ys[f]))]])
        out[e['key']] = dict(kind='pokemon' if pokemon else ('kit' if e['file'].startswith('letsgo/kit/') else
                             ('object' if (e.get('letsgo_pack') or '').split('/')[-1].startswith('ob') else 'person')),
                             scale=scale, float_m=e.get('float_m', 0.0), clips=clips, standing=standing,
                             sunk_parts=sunk_parts, under=under)
    return out


if __name__ == '__main__':
    a = sys.argv[1:]
    js = a[a.index('--json') + 1] if '--json' in a else None
    a = [x for x in a if x != '--json' and x != js]
    assets = a[0] if a else os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets')
    res = check(assets)
    for k, r in res.items():
        print('%-42s %-7s %s%s%s%s' % (k, r['kind'], '  '.join('%s %+.3f/%+.3f' % (c, u, d) for c, (u, d) in r['clips'].items()),
                                   ''.join('  standing %s %+.3f' % kv for kv in r['standing'].items()),
                                   ''.join('  UNDER %s %+.3f %s' % tuple(x) for x in r['under']),
                                   ''.join('  PART %s %s %s %d %+.3f' % tuple(x) for x in r['sunk_parts'])))
    if js:
        json.dump(res, open(js, 'w'), indent=1)
