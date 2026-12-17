"""Let's Go MATERIAL animation (LOOK-scenery-animations, row letsgo-animations-not-imported).

A model's own animation file (`X.gfbanm` beside `X.gfbmdl`) holds no node tracks: its root slot 2 holds the materials, each with float
tracks (entry slot 2) and colour tracks (entry slot 3, three floats); a track is name (slot 0), kind (slot 1: 1 one fixed value, 2 one
value per frame, 3 framed list of u16 frames, the same codes as gfbanm._vec_track) and a value table (slot 2: values at its slot 0 for
kinds 1 and 2; frames at slot 0 and values at slot 1 for kind 3). The layout was read from the bytes (no published schema); a file whose
layout or track names differ from it is NOT decoded: `MaterialAnimError` names the file's problem, and no sidecar is written.

`decode` keeps the tracks that MOVE (more than one distinct value), and of a material that has any, also its fixed texture UV translates (as one
key at frame 0: a fixed offset is the game's own value for that axis, and leaving the axis out would draw it at 0). `seamless` is the data's own sign that the clip repeats: for
every moving track the last value equals the first, or (a UV translate) the last minus the first is a whole number of texture repeats.
`write_sidecar` writes `<model>.anim.json` beside the made glb when the clip repeats; a clip that does not repeat, or a file that does not
decode, raises `MaterialAnimError` naming the file (the import stops: a scene must not ship a still sea unannounced). A model with no
animation file, or whose file moves no track, has no sidecar and says so in the log.
"""
import json
import math
import os
import re
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfbanm  # noqa: E402
from gfbmdl import T  # noqa: E402

# Track names the game plays: the UV translate of texture slot 1, the alpha (`Transparent`) and the emissive strength (`Emissive_Intensity`)
# (LOOK-scenery-animations rule 3; scene_anim.rs, BUG-96368d14). Every other track (other slots, rotate, scale, colour) is decoded and listed
# when it moves, but the game plays none of them.
UV_TRANSLATE = re.compile(r'^[Tt]ex0*([1-9])_(?:Translate_)?([UV])$')
PLAYED = (re.compile(r'^[Tt]ex0*1_(?:Translate_)?[UV]$'), re.compile(r'^(?:Transparent|Emissive_Intensity)$'))


def f32(x):
    """x as the float32 the game holds (round to nearest)."""
    return struct.unpack('<f', struct.pack('<f', x))[0]


class MaterialAnimError(Exception):
    pass


class NoMaterialTable(MaterialAnimError):
    """The file holds no material table at all: a bone or visibility clip (a door, a lamp), not a broken file."""


def _keys(kind, table, width, frames):
    """The keys (frame, value) of a track, by gfbanm._vec_track (the one track-kind reader); `width` 1 for a float, 3 for a colour. A
    fixed track left out of the table is the FlatBuffer default 0. Layouts the decoder was not read from raise."""
    if kind not in (1, 2, 3):
        raise MaterialAnimError('a track of kind %d' % kind)
    if kind == 3 and table._vec(0)[0] != table._vec(1)[0]:
        raise MaterialAnimError('a framed track has %d frames and %d values' % (table._vec(0)[0], table._vec(1)[0]))
    keys = gfbanm._vec_track(kind, table, frames, width)
    if kind == 1 and keys[0][1] is None:
        keys = [(0, (0.0,) * width)]
    if kind == 2 and len(keys) != frames:
        raise MaterialAnimError('a per-frame track has %d values in a clip of %d frames' % (len(keys), frames))
    if kind == 3:
        fr = [f for f, _ in keys]
        if any(b < a for a, b in zip(fr, fr[1:])) or (fr and fr[-1] >= frames):
            raise MaterialAnimError('a framed track whose frames %s are going back or past the end of the clip of %d frames' % (fr[:4], frames))
    return [(f, v[0] if width == 1 else list(v)) for f, v in keys]


