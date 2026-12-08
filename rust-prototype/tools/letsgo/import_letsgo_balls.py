"""Import Let's Go's own Poke Ball models and their capture clips, from the player's local Let's Go RomFS (0.11.0 W-2).

usage: python import_letsgo_balls.py <Let's Go RomFS root>      (import_letsgo_trainers.py runs it after the people)

Five ball packs of bin/archive/chara/data/ob have a model: ob0204 the POKE BALL (it also holds the capture clips),
ob0201 MASTER, ob0202 ULTRA, ob0203 GREAT, ob0212 PREMIER. Each becomes assets/models/ball_<kind>/ball_<kind>.glb with
the original skeleton (char2glb) and the ball's clips, named for what the battle shows (BALL_CLIPS below, every name
a clip of the POKE BALL's pack). All five balls share one skeleton (Waist, LowerParts, UpperParts), so every ball
plays the POKE BALL's clips on its own model. A ball with no pack of its own (SAFARI, NET, DIVE, NEST, REPEAT, TIMER,
LUXURY) gets the model nearest its colours with its colour picture turned to the ball's own (RECOLOURED, recolour_glb). Each model is an
entry of assets/models/slice-models.json (moves "static", like every thing).

Let's Go's files are read in place and only the models and clips made here are written; nothing of the game is copied
or printed.
"""
import colorsys
import hashlib
import io
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import anim_names, char2glb, gfbanm, gfpak

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The balls that have a model: (the game's key, the pack). The key is what src/battle_stage.rs ball_key looks up.
BALLS = [
    ('poke', 'ob0204_00_monsterball'),
    ('master', 'ob0201_00_masterball'),
    ('ultra', 'ob0202_00_ultraball'),
    ('great', 'ob0203_00_greatball'),
    ('premier', 'ob0212_00_premierball'),
]
# The seven FireRed balls with no pack of their own (0.17.0, move-looks-generic-census): (the game's key, the ball whose model is nearest,
# the ball's own main colour). The colour is `main_colour` of the ball's own icon (graphics/items/icons/<ball>.png) in its own icon
# palette (graphics/items/icon_palettes/<ball>.pal; the icon table gives TIMER the REPEAT BALL's palette): the palette entry that most of
# the icon's coloured pixels use, the coloured ones being those above Otsu's cut of the icon's own saturations. The values below are what
# that rule gives on FireRed's files (test_balls.py checks them against reference/pokefirered when it is here); the model is the nearest
# ball's, its colour picture turned to that colour by `recolour_glb`. The key is what src/battle_stage.rs ball_key looks up (item numbers
# 5 to 11, include/constants/items.h).
RECOLOURED = [
    ('safari', 'ultra', (74, 148, 98)),
    ('net', 'great', (74, 180, 197)),
    ('dive', 'great', (139, 205, 255)),
    ('nest', 'premier', (123, 197, 57)),
    ('repeat', 'poke', (222, 90, 57)),
    ('timer', 'premier', (222, 90, 57)),
    ('luxury', 'ultra', (213, 156, 49)),
]
# The clips the battle plays, by the name the game looks up, and the clip of the POKE BALL's pack each one is:
#   Absorb  the lid opens on the Pokemon that goes into the ball (the throw's hit, a recall)
#   Open    the lid opens and the Pokemon comes out (a send-out, a break-out: Let's Go's "failure")
#   Fall    the ball falls to the ground and settles (85 frames at 60 a second)
#   Rock1..3  one shake of the ball; the game plays the first for the first shake, and so on round
#   Close   the lid closes on the Pokemon that went in (11 frames)
#   Click   the ball is caught: it closes and glints (25 frames)
#   Wait    the ball resting on the ground (161 frames)
BALL_CLIPS = {
    'Absorb': 'capture01_absorb',
    'Open': 'capture01_failure',
    'Fall': 'capture01_fall',
    'Rock1': 'capture01_yure01',
    'Rock2': 'capture01_yure02',
    'Rock3': 'capture01_yure03',
    'Close': 'capture01_close',
    'Click': 'capture01_success',
    'Wait': 'capture01_waitB',
}


def glb_parts(data):
    """(the glTF json, the binary chunk) of a .glb."""
    magic, version, _ = struct.unpack('<4sII', data[:12])
    if magic != b'glTF' or version != 2:
        raise ValueError('not a glb')
    at, doc, binary = 12, None, b''
    while at < len(data):
        size, kind = struct.unpack('<I4s', data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if kind == b'JSON':
            doc = json.loads(body.decode('utf8'))
        elif kind == b'BIN\0':
            binary = body
        at += 8 + size
    return doc, binary


def glb_bytes(doc, binary):
    text = json.dumps(doc, separators=(',', ':')).encode('utf8')
    text += b' ' * (-len(text) % 4)
    binary += b'\0' * (-len(binary) % 4)
    total = 12 + 8 + len(text) + 8 + len(binary)
    return struct.pack('<4sII', b'glTF', 2, total) + struct.pack('<I4s', len(text), b'JSON') + text + struct.pack('<I4s', len(binary), b'BIN\0') + binary


def main_hue(rgb):
    """(hue, saturation, value) of a colour, each 0 to 1."""
    return colorsys.rgb_to_hsv(*[c / 255 for c in rgb])


def otsu(values):
    """The threshold that splits `values` (0 to 1) into two groups with the widest gap between their means (Otsu's method): computed from
    the picture itself, never a number picked by hand. Returns None when every value is alike."""
    import numpy as np
    hist, edges = np.histogram(values, bins=256, range=(0.0, 1.0))
    total = hist.sum()
    if total == 0 or (hist > 0).sum() < 2:
        return None
    mids = (edges[:-1] + edges[1:]) / 2
    w0 = np.cumsum(hist) / total
    w1 = 1 - w0
    m0 = np.cumsum(hist * mids) / np.maximum(np.cumsum(hist), 1)
    m1 = (np.sum(hist * mids) - np.cumsum(hist * mids)) / np.maximum(total - np.cumsum(hist), 1)
    between = w0 * w1 * (m0 - m1) ** 2
    return float(edges[int(np.argmax(between)) + 1])


def main_colour(indices, palette):
    """The main colour of an icon: `indices` is its pixels' palette indices (0 is the transparent one), `palette` its 16 RGB entries. The
    pixels' saturations split into the coloured and the grey by Otsu's method (as in `recolour_texels`); the colour is the palette entry
    that most of the coloured pixels use."""
    from collections import Counter
    used = Counter(i for i in indices if i != 0)
    sat = {i: (max(palette[i]) - min(palette[i])) / max(max(palette[i]), 1) for i in used}
    cut = otsu([sat[i] for i, n in used.items() for _ in range(n)])
    if cut is None:
        raise ValueError('the icon has one saturation all over: there is no coloured part')
    coloured = [(n, i) for i, n in used.items() if sat[i] >= cut]
    if not coloured:
        raise ValueError('the icon has no coloured pixel')
    return tuple(palette[max(coloured)[1]])


def recolour_texels(rgba, target):
    """The ball's colour picture (an RGBA array) with its colour turned to `target` (an RGB): the texels with colour (the picture's own
    saturation splits into the coloured and the grey ones by Otsu's method, so the white, the black and the greys of the band and the
    button stay as they are) turn their hue by the distance between the picture's own main hue (weighted by how much colour and light each
    texel has) and the target's, so a second colour (the GREAT BALL's red stripes) keeps its place beside the first; their saturation and
    value are scaled by the ratio of the target's to the picture's own main saturation and value (only the range 0 to 1 limits them);
    the alpha is not touched."""
    import numpy as np
    rgb = rgba[..., :3].astype(np.float64) / 255
    mx, mn = rgb.max(-1), rgb.min(-1)
    sat = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-9), 0.0)
    cut = otsu(sat)
    if cut is None:
        raise ValueError('the ball picture has one saturation all over: there is no coloured part to turn')
    pick = sat >= cut
    if not pick.any():
        raise ValueError('the ball picture has no coloured texel to turn')
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    d = np.maximum(mx - mn, 1e-9)
    hue = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) / 6
    weight = (sat * mx)[pick]
    angle = hue[pick] * 2 * np.pi
    own_h = (np.arctan2((np.sin(angle) * weight).sum(), (np.cos(angle) * weight).sum()) / (2 * np.pi)) % 1
    own_s = float((sat[pick] * weight).sum() / weight.sum())
    own_v = float((mx[pick] * weight).sum() / weight.sum())
    th, ts, tv = main_hue(target)
    new_h = (hue + th - own_h) % 1
    new_s = np.clip(sat * ts / max(own_s, 1e-6), 0, 1)
    new_v = np.clip(mx * tv / max(own_v, 1e-6), 0, 1)
    h6 = new_h * 6
    i = np.floor(h6).astype(int) % 6
    f = h6 - np.floor(h6)
    p, q, t = new_v * (1 - new_s), new_v * (1 - new_s * f), new_v * (1 - new_s * (1 - f))
    out = np.stack([np.choose(i, [new_v, q, p, p, t, new_v]), np.choose(i, [t, new_v, new_v, q, p, p]), np.choose(i, [p, p, t, new_v, new_v, q])], -1)
    result = rgba.copy()
    result[..., :3][pick] = np.round(out[pick] * 255).astype(rgba.dtype)
    return result


