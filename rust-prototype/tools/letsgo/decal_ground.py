"""BUG-37debd39: a ground shadow's decal (scenery_kinds.is_shadow_decal) is laid ON the ground the game draws, 2 cm over it, vertex by vertex.
Let's Go lays the decal at the model's own flat height; over a sloped ground that left parts of it under the ground (broken thin lines where the
slope crosses it) and parts over it."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_kinds
import standing_glb

LIFT = 0.02


def _decal(g, prim):
    if 'material' not in prim:
        return False
    return scenery_kinds.is_shadow_decal(g.j['materials'][prim['material']].get('name', '').split('|')[0])


def conform(path, ground, lift=LIFT, by_height=False):
    """Every vertex of every shadow-decal primitive in the scene file `path` is set to `ground(x, z) + lift` (world x, z; the file is rewritten
    only when a vertex moves). `by_height`: `ground(x, z, y)` is asked with the vertex's own height too and answers None where it leaves the vertex as it is. A mesh several nodes place is copied per node (each place has its own ground). Returns the number of vertices set."""
    g = standing_glb.Glb(path)
    users = {}
    for nd in g.j['nodes']:
        if 'mesh' in nd:
            users[nd['mesh']] = users.get(nd['mesh'], 0) + 1
    seen, done = {}, 0
    for path_, _, m in g.mesh_nodes():
        node = g.j['nodes'][path_[-1]]
        mesh = g.j['meshes'][node['mesh']]
        if not any(_decal(g, p) for p in mesh['primitives']):
            continue
        if users[node['mesh']] > 1:
            users[node['mesh']] -= 1
            node['mesh'] = g.own_mesh(node['mesh'])
            mesh = g.j['meshes'][node['mesh']]
        for prim in mesh['primitives']:
            ai = prim['attributes']['POSITION']
            if not _decal(g, prim) or ai in seen or m[1][1] == 0:
                continue
            pos = g.read(ai)
            new = []
            for x, y, z in pos:
                wx, wy, wz = standing_glb.world(m, (x, y, z))
                if by_height:
                    gy = ground(wx, wz, wy)
                    if gy is None:
                        new.append((x, y, z))
                        continue
                else:
                    gy = ground(wx, wz)
                new.append((x, standing_glb.f32((gy + lift - m[1][3] - m[1][0] * x - m[1][2] * z) / m[1][1]), z))
            moved = sum(1 for a, b in zip(pos, new) if tuple(a) != tuple(b)) if by_height else len(new)      # by_height: only what moved is written (a file already right keeps its bytes)
            if moved:
                g.write_positions(ai, new)
            seen[ai] = True
            done += moved
    if done:
        g.save(path)
    return done
