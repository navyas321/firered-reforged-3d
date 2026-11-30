"""The eyes' and the gas's animated values of a Let's Go Pokemon, written into its glb as data (D-310 step E1; the gas
for D-309). Nothing here changes how the model looks: the baked eye picture stays the material's picture until the game
draws the two parts itself (step E2). A Pokemon-only rule (MR-8): char2glb calls attach only for a Pokemon model, and
only the Pokemon import asks for it.

Where it goes, and why there:
- Per eye material, in the material's own extras next to the shading block (`extras.lg_eye`): both of its pictures as
  the pack holds them (glTF textures in the same glb, with the pack's wrap modes), the material's numbers (EB-1) and how
  the glb's UVs were written. The game swaps each material once by its extras (letsgo_material.rs), so the eye's data
  arrives with the material it belongs to.
- Per model, in the scene's extras (`scenes[0].extras.lg_motion`): the blink and expressions (from the clip `eye01`
  and the config's eye layer), per exported clip the eye-frame and iris tracks, and the gas loop (`loop01`). One
  place per model, read once (Bevy gives it as GltfSceneExtras).
Both are inside the glb, so the per-kind checksum of the import covers them (MR-7).

A track is {"kind": k, "keys": [[frame, value], ...]} as the file stores it: kind 1 one fixed value, 2 a value per
frame, 3/4 keyed frames (a step is stored as two keys one frame apart). Frames are at the clip's fps (30)."""
import os, json
import gfpak, gfbanm, gfbanmcfg, anim_names
from gf2glb import decode_vertices

EYE_VALUES = ('ColorUVTranslateU', 'ColorUVTranslateV', 'Layer1UVTranslateU', 'Layer1UVTranslateV')
NUMBERS = ('ColorUVScaleU', 'ColorUVScaleV', 'ColorUVTranslateU', 'ColorUVTranslateV', 'ColorBaseU', 'ColorBaseV',
           'Layer1UVScaleU', 'Layer1UVScaleV', 'Layer1UVTranslateU', 'Layer1UVTranslateV', 'Layer1BaseU', 'Layer1BaseV',
           'Layer1OverLerpValue', 'L1ConstantColor0Val', 'L1AddColor0Val', 'ColorMapUvIndex', 'Layer1UvIdx')
COLOURS = ('L1ConstantColor0', 'L1AddColor0')
SWITCHES = ('Layer1Enable', 'SwitchPriority')
VERSION = 1


def _r(x):
    return round(float(x), 6)


def _track(kind, keys, numbers=True):
    """A track as stored: its values as numbers, or (numbers=False: visibility) as the bytes stored."""
    out = []
    for f, v in keys:
        out.append([int(f), [_r(c) for c in v] if isinstance(v, (tuple, list)) else (_r(v) if numbers else int(v))])
    return dict(kind=kind, keys=out)


def _sample(keys, frame):
    """A track's value at `frame`: linear between the keys around it (a stored step is two keys a frame apart)."""
    ks = sorted(keys, key=lambda k: k[0])
    if not ks:
        return None
    if frame <= ks[0][0]:
        return ks[0][1]
    for (f0, v0), (f1, v1) in zip(ks, ks[1:]):
        if f0 <= frame <= f1:
            return v1 if f1 == f0 else v0 + (v1 - v0) * (frame - f0) / (f1 - f0)
    return ks[-1][1]


def _clip(files, i):
    d = files[i][1]
    info = gfbanm.load(d)
    return dict(index=i, frames=info['frames'], fps=info['fps'], mats=gfbanm.material_tracks(d),
                vis=gfbanm.visibility_tracks(d), triggers=gfbanm.triggers(d), bones=info['bones'])


def collect(pack, exported):
    """What the pack's files hold for the eyes and the gas. exported: {glTF clip name: clip name} as the import exports
    them (anim_names). Returns a plain dict for attach."""
    files = gfpak.read(pack)
    hashes = gfpak.name_hashes(pack)
    by_name = anim_names.file_indexes(files, hashes)
    by_label = {}
    for label, fname in anim_names.config_entries(files):
        i = hashes.get(gfpak.fnv1a64(fname))
        if i is not None:
            by_label.setdefault(label, i)
    cfgs = gfbanmcfg.configs(files)
    layers, machines = {}, {}
    for d in cfgs:
        for L in gfbanmcfg.layers(d):
            layers.setdefault(L['name'], L)
        for k, v in gfbanmcfg.machines(d).items():
            machines.setdefault(k, v)

    def motion_clip(machine):
        for s in gfbanmcfg.walk(machine):
            mo = s.get('motion')
            if mo and mo.get('clip') in by_label:
                return mo['clip'], by_label[mo['clip']]
        return None, None

    out = dict(pack=os.path.basename(pack)[:-6], layers=layers, machines=machines, clips={}, eye_clip=None, loop_clip=None)
    for gl, name in exported.items():
        if name in by_name:
            out['clips'][gl] = dict(name=name, **_clip(files, by_name[name]))
    if 'eye01' in machines:
        label, i = motion_clip(machines['eye01'])
        if i is not None:
            out['eye_clip'] = dict(label=label, **_clip(files, i))
    if 'loop01' in machines:
        label, i = motion_clip(machines['loop01'])
        if i is not None:
            out['loop_clip'] = dict(label=label, **_clip(files, i))
    return out


