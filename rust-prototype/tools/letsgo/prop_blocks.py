"""D-1020: the cells a solid Let's Go prop covers that FireRed lets one walk are blocked.

A prop with a solid body (today the fountain: its rim and its water, `scenery_kinds.is_fountain`) is drawn over some cells FireRed's
own map lets a player or a person walk (Celadon's fountain over the row of paving below FireRed's blocked basin cells): one then walked
into the basin. FireRed's map is not edited: this writes <map>_blocks.json, a file of its own, the cells the prop covers by at least
BLOCK_SHARE of the cell (the importer's own "covered" share, wall_faces.FACE_SHOWN, SF-6) among the cells whose FireRed collision is none.
The game reads the file beside <map>_walls.json (models.rs) and refuses a step onto those cells. A map with no such cell gets no file.
Paving and a low step ring round the prop are other materials and stay walkable.
"""
import glb_stage
import json
import math
import os

import scenery_kinds
import wall_faces
import world_fit

SUB = world_fit.SUB
BLOCK_SHARE = wall_faces.FACE_SHOWN


def blocks_name(mid):
    return mid + '_blocks.json'


def covered_share(tris):
    """{(x, z): the share of the cell (0..1) the triangles cover}, counted on the importer's own samples (world_fit.tri_samples, SUB a cell)."""
    samples = set()
    for tri in tris:
        samples |= world_fit.tri_samples(tri)
    count = {}
    for sx, sz in samples:
        cell = (math.floor(sx / SUB), math.floor(sz / SUB))
        count[cell] = count.get(cell, 0) + 1
    return {c: n / (SUB * SUB) for c, n in count.items()}


def firered_walkable(fm, x, z):
    """FireRed's collision on the cell is none (the game's terrain_walkable: the collision bits of the map word)."""
    width = len(fm['tiles'][0])
    if not (0 <= x < width and 0 <= z < len(fm['tiles'])):
        return False
    return (fm['cells'][z * width + x] >> 10) & 3 == 0


def prop_blocks(fm, material_tris):
    """[(x, z, material, share)] sorted: each cell FireRed lets walk that one fountain material covers by at least BLOCK_SHARE.
    `material_tris`: [(material name, triangle)] of the area's written scenes."""
    by_material = {}
    for material, tri in material_tris:
        if scenery_kinds.is_fountain(material):
            by_material.setdefault(material, []).append(tri)
    out = {}
    for material, tris in by_material.items():
        for (x, z), share in covered_share(tris).items():
            if share >= BLOCK_SHARE and firered_walkable(fm, x, z) and share > out.get((x, z), ('', 0.))[1]:
                out[(x, z)] = (material, share)
    return sorted((x, z, m, s) for (x, z), (m, s) in out.items())


def write_blocks(out, mid, entry, fm, log=print):
    """Writes <mid>_blocks.json from the scenes the importer wrote, and logs each cell with the prop's material and the share (nothing is
    written, nothing logged, for a map with no such cell). Returns the cells."""
    tris = []
    for scene in entry['scenes']:
        for _, material, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(scene['path'])), materials=True):
            tris.append((material, tri))
    found = prop_blocks(fm, tris)
    if not found:
        return []
    cells = [[x, z] for x, z, _, _ in found]
    glb_stage.put(os.path.join(out, blocks_name(mid)), json.dumps({'cells': cells, 'rule': f'D-1020: covered by a solid prop by at least {BLOCK_SHARE} of the cell, FireRed collision none',
               'by': [{'cell': [x, z], 'material': m, 'share': round(s, 3)} for x, z, m, s in found]},
              ).encode())
    for x, z, m, s in found:
        log(f"{mid}: cell ({x},{z}) blocked, FireRed lets it walk: Let's Go prop {m} covers {s:.2f} of it (D-1020, share >= {BLOCK_SHARE})")
    return cells
