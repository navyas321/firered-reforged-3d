"""Brilliant Diamond: a Pokemon's faces as data, the same block `lg_faces` Let's Go's models carry (lg_motion): which cell of its sheet
each eye, mouth and cheek material shows in each made motion, the blink and the numbered expressions.

The game moves a face by the CusAnimMat_<material>_UV_ColorUVTranslate node a clip keys (bdsp_eyes, BD-21): the node's value is the
picture's base, added after scale and offset (BD-22), so a cell's shift from the resting one is the plain difference of two bases, V turned
(bdsp_eyes.closed_step), whatever the scale. `eye01` and `mouth01` step the sheets through their cells: each value the clip holds is a
numbered expression, in order; eye01's first three are open, half shut and shut (BD-26). Pure Python."""
import bdsp_eyes as ey

VERSION = 1
# The blink's cells by eye01's holds, and the frames each stands (Let's Go's own: shut two, half shut one; Brilliant Diamond's rhythm is in
# its code and is not read).
BLINK = ((2, 2), (1, 1))


def holds(seq):
    """The values a track holds, in order: a value standing one frame is the step from one cell to the next, not a cell."""
    runs = []
    for v in seq:
        key = tuple(round(c, 6) for c in v)
        if not runs or runs[-1][0] != key:
            runs.append([key, v, 1])
        else:
            runs[-1][2] += 1
    return [v for _, v, n in runs if n > 1]


def positions(clip, node, own_pos, cache):
    """A node's local position at every frame of a clip (its own Transform's where the clip does not key it)."""
    got = cache.get(id(clip))
    if got is None:
        got = cache[id(clip)] = [clip.sample(t) for t in clip.times()]
    return [s.get(node, {}).get('pos', own_pos) for s in got]


def values(anim, clips, eye, mouth, cache, roar=None):
    """What the clips ask of one material's colour translate: anim (node hash, base, the node's own position, pType). Returns
    dict(tracks={clip name: [base (u, v) at every frame]}, fps={clip name: rate}, eye=[held values of eye01], mouth=[of mouth01],
    roar=[the roar clip's values at every frame])."""
    node, base, own_pos = anim[0], anim[1], anim[2]
    at = lambda clip: [ey.rest_uv(p, base) for p in positions(clip, node, own_pos, cache)]
    return dict(tracks={name: at(c) for name, c in clips.items()}, fps={name: c.rate for name, c in clips.items()},
                eye=holds(at(eye)) if eye is not None else [], mouth=holds(at(mouth)) if mouth is not None else [],
                roar=at(roar) if roar is not None else [])


def wanted(v):
    """Every value the block will name, each once, in the order first asked: the blink's, the expressions', the motions'."""
    out = {}
    for value in ([v['eye'][i] for i, _ in BLINK if i < len(v['eye'])] + v['eye'] + v['mouth'] + [x for t in v['tracks'].values() for x in t]
                  + holds(v.get('roar', []))):
        out.setdefault(key(value), value)
    return out


def key(value):
    return (round(value[0], 5), round(value[1], 5))


def face(rest, scale, v, shifts):
    """One part of the block: rest and scale as written, its tracks as keys [frame, du, dv] where the cell changes (a motion that leaves
    the face at rest is not listed), its blink and expression cells. shifts: {key(value): (du, dv)} from the written picture."""
    at = lambda value: [round(shifts.get(key(value), (0.0, 0.0))[0], 4) + 0.0, round(shifts.get(key(value), (0.0, 0.0))[1], 4) + 0.0]
    tracks = {}
    for name, seq in v['tracks'].items():
        keys = []
        for frame, value in enumerate(seq):
            s = at(value)
            if not keys or keys[-1][1:] != s:
                keys.append([frame] + s)
        if any(k[1] or k[2] for k in keys):
            tracks[name] = dict(frames=len(seq), fps=round(v['fps'][name]), keys=keys)
    return dict(rest=[round(c, 4) + 0.0 for c in rest], scale=[round(c, 4) for c in scale], tracks=tracks,
                blink=[at(v['eye'][i]) + [n] for i, n in BLINK if i < len(v['eye']) and any(at(v['eye'][i]))],
                eye={str(n + 1): at(x) for n, x in enumerate(v['eye'])},
                mouth={str(n + 1): at(x) for n, x in enumerate(v['mouth'])} or roared([at(x) for x in v.get('roar', [])]))


