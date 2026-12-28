"""A Let's Go Pokemon's face, written into its glb as data: the block `lg_faces` in the scene's extras. Which cell of its sheet each eye,
mouth and cheek material shows in each made motion, the pack's own blink, and its numbered expressions. Nothing here changes how the model
looks at rest; a game that does not read the block shows the model as before.

All of it is read from the pack's files: the animation configs' layers and state machines (gfbanmcfg), the clips' material tracks
(gfbanm.load's `mats`) and the two tables of faces, the clips `eye01` and `mouth01` (ten frames a cell).

The block:
  {"version": 1,
   "parts":  {material: {"rest": [u, v], "scale": [u, v]}},       the materials a layer's mask lists
   "clips":  {glTF clip: {"frames": n, "fps": f, "tracks": {material: [[frame, du, dv], ...]}}},   a key is held until the next
   "blink":  [[du, dv, frames], ...],                             the cells a blink passes through, in order, at the clips' rate
   "expressions": {"eye": {"1": [du, dv], ...}, "mouth": {...}}}
(du, dv) is always the shift of the picture coordinates from those the model is written with (eye_steps.face_shift, V turned for glTF)."""
import gfpak, gfbanm, gfbanmcfg, anim_names
import eye_steps

FACE_KEYS = ('ColorUVTranslateU', 'ColorUVTranslateV')
# layer of the config -> the name its expressions are written under
LAYERS = {'eye01': 'eye', 'mouth01': 'mouth'}
VERSION = 1


def collect(files, hashes):
    """What the pack's files hold for faces: layers {layer: {material: [value name]}} (the masks), machines {layer: top state} and
    tables {layer: the parsed clip the layer's states play}."""
    by_label = {}
    for label, fname in anim_names.config_entries(files):
        i = hashes.get(gfpak.fnv1a64(fname))
        if i is not None:
            by_label.setdefault(label, i)
    layers, machines = {}, {}
    for d in gfbanmcfg.configs(files):
        for layer in gfbanmcfg.layers(d):
            layers.setdefault(layer['name'], layer['values'])
        for name, top in gfbanmcfg.machines(d).items():
            machines.setdefault(name, top)
    tables = {}
    for layer in LAYERS:
        if layer not in machines:
            continue
        for s in gfbanmcfg.walk(machines[layer]):
            clip = (s.get('motion') or {}).get('clip')
            if clip in by_label:
                tables[layer] = gfbanm.load(files[by_label[clip]][1])
                break
    return dict(layers=layers, machines=machines, tables=tables)


def _held(keys, frame, default):
    """A track's value at `frame`: held from the last key at or before it (the first key before that)."""
    if not keys:
        return default
    value = keys[0][1]
    for f, v in keys:
        if f <= frame + 1e-6:
            value = v
    return value


def _value(clip, material, frame, rest):
    """The (U, V) translate `clip` holds for `material` at `frame`; an axis with no track stays at rest."""
    tracks = clip.get('mats', {}).get(material, {})
    return tuple(_held(tracks[k][1] if k in tracks else None, frame, r) for k, r in zip(FACE_KEYS, rest))


def listed(layers):
    """The materials a layer's mask lists for the face's translate: the parts of a face."""
    return {name for values in layers.values() for name, ps in values.items() if set(ps) & set(FACE_KEYS)}


class _Parts:
    def __init__(self, materials, layers, flip_v):
        parts = listed(layers)
        self.flip_v = flip_v
        self.parts = {}
        for mat in materials:
            v = mat['values']
            if mat['name'] in parts:
                self.parts[mat['name']] = dict(rest=[v.get(k, 0.0) for k in FACE_KEYS],
                                               scale=[v.get('ColorUVScale' + a, 1.0) for a in 'UV'])

    def shift(self, name, value):
        p = self.parts[name]
        du, dv = eye_steps.face_shift(value, p['rest'], p['scale'])
        if self.flip_v:
            dv = -dv
        return [du + 0.0, dv + 0.0]      # + 0.0: never a negative zero

    def track(self, clip, name):
        """[[frame, du, dv]] of one material in one clip: a key where the cell changes. None where the clip leaves it at rest."""
        tracks = clip.get('mats', {}).get(name, {})
        frames = sorted({0} | {f for k in FACE_KEYS if k in tracks for f, _ in tracks[k][1]})
        out = []
        for f in frames:
            s = self.shift(name, _value(clip, name, f, self.parts[name]['rest']))
            if not out or out[-1][1:] != s:
                out.append([f] + s)
        return out if any(k[1] or k[2] for k in out) else None

    def first_of(self, layers, layer):
        """The material a layer's numbers are read for: the first in name order that the layer lists."""
        return next((n for n in sorted(layers.get(layer, {})) if n in self.parts), None)


