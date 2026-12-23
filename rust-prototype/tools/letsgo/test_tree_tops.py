"""Rule T (BUG-fe5e733b): a tree ends in leaves."""
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import glb_merge          # noqa: E402
import tree_tops          # noqa: E402


def box_trunk(x, z, top, half=0.3):
    c = [(x - half, z - half), (x + half, z - half), (x + half, z + half), (x - half, z + half)]
    out = []
    for (ax, az), (bx, bz) in zip(c, c[1:] + c[:1]):
        out += [((ax, 0.0, az), (bx, 0.0, bz), (bx, top, bz)), ((ax, 0.0, az), (bx, top, bz), (ax, top, az))]
    return out


def side_fan(x, z, y):
    """A leaf fan on a branch east of the trunk at (x, z), height y: a flat diamond 1.2 long."""
    root, tip = (x + 0.2, y, z), (x + 1.4, y + 0.2, z)
    return [(root, (x + 0.8, y + 0.1, z - 0.5), tip), (root, tip, (x + 0.8, y + 0.1, z + 0.5))]


def real_crown(x, z, y):
    ring = [(x + 0.9 * math.cos(math.tau * k / 8), y - 0.2, z + 0.9 * math.sin(math.tau * k / 8)) for k in range(8)]
    return [((x, y + 0.6, z), a, b) for a, b in zip(ring, ring[1:] + ring[:1])]


FM = dict(tiles=['X..X', 'XXXX', 'XXXX', 'XXXX'])
GROUND = lambda x, z: 0.0


def forest():
    return [dict(trunk=box_trunk(0, 2, 9.0), leaves=side_fan(0, 2, 3.0) + side_fan(0, 2, 6.0)),     # the thick trunk, blocked round
            dict(trunk=box_trunk(0, 0, 9.0), leaves=side_fan(0, 0, 3.0)),                           # beside a walked cell
            dict(trunk=box_trunk(3, 3, 8.0), leaves=[]),                                            # no leaf at all
            dict(trunk=box_trunk(3, 1, 5.0, 0.15), leaves=real_crown(3, 1, 5.0))]                   # a slim tree with a real crown


def test_a_fan_beside_a_trunk_hides_nothing_and_a_crown_over_it_does():
    t = forest()
    assert not tree_tops.closed(t[0]['trunk'], t[0]['leaves'])
    assert tree_tops.closed(t[3]['trunk'], t[3]['leaves'])


def test_every_open_tree_is_cut_and_closed_and_a_closed_one_is_left():
    trees = forest()
    plan = tree_tops.plan(trees, FM, GROUND)
    assert plan[3] is None, 'the slim tree is unchanged'
    assert [p is not None for p in plan[:3]] == [True, True, True]
    for tree, p in zip(trees[:3], plan):
        assert p['cut'] == 5.0, "the median top of the map's closed trees"
        leaves = [t for fan in p['crown'] for t in fan]
        cut_trunk = [tuple((v[0], min(v[1], p['cut']), v[2]) for v in t) for t in tree['trunk']]
        assert tree_tops.closed(cut_trunk, leaves), p
        assert len(p['crown']) == tree_tops.RING + 1
    assert plan[2]['fan_of'] != 2, 'a bare trunk takes a neighbour\'s fan'


def test_no_made_leaf_hangs_low_over_a_walked_cell():
    low = [dict(trunk=box_trunk(0, 0, 2.1), leaves=side_fan(0, 0, 1.0))]
    p = tree_tops.plan(low, FM, GROUND)[0]
    walked = [v for fan in p['crown'] for t in fan for v in t if tree_tops.area_rules.walkable(FM, *tree_tops.area_rules.cell_of(v[0], v[2]))]
    assert walked and min(v[1] for v in walked) >= tree_tops.WALKED_CLEAR - 1e-9