def _eye_names(m, motion, texdir):
    """The eye materials: those the config's eye layer may change, and those with a second picture switched on."""
    names = set((motion['layers'].get('eye01') or {}).get('values', {}))
    for mat in m['materials']:
        lay = _tex(m, mat, 'LyCol0Tex')
        if mat['switches'].get('Layer1Enable') and lay and not lay.startswith('dummy') and os.path.exists(os.path.join(texdir, lay + '.png')):
            names.add(mat['name'])
    return sorted(names)


def _tex(m, mat, sampler):
    for s, i in mat['maps']:
        if s == sampler and 0 <= i < len(m['textures']):
            return m['textures'][i]
    return None


def _eye_tracks(clip, eyes, model):
    """{material: {value: track}} of one clip, for the eye values that move or that the clip holds at another value."""
    out = {}
    for mn in eyes:
        tr = clip['mats'].get(mn, {})
        for p in EYE_VALUES:
            if p not in tr:
                continue
            kind, keys = tr[p]
            if kind == 1:
                v = keys[0][1] if keys else None
                base = model.get(mn, {}).get(p)
                if v is None or base is None or abs(v - base) < 1e-6:
                    continue
            out.setdefault(mn, {})[p] = _track(kind, keys)
    return out


def _blink(motion, eyes):
    ec = motion['eye_clip']
    if not ec:
        return None
    F, fps = ec['frames'], ec['fps']
    span = max(1, F - 1)
    tracks = {mn: {p: ec['mats'][mn][p] for p in EYE_VALUES if p in ec['mats'].get(mn, {})} for mn in eyes if mn in ec['mats']}

    def values_at(frame):
        return {mn: {p: _r(_sample(keys, frame)) for p, (kind, keys) in tr.items()} for mn, tr in tracks.items()}

    states = {s['path']: s for s in gfbanmcfg.walk(motion['machines']['eye01'])}
    expressions, blink = [], []
    for s in states.values():
        if s['path'].endswith('/eye_base/eye01_default'):
            for t in s['transitions']:
                num = next((c['value'] for c in t['conditions'] if c['parameter'] == 'eye01'), None)
                frame = t['start'] * span
                expressions.append(dict(state=t['target'].split('/')[-1], number=num, start=t['start'], frame=_r(frame),
                                        values=values_at(frame)))
    entry = next((s for p, s in states.items() if p.endswith('/eye_blink/Entry')), None)
    if entry and entry['transitions']:
        target, start, seen = entry['transitions'][0]['target'], entry['transitions'][0]['start'], set()
        while target in states and target not in seen and not target.endswith('/Exit'):
            seen.add(target)
            s = states[target]
            nxt = s['transitions'][0] if s['transitions'] else None
            speed = (s.get('motion') or {}).get('speed', 1.0) or 1.0
            end = nxt['exit_time'] if nxt and nxt['exit_time_on'] else start
            blink.append(dict(state=target.split('/')[-1], start=start, exit=end, frames=[_r(start * span), _r(end * span)],
                              seconds=_r(max(0.0, end - start) * span / fps / speed), values=values_at(start * span)))
            if not nxt:
                break
            target, start = nxt['target'], nxt['start']
    trigger = None
    for s in states.values():
        for t in s['transitions']:
            for c in t['conditions']:
                if c['test'] == 4 and t['target'].endswith('/eye_blink'):
                    trigger = c['parameter']
    return dict(clip=ec['label'], frames=F, fps=fps,
                tracks={mn: {p: _track(*kv) for p, kv in tr.items()} for mn, tr in tracks.items()},
                expression_parameter='eye01', expressions=sorted(expressions, key=lambda e: e['number'] or 0),
                blink_trigger=trigger, blink=blink,
                reading=('A state plays the clip from `start` (a share of the clip: frame = share x (frames - 1)) at its speed '
                         '(0 holds that frame); with an exit time it leaves when the clip reaches `exit`. The blink is fired '
                         'by the game through blink_trigger; when, the files do not say.'))


