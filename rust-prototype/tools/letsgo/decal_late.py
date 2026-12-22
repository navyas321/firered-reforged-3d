"""Shadow decals on the final ground (saffron-strips): a ground shadow's decal in a scene file is laid on the ground the file's own map draws, 2 cm over it, once the
water pass has cut and raised that ground. The scene step lays them on the model's ground; the border and wet passes then cut and level the ground, and a decal vertex is left
under it (thin black lines on the grass, Saffron's connection road) or over a ground that is no more. A vertex takes the nearest ground layer of the map's files within REACH of
its height (a decal over a roof, a bridge or another floor keeps what it has), and a vertex that is already on it is not touched (its file keeps its bytes)."""
import glb_stage
import hashlib
import json
import os

import decal_ground
import wet_rules

REACH = 0.3      # a layer of ground farther than this from the vertex (in height) is not the ground the decal lies on
SETTLED = 0.001      # a vertex this near its place stays where it is


def near_ground(ground_at, reach=REACH, lift=decal_ground.LIFT):
    """`(x, z, y) -> the height the vertex belongs at, or None`: the layer of `ground_at(x, z)` nearest to y when it lies within `reach` of the decal's own place (y), and not within SETTLED of it."""
    def ground(x, z, y):
        layers = ground_at(x, z)
        if not layers:
            return None
        g = min(layers, key=lambda h: abs(h + lift - y))
        if abs(g + lift - y) > reach or abs(g + lift - y) <= SETTLED:
            return None
        return g
    return ground


def _is_glb(path):
    with open(path, 'rb') as fh:
        return fh.read(4) == b'glTF'


def apply(out, mid, log=print):
    """The map's scene files (every file its scenery entry names, the fills' too) lay their shadow decals on the map's own ground as it stands now; the entry's sha256 of a file that
    changed is written again. Returns the number of vertices moved."""
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest.get(mid)
    if not isinstance(entry, dict):
        return 0
    files = [(e, os.path.join(out, os.path.basename(e['path']))) for e in entry.get('scenes', [])]
    files = [(e, f) for e, f in files if os.path.exists(f) and _is_glb(f)]
    ground = near_ground(wet_rules.GroundAt([f for _, f in files]).at)
    total = 0
    for e, f in files:
        moved = decal_ground.conform(f, ground, by_height=True)
        if moved:
            e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
            total += moved
    if total:
        with open(mpath + '.part', 'w', encoding='utf-8') as fh:
            json.dump(manifest, fh, indent=1)
        glb_stage.again(os.replace, mpath + '.part', mpath)
        log('%s: shadow decals laid on the finished ground: %d vertices' % (mid, total))
    return total