def decode(data):
    """{frames, fps, materials: {material: {track: {kind, keys: [[frame, value], ...]}}}}: the tracks that move, and of a material that has
    one, its fixed texture UV translates (kind 3, the one key [0, value])."""
    try:
        root = T(data, struct.unpack_from('<I', data, 0)[0])
        cfg = root.table(0)
        if cfg is None:
            raise MaterialAnimError('no config table')
        frames = cfg.scalar(1, 'I')
        fps = cfg.scalar(2, 'I')
        if not frames or not fps:
            raise MaterialAnimError('frames %s, fps %s' % (frames, fps))
        mats = root.table(2)
        if mats is None:
            raise NoMaterialTable('no material table (root slot 2)')
        out = {}
        for e in mats.tables(0):
            name = e.string(0)
            tracks = {}
            fixed = {}
            for slot, width in ((2, 1), (3, 3)):
                if not e.off(slot):
                    continue
                for tr in e.tables(slot):
                    tname, kind, val = tr.string(0), tr.scalar(1, 'B'), tr.table(2)
                    if not tname or val is None:
                        raise MaterialAnimError('material %s: a track with no name or value' % name)
                    keys = _keys(kind, val, width, frames)
                    if len({json.dumps(v) for _, v in keys}) > 1:
                        tracks[tname] = {'kind': kind, 'keys': [[f, v] for f, v in keys]}
                    elif UV_TRANSLATE.match(tname) and UV_TRANSLATE.match(tname).group(1) == '1':
                        fixed[tname] = {'kind': 3, 'keys': [[0, keys[0][1]]]}
            if tracks:
                out[name] = {**fixed, **tracks}
    except (struct.error, IndexError, UnicodeDecodeError, ValueError) as x:
        raise MaterialAnimError('the layout is not the one read from the bytes: %s' % x)
    return {'frames': frames, 'fps': fps, 'materials': out}


def unplayed(decoded):
    """(material, track) pairs that move and that the game does not play (rotate, scale, colour, any other name)."""
    return [(m, t) for m, tr in decoded['materials'].items() for t in tr if not any(p.match(t) for p in PLAYED)]


def _first_last(keys):
    a, b = keys[0][1], keys[-1][1]
    return (a, b) if isinstance(a, list) else ([a], [b])


def failing(decoded):
    """(material, track) pairs that are not seamless at the wrap: the last value differs from the first, and (for a UV translate) the
    difference is not a whole number of repeats."""
    bad = []
    for m, tr in decoded['materials'].items():
        for t, d in tr.items():
            a, b = _first_last(d['keys'])
            if all(x == y for x, y in zip(a, b)):   # the keys are float32 values read from the file: the same number is the same value
                continue
            if UV_TRANSLATE.match(t) and f32(b[0] - a[0]) == round(f32(b[0] - a[0])):   # whole repeats: the float32 difference the game computes is a whole number
                continue
            bad.append((m, t))
    return bad


def sidecar(decoded):
    return {'frames': decoded['frames'], 'fps': decoded['fps'], 'materials': decoded['materials']}


def write_sidecar(anm_path, out_glb, log=print):
    """Writes `<out_glb minus .glb>.anim.json` and returns its path, or None: no animation file beside the model, nothing moves, the
    file does not decode or a moving track does not wrap seamlessly (both raise `MaterialAnimError` naming the file and the problem)."""
    name = os.path.basename(anm_path)
    if not os.path.isfile(anm_path):
        log(f'animation: {name}: no animation file beside the model, no sidecar')
        return None
    try:
        d = decode(open(anm_path, 'rb').read())
    except MaterialAnimError as x:
        raise MaterialAnimError(f'{name}: not decoded: {x}') from x
    if not d['materials']:
        log(f'animation: {name}: no track moves')
        return None
    for m, t in unplayed(d):
        log(f'animation: {name}: {m} {t} moves and the game plays no such track')
    bad = failing(d)
    if bad:
        raise MaterialAnimError(f'{name}: not seamless at the wrap: {bad}')
    dst = out_glb[:-len('.glb')] + '.anim.json' if out_glb.endswith('.glb') else out_glb + '.anim.json'
    with open(dst, 'w', encoding='utf-8') as f:
        json.dump(sidecar(d), f, separators=(',', ':'))
    n = sum(len(t) for t in d['materials'].values())
    log(f'animation: {name}: {n} moving track(s) of {len(d["materials"])} material(s), {d["frames"]} frames at {d["fps"]}, sidecar {os.path.getsize(dst)} bytes')
    return dst