def _cards(m):
    """The gas's and the flame's meshes (Let's Go's fire and smoke shaders): per mesh, its cards (connected groups of
    triangles), each with the place it reads in its picture, its vertex colour bytes and its joints. These meshes are
    not in the glb today (char_extras leaves them out); the list says what each card is."""
    skin_list = [i for i, b in enumerate(m['bones']) if not b['rigid']]
    out = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        polys = [p for p in mesh['polys'] if (m['materials'][p['material']]['shader'] or '').startswith(('PokeFire', 'PokeSmoke'))]
        if not polys:
            continue
        n, cols = decode_vertices(mesh)
        for p in polys:
            mat = m['materials'][p['material']]
            par = list(range(n))
            def f(x):
                while par[x] != x:
                    par[x] = par[par[x]]
                    x = par[x]
                return x
            fc = p['faces']
            for t in range(0, len(fc) - 2, 3):
                a, b, c = fc[t:t + 3]
                for x, y in ((a, b), (b, c)):
                    rx, ry = f(x), f(y)
                    if rx != ry:
                        par[rx] = ry
            groups = {}
            for v in sorted(set(fc)):
                groups.setdefault(f(v), []).append(v)
            cards = []
            for vs in sorted(groups.values(), key=min):
                rec = dict(vertices=len(vs), first_vertex=min(vs))
                if 3 in cols:
                    us = [cols[3][v][0] for v in vs]
                    ws = [cols[3][v][1] for v in vs]
                    rec['uv0'] = [_r(min(us)), _r(min(ws)), _r(max(us)), _r(max(ws))]
                    rec['cell_of_8'] = int(((min(us) + max(us)) / 2 % 1.0) * 8)
                if 4 in cols:
                    us = [cols[4][v][0] for v in vs]
                    ws = [cols[4][v][1] for v in vs]
                    rec['uv1'] = [_r(min(us)), _r(min(ws)), _r(max(us)), _r(max(ws))]
                if 7 in cols:
                    rec['colours'] = sorted({tuple(int(x) for x in cols[7][v]) for v in vs})
                if 11 in cols and 12 in cols:
                    js = {}
                    for v in vs:
                        for k, w in zip(cols[11][v], cols[12][v]):
                            if w > 0 and k < len(skin_list):
                                nm = m['bones'][skin_list[k]]['name']
                                js[nm] = js.get(nm, 0) + 1
                    rec['joints'] = js
                cards.append(rec)
            out.append(dict(mesh=m['bones'][grp['bone']]['name'], material=mat['name'], shader=mat['shader'],
                            pictures={s: m['textures'][i] for s, i in mat['maps'] if 0 <= i < len(m['textures'])}, cards=cards))
    return out


def _loop(motion, m):
    lc = motion['loop_clip']
    if not lc:
        return None
    mask = motion['layers'].get('loop01') or dict(bones=[], values={})
    mats = {mn: {p: _track(*lc['mats'][mn][p]) for p in ps if p in lc['mats'].get(mn, {})} for mn, ps in mask['values'].items()}
    joints = {}
    for b in mask['bones']:
        tr = lc['bones'].get(b)
        if tr:
            joints[b] = {k: [[int(f), [_r(c) for c in v]] for f, v in (tr[k] or [])] for k in ('scale', 'rot', 'trans') if tr.get(k)}
    switched = {}
    for gl, c in motion['clips'].items():
        for name, a, b, ps in c['triggers']:
            if name == 'System/SetBoolParameter' and ps.get('Parameter') == 'Loop01_Enabled':
                v = ps.get('Value')
                switched.setdefault(gl, []).append(dict(frames=[a, b], flag=(v & 0xFF) if isinstance(v, int) else None))
    fire_meshes = {c['mesh'] for c in _cards(m)}
    body_vis = {}
    for gl, c in motion['clips'].items():
        vis = {k: _track(*v, numbers=False) for k, v in c['vis'].items() if k in fire_meshes}
        if vis:
            body_vis[gl] = vis
    return dict(clip=lc['label'], frames=lc['frames'], fps=lc['fps'], mask=mask, materials=mats, joints=joints,
                visibility={k: _track(*v, numbers=False) for k, v in lc['vis'].items()}, switched_on_by=switched,
                body_clip_visibility=body_vis, cards=_cards(m),
                reading=('Each body clip sets the flag Loop01_Enabled for its whole length, which plays this clip on the '
                         'config\'s loop01 layer beside it. Visibility tracks of kind 2 and 3 are given as the bytes stored; '
                         'their packing is not read (8 frames a byte fits the counts).'))