def blink(motion, parts):
    """[[du, dv, frames]] of the pack's blink: the states after its trigger, each for its own share of the eye table, those that show
    another cell than the resting one."""
    machine, table, name = motion['machines'].get('eye01'), motion['tables'].get('eye01'), parts.first_of(motion['layers'], 'eye01')
    if not machine or not table or not name:
        return []
    states = {s['path']: s for s in gfbanmcfg.walk(machine)}
    entry = next((s for p, s in states.items() if p.endswith('/eye_blink/Entry')), None)
    if not entry or not entry['transitions']:
        return []
    span = max(1, table['frames'] - 1)
    target, start, seen, out = entry['transitions'][0]['target'], entry['transitions'][0]['start'], set(), []
    while target in states and target not in seen and not target.endswith('/Exit'):
        seen.add(target)
        s = states[target]
        nxt = s['transitions'][0] if s['transitions'] else None
        speed = (s.get('motion') or {}).get('speed', 1.0) or 1.0
        end = nxt['exit_time'] if nxt and nxt['exit_time_on'] else start
        shift = parts.shift(name, _value(table, name, start * span, parts.parts[name]['rest']))
        frames = int(round(max(0.0, end - start) * span / speed))
        if frames and any(shift):
            out.append(shift + [frames])
        if not nxt:
            break
        target, start = nxt['target'], nxt['start']
    return out


def expressions(motion, parts, layer):
    """{number: [du, dv]} of a layer's states picked by its parameter."""
    machine, table, name = motion['machines'].get(layer), motion['tables'].get(layer), parts.first_of(motion['layers'], layer)
    if not machine or not table or not name:
        return {}
    span = max(1, table['frames'] - 1)
    out = {}
    for s in gfbanmcfg.walk(machine):
        if not s['path'].endswith('/%s_default' % layer):
            continue
        for t in s['transitions']:
            number = next((c['value'] for c in t['conditions'] if c['parameter'] == layer), None)
            if number is not None:
                out[str(number)] = parts.shift(name, _value(table, name, t['start'] * span, parts.parts[name]['rest']))
    return out


def faces(materials, motion, clips, flip_v):
    """(the block, its report) for a Pokemon's model: `materials` as written (their resting translates), `clips` {glTF clip name: parsed
    motion}. The block is None where no layer lists a face. report: parts, the clips with a face track, and the moving face tracks of
    materials no mask lists (counted, never applied)."""
    parts = _Parts(materials, motion['layers'], flip_v)
    out_clips, unlisted = {}, 0
    for gl, clip in clips.items():
        tracks = {}
        for name in parts.parts:
            t = parts.track(clip, name)
            if t:
                tracks[name] = t
        if tracks:
            out_clips[gl] = dict(frames=clip['frames'], fps=clip['fps'], tracks=tracks)
        for name, values in clip.get('mats', {}).items():
            if name not in parts.parts and any(len({v for _, v in values[k][1]}) > 1 for k in FACE_KEYS if k in values):
                unlisted += 1
    report = dict(parts=len(parts.parts), clips=len(out_clips), unlisted=unlisted)
    if not parts.parts:
        return None, report
    return dict(version=VERSION, parts=parts.parts, clips=out_clips, blink=blink(motion, parts),
                expressions={name: e for layer, name in LAYERS.items() for e in [expressions(motion, parts, layer)] if e}), report