def recolour_glb(data, target):
    """A copy of a ball's .glb whose colour picture (the image named *_obj_col) is turned to `target` by `recolour_texels`; the model, its
    skeleton and its clips are byte for byte the same (the binary chunk is rebuilt with the one image replaced)."""
    import numpy as np
    from PIL import Image
    doc, binary = glb_parts(data)
    picture = next((i for i in doc['images'] if str(i.get('name', '')).endswith('_obj_col')), None)
    if picture is None:
        raise ValueError('the ball has no colour picture')
    views = doc['bufferViews']
    view = views[picture['bufferView']]
    start = view.get('byteOffset', 0)
    png = binary[start:start + view['byteLength']]
    image = Image.open(io.BytesIO(png)).convert('RGBA')
    out = io.BytesIO()
    Image.fromarray(recolour_texels(np.array(image), target), 'RGBA').save(out, 'PNG')
    new = out.getvalue()
    # Rebuild the binary chunk: every view in its old order, the picture's with its new bytes, each on a four-byte boundary.
    order = sorted(range(len(views)), key=lambda k: views[k].get('byteOffset', 0))
    chunk, offsets = b'', {}
    for k in order:
        v = views[k]
        old = binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
        body = new if v is view else old
        chunk += b'\0' * (-len(chunk) % 4)
        offsets[k] = (len(chunk), len(body))
        chunk += body
    for k, (offset, length) in offsets.items():
        views[k]['byteOffset'], views[k]['byteLength'] = offset, length
    doc['buffers'][0]['byteLength'] = len(chunk) + (-len(chunk) % 4)
    return glb_bytes(doc, chunk)