def unlisted_tracks(motion):
    """The tracks in a layer's clip that the layer's own mask does not list (the rule: a clip layer drives only what the pack's
    config mask lists for it; the import and the game apply nothing else). Counted for the two layers the import reads, eye01
    and loop01: {layer: {'values': material values keyed in the clip but not listed, 'bones': bones keyed but not listed,
    'visibility': visibility tracks that change over the clip (a mask lists none)}}. Fixed tracks (a value held, as clips hold every material value) are not counted. A number, so the next surprise is a count and not a look."""
    out = {}
    for layer, clip in (('eye01', motion['eye_clip']), ('loop01', motion['loop_clip'])):
        if not clip:
            continue
        mask = motion['layers'].get(layer) or dict(bones=[], values={})
        moves = lambda keys: len({tuple(v) if isinstance(v, (list, tuple)) else v for _, v in keys}) > 1
        values = sum(1 for mn, tr in clip['mats'].items() for p, (k, keys) in tr.items() if p not in mask['values'].get(mn, ()) and moves(keys))
        bones = sum(1 for b, tr in clip['bones'].items() if b not in mask['bones'] and any(moves(tr[k]) for k in ('scale', 'rot', 'trans') if tr.get(k)))
        vis = sum(1 for k, keys in clip['vis'].values() if moves(keys))
        out[layer] = dict(values=values, bones=bones, visibility=vis)
    return out


def attach(g, m, texdir, motion, written, flip_v):
    """Write the data into the glb being made (g): lg_eye in each eye material's extras, lg_motion in the scene's."""
    import char2glb
    model = {mat['name']: mat['values'] for mat in m['materials']}
    eyes = _eye_names(m, motion, texdir)
    by_name = {mat['name']: k for k, mat in enumerate(m['materials'])}
    eye_report = {}
    for mn in eyes:
        k = by_name.get(mn)
        if k is None or k not in written:
            continue
        mat, w = m['materials'][k], written[k]
        col = _tex(m, mat, 'L0ColTex') or _tex(m, mat, 'Col0Tex')
        lay = _tex(m, mat, 'LyCol0Tex')
        wraps = mat.get('wraps', {})
        rec = dict(version=VERSION)
        for key, name, sampler in (('eye_picture', col, 'L0ColTex' if _tex(m, mat, 'L0ColTex') else 'Col0Tex'), ('layer_picture', lay, 'LyCol0Tex')):
            p = os.path.join(texdir, (name or '') + '.png')
            if name and not name.startswith('dummy') and os.path.exists(p):
                rec[key] = dict(texture=g.wrapped(g.image(p), wraps.get(sampler)), name=name, wrap=list(wraps.get(sampler) or (0, 0)))
        v = mat['values']
        rec['numbers'] = {n: _r(v[n]) for n in NUMBERS if n in v}
        rec['colours'] = {n: [_r(c) for c in mat['colors'][n]] for n in COLOURS if n in mat['colors']}
        rec['switches'] = {n: bool(mat['switches'].get(n, False)) for n in SWITCHES}
        own = (v.get('ColorUVTranslateU', 0.0), v.get('ColorUVTranslateV', 0.0))
        raw = w['raw']
        before = tuple(char2glb.eye_rest_translate(mat, raw)) if (mat['switches'].get('Layer1Enable') and raw) else own
        written_t = tuple(w['translate'])
        rec['rest'] = dict(written=[_r(x) for x in written_t], ey4=[_r(x) for x in before],
                           pair_step=[_r(a - b) for a, b in zip(written_t, before)])
        rec['baked'] = dict(texture=(g.j['materials'][w['mid']]['pbrMetallicRoughness'].get('baseColorTexture') or {}).get('index'),
                            name=w['tex'], is_bake=bool(w['tex'] and w['tex'] != col))
        rec['uv'] = ('TEXCOORD_0 = (raw_u * ColorUVScaleU + rest.written[0], %s) (char2glb); so raw = ((u - rest.written[0]) / '
                     'ColorUVScaleU, %s)' % (('1 - (raw_v * ColorUVScaleV + rest.written[1])', '(1 - v - rest.written[1]) / ColorUVScaleV')
                                             if flip_v else ('raw_v * ColorUVScaleV + rest.written[1]', '(v - rest.written[1]) / ColorUVScaleV')))
        g.j['materials'][w['mid']].setdefault('extras', {})['lg_eye'] = rec
        eye_report[mn] = rec['rest']
    clips = {gl: dict(clip=c['name'], frames=c['frames'], fps=c['fps'], tracks=_eye_tracks(c, eyes, model))
             for gl, c in motion['clips'].items()}
    data = dict(version=VERSION, pack=motion['pack'], eye_materials=eyes,
                eye_layer=(motion['layers'].get('eye01') or {}).get('values', {}),
                blink=_blink(motion, eyes), clips=clips, loop=_loop(motion, m))
    g.j['scenes'][0].setdefault('extras', {})['lg_motion'] = data
    return data