def drawn_materials(glb_path):
    """The names of the glTF materials that a mesh of a node of the glb still draws (a node whose mesh was left out draws nothing)."""
    data = open(glb_path, 'rb').read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(bytes(data[20:20 + n]))
    used = set()
    for node in j['nodes']:
        if 'mesh' in node:
            for prim in j['meshes'][node['mesh']]['primitives']:
                if 'material' in prim:
                    used.add(j['materials'][prim['material']].get('name', ''))
    return used


def keep_drawn(sidecar_path, glb_path, log=print):
    """Takes out of a written sidecar the materials no mesh of the finished glb draws (the importer leaves furniture out of the deck scene
    after the clip is read; the game binds every material the clip names to a mesh of the scene and stops by name when one has none). Each
    dropped material is named in the log. Returns the sidecar's path, or None (and removes it) when no material is left."""
    d = json.load(open(sidecar_path, encoding='utf-8'))
    used = drawn_materials(glb_path)
    name = os.path.basename(sidecar_path)
    for m in sorted(set(d['materials']) - used):
        log(f'animation: {name}: material {m} is drawn by no mesh of the scene (its nodes are left out): its tracks are not kept')
        del d['materials'][m]
    if not d['materials']:
        os.remove(sidecar_path)
        log(f'animation: {name}: no material of the clip is drawn, no sidecar')
        return None
    with open(sidecar_path, 'w', encoding='utf-8') as f:
        json.dump(d, f, separators=(',', ':'))
    return sidecar_path


def survey(romfs, log=print):
    """Every loose own animation (a .gfbanm with a .gfbmdl of the same name beside it) of bin/field/model: how many decode, how many are
    seamless, the size their sidecars would have. Returns (files, decoded, seamless, bytes)."""
    base = os.path.join(romfs, 'bin', 'field', 'model')
    files = ok = loop = size = 0
    for d, _, names in sorted(os.walk(base)):
        for n in sorted(names):
            if not n.endswith('.gfbanm') or not os.path.isfile(os.path.join(d, n[:-len('.gfbanm')] + '.gfbmdl')):
                continue
            files += 1
            try:
                dec = decode(open(os.path.join(d, n), 'rb').read())
            except MaterialAnimError as x:
                log(f'animation: {n}: not decoded: {x}')
                continue
            ok += 1
            bad = failing(dec)
            if bad:
                log(f'animation: {n}: not seamless at the wrap, not played: {bad}')
            else:
                loop += 1
            size += len(json.dumps(sidecar(dec), separators=(',', ':')))
    log(f'animation: {files} own animation file(s): {ok} decode, {loop} seamless, sidecars {size} bytes in all')
    return files, ok, loop, size


