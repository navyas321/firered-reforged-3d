"""BUG-2ade1ce1: Let's Go's Cerulean Cave lays glow decals on its floor (cut-out quads of an emission material, coloured by their corners: a light of
the crystals that its shader adds to the floor). Drawn as paint they were flat pink, yellow-green and grey splashes. A cave draws none."""
import hashlib
import json
import os
import struct


def is_glow(material):
    extras = (material.get('extras') or {}).get('lg') or {}
    return material.get('alphaMode') == 'MASK' and 'Emission' in str(extras.get('shader')) and '|' in material.get('name', '')


def drop_file(path):
    """The glow primitives of the glb at `path` go (their meshes' other primitives stay). Returns how many went."""
    with open(path, 'rb') as f:
        raw = f.read()
    n = struct.unpack_from('<I', raw, 12)[0]
    j = json.loads(raw[20:20 + n])
    glow = {i for i, m in enumerate(j.get('materials', [])) if is_glow(m)}
    gone, empty = 0, set()
    drawn = {node['mesh'] for node in j.get('nodes', []) if 'mesh' in node}
    for i, mesh in enumerate(j.get('meshes', [])):
        if i not in drawn:
            continue
        kept = [p for p in mesh['primitives'] if p.get('material') not in glow]
        if len(kept) == len(mesh['primitives']):
            continue
        gone += len(mesh['primitives']) - len(kept)
        if kept:
            mesh['primitives'] = kept
        else:
            empty.add(i)      # a mesh of nothing is no valid glTF: its nodes drop it, the mesh stays unused
    if not gone:
        return 0
    for node in j.get('nodes', []):
        if node.get('mesh') in empty:
            del node['mesh']
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    body = raw[20 + n:]
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + body)
    return gone


def apply(out, mid, entry, log=print):
    """Every scene of the cave's manifest `entry` without its glow decals (the hashes set anew). Returns how many primitives went."""
    total = 0
    for scene in entry.get('scenes', []):
        path = os.path.join(out, os.path.basename(scene['path']))
        if not path.endswith('.glb') or not os.path.exists(path):
            continue
        gone = drop_file(path)
        if gone:
            total += gone
            with open(path, 'rb') as f:
                scene['sha256'] = hashlib.sha256(f.read()).hexdigest()
    if total:
        log(f"{mid}: {total} glow decal(s) of the cave's floor are not drawn (BUG-2ade1ce1)")
    return total