def write_forest(path, trees):
    """The made-up forest as a scene file under a root scaled 0.01, as the converter writes one."""
    out = glb_merge.Out()
    out.j['materials'] = [dict(name='shadowtable01_t|wood01_forest'), dict(name='shadowtable01_t3|leaf02_forest')]
    prims = []
    for material, key in ((0, 'trunk'), (1, 'leaves')):
        pts = [tuple(c * 100 for c in v) for tree in trees for tri in tree[key] for v in tri]
        data = b''.join(struct.pack('<3f', *p) for p in pts)
        out.j['accessors'].append(dict(bufferView=out.view(data, {}), componentType=5126, type='VEC3', count=len(pts)))
        ids = b''.join(struct.pack('<I', k) for k in range(len(pts)))
        out.j['accessors'].append(dict(bufferView=out.view(ids, {}), componentType=5125, type='SCALAR', count=len(pts)))
        prims.append(dict(attributes=dict(POSITION=len(out.j['accessors']) - 2), indices=len(out.j['accessors']) - 1, material=material))
    out.j['meshes'] = [dict(primitives=prims)]
    out.j['nodes'] = [dict(scale=[0.01] * 3, children=[1]), dict(mesh=0)]
    out.j['scenes'] = [dict(nodes=[0])]
    out.save(path)


def read_forest(path):
    j, b = glb_merge.read(path)
    faces = []
    for nd, m in tree_tops._walk(j):
        for prim in j['meshes'][nd['mesh']]['primitives']:
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in tree_tops._corners(j, b, prim['attributes']['POSITION'])]
            idx = [v[0] for v in tree_tops._corners(j, b, prim['indices'])]
            trunk = tree_tops.area_rules.is_trunk_material(j['materials'][prim['material']]['name'])
            faces += [((pos[idx[k]], pos[idx[k + 1]], pos[idx[k + 2]]), trunk) for k in range(0, len(idx), 3)]
    return faces


def test_the_written_file_has_every_tree_closed_and_the_slim_one_untouched(tmp_path):
    path = str(tmp_path / 'forest.glb')
    write_forest(path, forest())
    before = read_forest(path)
    assert tree_tops.apply_glb(path, FM, GROUND, log=lambda *_: None) == 3
    trees = tree_tops._trees(read_forest(path))
    assert len(trees) == 4
    for tree in trees:
        assert tree_tops.closed(tree['trunk'], tree['leaves']), tree['axis']
    slim = [f for f in before if tree_tops.math.hypot(f[0][0][0] - 3, f[0][0][2] - 1) <= 1.0]
    after = read_forest(path)
    assert slim and all(any(all(math.dist(p, q) < 1e-3 for p, q in zip(f[0], g[0])) for g in after) for f in slim)
    assert tree_tops.apply_glb(path, FM, GROUND, log=lambda *_: None) == 0, 'a closed forest is left as it is'


def test_only_a_trees_wood_is_cut_and_never_a_fence_of_wood(tmp_path):
    """From test_tall_trunk_cut: a thing of a wood material that is no tree is left alone, however tall it stands."""
    path = str(tmp_path / 'fence.glb')
    write_forest(path, [dict(trunk=box_trunk(0, 0, 9.0), leaves=side_fan(0, 0, 3.0))])
    j, b = glb_merge.read(path)
    j['materials'][0]['name'], j['materials'][1]['name'] = 'fence_wood01', 'sign_board'
    tree_tops._save(path, j, bytearray(b))
    before = open(path, 'rb').read()
    assert tree_tops.apply_glb(path, FM, GROUND, log=lambda *_: None) == 0
    assert open(path, 'rb').read() == before


def test_the_old_trunk_rules_are_gone():
    import area_rules
    for name in ('tall_trunk_plan', 'tall_trunk_cut', 'fill_cut', 'bare_trunk', 'CROWNLESS_TOP'):
        assert not hasattr(area_rules, name), name


def test_the_importer_runs_the_tree_step_on_the_maps_scenes_and_on_each_fills_copy():
    """From test_fill_trunks: the copy a fill plants ends as the map's own trees do."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    scenes = "for e in entries_out:\n            made_path = os.path.join(out, os.path.basename(e['path']))\n            if tree_tops.apply_glb(made_path, "
    assert 'tree_tops.apply_glb(tmp, ' in src and scenes in src


def test_a_forests_grass_cards_fence_and_plants_are_no_trunk_and_no_leaf():
    """Review of #1702, 3: the scene's names are "material|picture"; the material half `shadowtable` made trunks of grass and crowns of fence."""
    for name in ('shadowtable02_t1|grass08_1_com', 'shadowtable01_t6|roadfence02_com', 'shadowtable01_t1|plant01_forest', 'shadowtable01_t4|plant11_forest'):
        assert tree_tops.part(name) is None, name
    for name in ('shadowtable01_t|wood01_forest', 'shadowtable01_t2|miki01_com', 'shadowtable02_t|floor01_forest'):
        assert tree_tops.part(name) == 'trunk', name
    for name in ('shadowtable01_t3|leaf02_forest', 'shadowtable01_t5|tree08_com'):
        assert tree_tops.part(name) == 'leaf', name