def roared(shifts):
    """The numbered mouths of a kind whose pack holds no mouth01, from its own roar clip's cells at every frame: the rest, and
    as the cry's mouth (number 2) the cell away from it that the roar holds longest; {} where the roar keeps the mouth shut."""
    runs = []
    for s in shifts:
        if runs and runs[-1][0] == s:
            runs[-1][1] += 1
        else:
            runs.append([s, 1])
    held = [r for r in runs if r[1] > 1 and any(r[0])]
    return {'1': [0.0, 0.0], '2': max(held, key=lambda r: r[1])[0]} if held else {}


def layer_shift(rest, value):
    """How far a layer's translate `value` lies from its resting one, in the layer picture's own coordinates (V up)."""
    return [round(value[0] - rest[0], 4) + 0.0, round(value[1] - rest[1], 4) + 0.0]


def iris_clips(v, rest):
    """The motions that slide an eye's layer: {clip: dict(fps, keys=[[frame, du, dv]])} where the shift changes, keyed as Let's Go's `lg_eye`
    is (V turned: the game's compose turns it back). v: `values` of the material's Layer1UVTranslate; rest: its translate at rest."""
    out = {}
    for name, seq in v['tracks'].items():
        keys = []
        for frame, value in enumerate(seq):
            du, dv = layer_shift(rest, value)
            shift = [du, -dv + 0.0]
            if not keys or keys[-1][1:] != shift:
                keys.append([frame] + shift)
        if any(k[1] or k[2] for k in keys):
            out[name] = dict(fps=round(v['fps'][name]), keys=keys)
    return out


def iris_record(covering, raws, layer_scale, layer_at, layer_wrap, under, lerp, tint, rows, row_h):
    """`lg_eye`'s numbers for a baked eye (src/models/iris.rs): the eye picture is the baked cells without the layer, one row each under
    the last. covering: bdsp_eyes.bake_layer's (au, bu, av, bv); raws: the raw (u, v) the triangles read; rows: (top texel, the layer's
    translate that cell was baked with) each, the resting one first."""
    au, bu, av, bv = covering
    us, vs = [u for u, _ in raws], [v for _, v in raws]
    return dict(scale=[au, -av], written=[bu, 1.0 - bv], range=[min(us), min(vs), max(us), max(vs)], layer_scale=list(layer_scale),
                layer_translate=list(layer_at), wrap=[1, 1], layer_wrap=list(layer_wrap), under=bool(under), lerp=lerp, tint=list(tint),
                add=[0.0, 0.0, 0.0], flip_v=True, row_h=row_h, rows=[[top] + layer_shift(layer_at, at) for top, at in rows])


def block(parts):
    """The whole block from {material name: face(...)}; None where no material has a face."""
    if not parts:
        return None
    clips = {}
    for name, p in sorted(parts.items()):
        for clip, t in p['tracks'].items():
            clips.setdefault(clip, dict(frames=t['frames'], fps=t['fps'], tracks={}))['tracks'][name] = t['keys']
    first = lambda word: next((parts[n] for n in sorted(parts) if word in n.lower()), None)
    eye, mouth = first('eye'), first('mouth')
    expressions = {}
    if eye and eye['eye']:
        expressions['eye'] = eye['eye']
    if mouth and mouth['mouth']:
        expressions['mouth'] = mouth['mouth']
    return dict(version=VERSION, parts={n: dict(rest=p['rest'], scale=p['scale']) for n, p in parts.items()}, clips=clips,
                blink=eye['blink'] if eye else [], expressions=expressions)
