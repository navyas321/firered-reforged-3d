"""BUG-2ade1ce1: Let's Go's Cerulean Cave lays pools of crystal light on its floor (cut-out quads of an emission material, coloured by their corners).
Drawn as solid paint they were flat pink, yellow-green and grey splashes. They are light: added onto the floor with their alpha (extras.lg.blend "add",
which the game draws as AlphaMode::Add: nothing behind is hidden and no depth is written)."""
import hashlib
import json
import os
import struct


def is_glow(material):
    extras = (material.get('extras') or {}).get('lg') or {}
    return material.get('alphaMode') == 'MASK' and 'Emission' in str(extras.get('shader')) and '|' in material.get('name', '')


def light_file(path):
    """The glow materials of the glb at `path` are written to be drawn as light. Returns how many were changed."""
    with open(path, 'rb') as f:
        raw = f.read()
    n = struct.unpack_from('<I', raw, 12)[0]
    j = json.loads(raw[20:20 + n])
    changed = 0
    for m in j.get('materials', []):
        if is_glow(m) and m['extras']['lg'].get('blend') != 'add':
            m['extras']['lg']['blend'] = 'add'
            changed += 1
    if not changed:
        return 0
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    body = raw[20 + n:]
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + body)
    return changed


def apply(out, mid, entry, log=print):
    """Every scene of the cave's manifest `entry` with its pools of light drawn as light (the hashes set anew). Returns how many materials changed."""
    total = 0
    for scene in entry.get('scenes', []):
        path = os.path.join(out, os.path.basename(scene['path']))
        if not path.endswith('.glb') or not os.path.exists(path):
            continue
        changed = light_file(path)
        if changed:
            total += changed
            with open(path, 'rb') as f:
                scene['sha256'] = hashlib.sha256(f.read()).hexdigest()
    if total:
        log(f"{mid}: {total} pool(s) of light on the cave's floor are drawn as light, not paint (BUG-2ade1ce1)")
    return total