def test_nothing_under_a_persons_height_is_cut_or_crowned():
    low = [dict(trunk=box_trunk(0, 0, 0.82), leaves=side_fan(0, 0, 0.6)), dict(trunk=box_trunk(3, 3, 9.0), leaves=side_fan(3, 3, 3.0))]
    plan = tree_tops.plan(low, FM, GROUND)
    assert plan[0] is None and plan[1] and plan[1]['cut'] > tree_tops.LEAST_HEIGHT, plan


def test_a_scene_of_thousands_of_crown_triangles_reads_each_list_once(tmp_path, monkeypatch):
    """Review of #1702, 7: every list was read again for every triangle of every crown copy (15 minutes on the forest without ending)."""
    path = str(tmp_path / 'f.glb')
    write_forest(path, forest())
    real, seen = tree_tops.glb_merge.accessor_values, []
    monkeypatch.setattr(tree_tops.glb_merge, 'accessor_values', lambda j, b, i: seen.append(i) or real(j, b, i))
    assert tree_tops.apply_glb(path, FM, GROUND, log=lambda *a: None)
    assert len(seen) == len(set(seen)), '%d reads of %d lists' % (len(seen), len(set(seen)))


def test_berry_forest_s_leaves_take_firereds_yellow_and_the_grass_stays(tmp_path):
    """berry-yellow-trees (BUG-939325a5): FireRed's Berry Forest trees are yellow; Let's Go's forest trees are green."""
    import io

    from PIL import Image

    import gf2glb
    import glb_merge
    import mips
    import stand_in
    paths = {}
    for name, colour in (('tree08_01', (60, 110, 50)), ('grass06_com', (70, 140, 60))):
        paths[name] = str(tmp_path / (name + '.png'))
        im = Image.new('RGBA', (8, 8), colour + (255,))
        im.paste(tuple(c // 2 for c in colour) + (255,), (0, 0, 8, 4))
        im.save(paths[name])
    g = gf2glb.GLB()
    for name, png in paths.items():
        material = g.material('shadowtable01_t|' + name, png, False, False)
        prim = dict(attributes=dict(POSITION=g.acc([(0, 0, 0), (1, 0, 0), (0, 0, 1)], 'VEC3', minmax=True)), indices=g.acc([0, 1, 2], 'SCALAR', comp=5125, target=34963),
                    material=material)
        g.j['meshes'].append(dict(name=name, primitives=[prim]))
        g.j['nodes'].append(dict(name=name, mesh=len(g.j['meshes']) - 1))
    g.j['scenes'][0]['nodes'] = list(range(len(g.j['nodes'])))
    path = str(tmp_path / 'forest.glb')
    g.save(path)

    def mean(mesh):
        j, b = glb_merge.read(path)
        prim = next(m for m in j['meshes'] if m['name'] == mesh)['primitives'][0]
        image = j['images'][j['textures'][j['materials'][prim['material']]['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]
        view = j['bufferViews'][image['bufferView']]
        out = tmp_path / 'probe'
        out.write_bytes(b[view.get('byteOffset', 0):view.get('byteOffset', 0) + view['byteLength']])
        return stand_in.mean_colour(str(out))
    grass = mean('grass06_com')
    assert tree_tops.recolour(path, 'viridian_forest') == 0 and stand_in.colour_far(mean('tree08_01'), (222, 213, 98)) > 100
    assert tree_tops.recolour(path, 'berry_forest') == 1
    assert stand_in.colour_far(mean('tree08_01'), tree_tops.CROWN_COLOURS['berry_forest']) <= 3
    assert stand_in.colour_far(mean('grass06_com'), grass) <= 1
    assert tree_tops.recolour(path, 'berry_forest') == 0      # once is enough