def pack_path(romfs, pack):
    return os.path.join(romfs, 'bin', 'archive', 'chara', 'data', 'ob', pack + '.gfpak')


def ball_clips(poke_pack):
    """{the game's clip name: parsed clip} from the POKE BALL's pack. The capture clips are written under two
    file headers (04 and 0c root offsets): gfbanm reads both, so each is tried by name, whatever its header."""
    files = gfpak.read(poke_pack)
    index = anim_names.file_indexes(files, gfpak.name_hashes(poke_pack))
    out = {}
    for name, source in BALL_CLIPS.items():
        if source not in index:
            raise ValueError('the POKE BALL pack has no clip %s' % source)
        out[name] = gfbanm.load(files[index[source]][1])
    return out


def main(romfs):
    models = os.path.join(ROOT, 'assets', 'models')
    manifest_path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(manifest_path, encoding='utf8')) if os.path.exists(manifest_path) else []
    entries = {e['key']: e for e in manifest}
    poke = pack_path(romfs, BALLS[0][1])
    if not os.path.exists(poke):
        print('balls: no POKE BALL pack in this RomFS; the balls stay drawn by the game')
        return 0
    clips = ball_clips(poke)
    made, failed = [], []
    for kind, pack in BALLS:
        src = pack_path(romfs, pack)
        key = 'ball_' + kind
        if not os.path.exists(src):
            failed.append((key, 'no pack %s' % pack))
            continue
        entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
        dst = os.path.join(models, entry['file'].split('/', 1)[1])
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        tmp = dst + '.new'
        try:
            # A thing: it stands on its origin (stand), and plays the clips above on its own skeleton.
            info = char2glb.convert(src, tmp, clips=dict(clips), stand=True)
        except Exception as e:
            failed.append((key, e))
            if os.path.exists(tmp):
                os.remove(tmp)
            continue
        os.replace(tmp, dst)
        entry.update(letsgo_pack='bin/archive/chara/data/ob/%s.gfpak' % pack, clip_speed=[0, 0, 0], moves='static',
                     sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())
        entry.pop('height', None)
        entry.pop('scale', None)
        entries[key] = entry
        made.append(key)
        print(key, 'clips', info['clips'])
    # The seven balls with no pack: the nearest ball's model in the ball's own colour.
    for kind, base, colour in RECOLOURED:
        key, base_key = 'ball_' + kind, 'ball_' + base
        if base_key not in made:
            failed.append((key, 'no %s to turn' % base_key))
            continue
        entry = dict(entries[base_key], key=key, file='models/%s/%s.glb' % (key, key))
        dst = os.path.join(models, entry['file'].split('/', 1)[1])
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        # No try: a ball that cannot be turned stops Setup (a missing recolour is never a success).
        data = recolour_glb(open(os.path.join(models, entries[base_key]['file'].split('/', 1)[1]), 'rb').read(), colour)
        open(dst, 'wb').write(data)
        entry['sha256'] = hashlib.sha256(data).hexdigest()
        entry['recoloured_from'] = base_key
        entries[key] = entry
        made.append(key)
        print(key, 'turned from', base_key)
    # Keep the manifest's order: the entries already there first, the balls after.
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    json.dump([entries[k] for k in keys], open(manifest_path, 'w', encoding='utf8'), indent=2)
    for key, why in failed:
        print(key, 'not imported (drawn as the ball it is made from, or the POKE BALL):', why)
    print('balls: %d of %d ball models made' % (len(made), len(BALLS) + len(RECOLOURED)))
    if failed:
        # A ball that is not made stops Setup (the people's step calls this, so its exit code is this one).
        raise SystemExit('balls: %d of %d ball models made, so Setup stops: %s' % (len(made), len(BALLS) + len(RECOLOURED), ', '.join(k for k, _ in failed)))
    return len(made)


if __name__ == '__main__':
    main(sys.argv[1])