def glb_material_names(glb_path):
    """The material names a made glb carries (the made piece keeps its source model's own spelling)."""
    data = open(glb_path, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    return {m.get('name') for m in json.loads(data[20:20 + n]).get('materials', [])}


def piece_decoded(glb_path, sources, log=print, label=''):
    """Row letsgo-animations-built-rooms-and-packs, rule 1: the decoded clip of one cut piece, or None.
    `sources` is a list of (anm_path or None, names): the animation file of each source model the piece was cut from, and the material
    names OF THAT MODEL the piece took. A track belongs to the piece only if its material is in the piece's glb AND came from the model
    whose file holds it (names are unique only within one model); a piece from two models takes each model's tracks for that model's
    materials; a material both models give different tracks gets none, and the log names the piece. A track that is not seamless
    at the wrap is left out (named in the log), the same test as a whole scene's, and the clip's other tracks are kept. A source animation file that cannot be decoded stops with an error
    that names the piece."""
    names = glb_material_names(glb_path)
    merged, clash, clocks = {}, set(), set()
    for anm, took in sources:
        if not anm:
            continue
        if not os.path.isfile(anm):
            raise MaterialAnimError(f'{label}: its source animation file {anm} is not a file')
        try:
            d = decode(open(anm, 'rb').read())
        except NoMaterialTable:
            continue    # a bone or visibility clip: the model has no material animation, so the piece has none from it
        except MaterialAnimError as x:
            raise MaterialAnimError(f'{label}: {os.path.basename(anm)} cannot be decoded: {x}')
        mine = {m: t for m, t in d['materials'].items() if m in names and m in took}
        if mine:
            clocks.add((d['frames'], d['fps']))
        for m, t in mine.items():
            if m in merged and merged[m] != t:
                clash.add(m)
            merged[m] = t
    for m in sorted(clash):
        del merged[m]
        log(f'animation: {label}: material {m} has different tracks in its two source models: no track for it')
    if not merged:
        return None
    if len(clocks) > 1:
        log(f'animation: {label}: its source models run at different clocks {sorted(clocks)}: no sidecar')
        return None
    frames, fps = next(iter(clocks))
    d = {'frames': frames, 'fps': fps, 'materials': merged}
    for m, t in unplayed(d):
        log(f'animation: {label}: {m} {t} moves and the game plays no such track')
    # Each track is judged on its own: a track that is not seamless at the wrap is left out (named in the log), the seamless ones of the same
    # clip are kept (BUG-96368d14: the Trainer Tower lobby monitor lost its UV scroll with one track that does not wrap).
    bad = failing(d)
    if bad:
        log(f'animation: {label}: not seamless at the wrap, not played: {bad}')
        for m, t in bad:
            del d['materials'][m][t]
        d['materials'] = {m: t for m, t in d['materials'].items() if t}
        if not d['materials']:
            return None
    return d


def write_piece_sidecar(glb_path, sources, log=print, label=''):
    """Writes `<glb minus .glb>.anim.json` for a cut piece (`piece_decoded`) and returns its path, or None."""
    d = piece_decoded(glb_path, sources, log, label)
    if d is None:
        return None
    dst = glb_path[:-len('.glb')] + '.anim.json'
    with open(dst, 'w', encoding='utf-8') as f:
        json.dump(sidecar(d), f, separators=(',', ':'))
    log(f'animation: {label}: {sum(len(t) for t in d["materials"].values())} moving track(s) of {len(d["materials"])} material(s), sidecar {os.path.getsize(dst)} bytes')
    return dst


# The shared pack (bin/field/model/anm, 85 files of buildmodel.gfpak models). A file is AMBIENT only if its stem is exactly its model's name;
# every other file (a suffix such as _l _r _s, door clips _start _loop _end wait, pokeNN, a door's open and close) is an EVENT clip played when
# something happens, which this row does not build.
def pack_files(romfs, model_names, log=print):
    """Sorts the files of model/anm: returns (ambient, event, bone_only, still) lists of file stems. `model_names` is the set of the pack's model
    names (the first bone of each buildmodel.gfpak model). Ambient = stem is a model name, else event. `bone_only` = the file holds no material
    table at all (a bone or visibility clip); `still` = it holds a material table in which nothing moves. A file that cannot be read or decoded
    stops with an error that names it."""
    base = os.path.join(romfs, 'bin', 'field', 'model', 'anm')
    ambient, event, bone_only, still = [], [], [], []
    for n in sorted(os.listdir(base)):
        if not n.endswith('.gfbanm'):
            continue
        stem = n[:-len('.gfbanm')]
        try:
            with open(os.path.join(base, n), 'rb') as f:
                data = f.read()
        except OSError as x:
            raise MaterialAnimError('shared pack: %s cannot be read: %s' % (n, x))
        try:
            moves = bool(decode(data)['materials'])
            has_table = True
        except NoMaterialTable:
            moves, has_table = False, False
        except MaterialAnimError as x:
            raise MaterialAnimError('shared pack: %s cannot be decoded: %s' % (n, x))
        if not has_table:
            bone_only.append(stem)
        elif not moves:
            still.append(stem)
        (ambient if stem in model_names else event).append(stem)
    log(f'animation: shared pack: {len(ambient) + len(event)} file(s) decoded: {len(ambient)} ambient (named as their model), {len(event)} event clip(s) not played, '
        f'{len(bone_only)} with no material table (bone clips, counted not built), {len(still)} with a material table in which nothing moves')
    return ambient, event, bone_only, still
