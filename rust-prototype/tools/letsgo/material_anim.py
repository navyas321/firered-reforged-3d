"""Let's Go MATERIAL animation (LOOK-scenery-animations, row letsgo-animations-not-imported).

A model's own animation file (`X.gfbanm` beside `X.gfbmdl`) holds no node tracks: its root slot 2 holds the materials, each with float
tracks (entry slot 2) and colour tracks (entry slot 3, three floats); a track is name (slot 0), kind (slot 1: 1 one fixed value, 2 one
value per frame, 3 framed list of u16 frames, the same codes as gfbanm._vec_track) and a value table (slot 2: values at its slot 0 for
kinds 1 and 2; frames at slot 0 and values at slot 1 for kind 3). The layout was read from the bytes (no published schema); a file whose
layout or track names differ from it is NOT decoded: `MaterialAnimError` names the file's problem, and no sidecar is written.

`decode` keeps only the tracks that MOVE (more than one distinct value). `seamless` is the data's own sign that the clip repeats: for
every moving track the last value equals the first, or (a UV translate) the last minus the first is a whole number of texture repeats.
`write_sidecar` writes `<model>.anim.json` beside the made glb when the clip repeats; else it logs the failing tracks and writes none.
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

# Track names the game plays (LOOK-scenery-animations rule 3): a UV translate, the alpha, the emissive strength. Rotate, scale and colour tracks are
# decoded and listed when they move, but the game plays none of them yet.
UV_TRANSLATE = re.compile(r'^[Tt]ex0*([1-9])_(?:Translate_)?([UV])$')
PLAYED = (UV_TRANSLATE, re.compile(r'^Transparent$'), re.compile(r'^Emissive_Intensity$'))


def half_ulp32(x):
    """Half the spacing of float32 values at x: the most a float32 key can differ from the exact number it stands for (round to nearest).
    The bound is derived from the format, not chosen."""
    if x == 0.0:
        return 2.0 ** -150
    return 2.0 ** (math.frexp(abs(x))[1] - 25)


class MaterialAnimError(Exception):
    pass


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
    """{frames, fps, materials: {material: {track: {kind, keys: [[frame, value], ...]}}}} with only the tracks that move."""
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
            raise MaterialAnimError('no material table (root slot 2)')
        out = {}
        for e in mats.tables(0):
            name = e.string(0)
            tracks = {}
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
            if tracks:
                out[name] = tracks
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
            if UV_TRANSLATE.match(t) and abs(b[0] - a[0] - round(b[0] - a[0])) <= half_ulp32(a[0]) + half_ulp32(b[0]):   # a whole number of repeats, within what float32 can hold of each key
                continue
            bad.append((m, t))
    return bad


def sidecar(decoded):
    return {'frames': decoded['frames'], 'fps': decoded['fps'], 'materials': decoded['materials']}


def write_sidecar(anm_path, out_glb, log=print):
    """Writes `<out_glb minus .glb>.anim.json` and returns its path, or None: no animation file beside the model, nothing moves, the
    file does not decode (named in the log), or a moving track does not wrap seamlessly (named in the log, the clip is not played)."""
    if not os.path.isfile(anm_path):
        return None
    name = os.path.basename(anm_path)
    try:
        d = decode(open(anm_path, 'rb').read())
    except MaterialAnimError as x:
        log(f'animation: {name}: not decoded, no sidecar: {x}')
        return None
    if not d['materials']:
        log(f'animation: {name}: no track moves')
        return None
    for m, t in unplayed(d):
        log(f'animation: {name}: {m} {t} moves and the game plays no such track')
    bad = failing(d)
    if bad:
        log(f'animation: {name}: not seamless at the wrap, not played: {bad}')
        return None
    dst = out_glb[:-len('.glb')] + '.anim.json' if out_glb.endswith('.glb') else out_glb + '.anim.json'
    with open(dst, 'w', encoding='utf-8') as f:
        json.dump(sidecar(d), f, separators=(',', ':'))
    n = sum(len(t) for t in d['materials'].values())
    log(f'animation: {name}: {n} moving track(s) of {len(d["materials"])} material(s), {d["frames"]} frames at {d["fps"]}, sidecar {os.path.getsize(dst)} bytes')
    return dst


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
