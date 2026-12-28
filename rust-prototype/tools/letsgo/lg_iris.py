"""Irises that slide: a two-layer eye's second picture (LyCol0Tex), written beside the baked one so a game can move it by itself.

The baked sheet (char2glb.eye_layered) holds the iris in one place. Where a motion keys Layer1UVTranslate on an eye material, the material
carries `extras.lg_eye`: the eye's own picture and the layer's (glTF texture indexes), the numbers that put the one over the other, and per
motion the shift of the layer's picture coordinates, keyed as `lg_faces`' tracks are. A material no motion moves gets nothing."""
import eye_steps

LAYER_KEYS = ('Layer1UVTranslateU', 'Layer1UVTranslateV')
VERSION = 1


def _held(keys, frame, default):
    if not keys:
        return default
    value = keys[0][1]
    for f, v in keys:
        if f <= frame + 1e-6:
            value = v
    return value


def tracks(mat, clips, flip_v):
    """{glTF clip: dict(frames, fps, keys=[[frame, du, dv]])} for the motions that move this material's layer from its resting place:
    (clip's translate - the material's own) as the game lays it (times the scale on an axis laid twice or more), V turned for glTF."""
    v = mat['values']
    rest = [v.get(k, 0.0) for k in LAYER_KEYS]
    scale = [v.get('Layer1UVScale' + a, 1.0) for a in 'UV']
    out = {}
    for name, clip in clips.items():
        mine = clip.get('mats', {}).get(mat['name'], {})
        frames = sorted({0} | {f for k in LAYER_KEYS if k in mine for f, _ in mine[k][1]})
        keys = []
        for f in frames:
            value = [_held(mine[k][1] if k in mine else None, f, r) for k, r in zip(LAYER_KEYS, rest)]
            # (the iris's own translate as it was written before the face cells' rule: that rule was read for the eye's colour alone)
            du, dv = (round((x - r) * (s if s >= 1.5 else 1.0), 4) for x, r, s in zip(value, rest, scale))
            shift = [du + 0.0, (-dv if flip_v else dv) + 0.0]
            if not keys or keys[-1][1:] != shift:
                keys.append([f] + shift)
        if any(k[1] or k[2] for k in keys):
            out[name] = dict(frames=clip['frames'], fps=clip['fps'], keys=keys)
    return out


def record(mat, written, raw, moved, flip_v):
    """The material's numbers: `written` is the translate its TEXCOORD_0 was written with (raw * scale + written), `raw` the eye's own
    coordinates, whose range the game composes the picture over."""
    v, sw = mat['values'], mat['switches']
    cc, wraps = mat.get('colors', {}), mat.get('wraps', {})
    return dict(version=VERSION, scale=[v.get('ColorUVScale' + a, 1.0) for a in 'UV'], written=[float(x) for x in written],
                layer_scale=[v.get('Layer1UVScale' + a, 1.0) for a in 'UV'], layer_translate=[v.get(k, 0.0) for k in LAYER_KEYS],
                under=bool(sw.get('SwitchPriority')), lerp=float(v.get('Layer1OverLerpValue', 1.0)),
                tint=list(cc.get('L1ConstantColor0') or (1.0, 1.0, 1.0))[:3], add=list(cc.get('L1AddColor0') or (0.0, 0.0, 0.0))[:3],
                range=[float(f(uv[k] for uv in raw)) for f in (min, max) for k in (0, 1)],
                wrap=list(wraps.get('L0ColTex') or wraps.get('Col0Tex') or (0, 0)), layer_wrap=list(wraps.get('LyCol0Tex') or (0, 0)),
                flip_v=bool(flip_v), clips=moved)


def attach(g, materials, clips, picture_path, written, raws, flip_v):
    """Writes lg_eye into every eye material of the glb being made whose layer some motion moves; returns their names. `written`: the
    translate each material's coordinates were written with, `raws` those coordinates before it; `picture_path(material, sampler)`: that
    picture's file, None without one."""
    out = []
    for mat in materials:
        if 'eye' not in mat['name'].lower() or not mat['switches'].get('Layer1Enable') or mat['name'] not in written or not raws.get(mat['name']):
            continue
        moved = tracks(mat, clips, flip_v)
        if not moved:
            continue
        pictures, wraps = {}, mat.get('wraps', {})
        for key, samplers in (('picture', ('L0ColTex', 'Col0Tex')), ('layer', ('LyCol0Tex',))):
            sampler, path = next(((s, p) for s, p in ((s, picture_path(mat, s)) for s in samplers) if p), (None, None))
            if not path:
                break
            pictures[key] = g.wrapped(g.image(path), wraps.get(sampler))
        target = next((m for m in g.j['materials'] if m['name'] in (mat['name'], mat['name'] + '__blend')), None)
        if len(pictures) != 2 or target is None:
            continue
        target.setdefault('extras', {})['lg_eye'] = dict(record(mat, written[mat['name']], raws[mat['name']], moved, flip_v), **pictures)
        out.append(mat['name'])
    return out
