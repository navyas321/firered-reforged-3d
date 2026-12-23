"""BUG-f9134e5a: a cave's gate stands over the walked cells before the way out, and its flat top, which Let's Go hides in its own rock, showed as grey
straight-edged sheets on the floor. Made-up cells and a made-up gate: no model, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import gf2glb  # noqa: E402
import world_fit  # noqa: E402


def test_a_caves_gate_keeps_no_flat_top_over_the_cells_he_walks(tmp_path):
    g = gf2glb.GLB()
    mi = g.material('m', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    lid = [(1.0, 2.8, 1.0), (1.8, 2.8, 1.0), (1.0, 2.8, 1.8)]          # flat and high, over the walked cell (1,1)
    rock = [(3.0, 2.8, 1.0), (3.8, 2.8, 1.0), (3.0, 2.8, 1.8)]         # flat and high, over rock
    step = [(1.0, 0.1, 1.0), (1.8, 0.1, 1.0), (1.0, 0.1, 1.8)]         # flat at the foot: the gate's sill
    post = [(1.0, 0.0, 1.0), (1.0, 2.8, 1.0), (1.0, 2.8, 1.8)]         # upright
    pos = lid + rock + step + post
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(list(range(12)), 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='combldg_cave_gate01', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'g.glb')
    g.save(path)
    fm = dict(tiles=['XXXXX', 'X.XXX', 'XXXXX'])
    assert hr.drop_gate_lid(path, fm) == 1
    left = [t for _, _, t in world_fit.glb_triangles(path, materials=True) if len({tuple(v) for v in t}) == 3]
    flat_high = [t for t in left if {round(v[1], 1) for v in t} == {2.8}]
    assert len(left) == 3 and len(flat_high) == 1 and min(v[0] for v in flat_high[0]) == 3.0, left
    assert hr.drop_gate_lid(path, fm) == 0


def test_no_made_cliff_stands_on_the_cells_a_cave_gate_covers():
    """A made map: rock all round a doorway at (3, 2). The gate's triangles span x 2 to 4: its posts' cells (2, 2) and (4, 2) are no wall."""
    import gate_opening
    import import_letsgo_field as field
    fm = {'tiles': ['XXXXXXX', 'XXXXXXX', 'XXX.XXX', '.......'], 'behaviors': [0] * 28, 'cells': [0] * 28}
    tris = [((1.6, 0.0, 1.6), (4.4, 0.0, 1.6), (4.4, 2.0, 2.4))]
    built = field.sevii_built(fm, [], gate_opening.covered_cells(tris, fm['tiles']))
    assert {(2, 2), (4, 2)} <= built
    spared = field.sevii_spared(fm, built)
    assert not field.sevii_wall_cell(fm, 2, 2, built, spared) and not field.sevii_wall_cell(fm, 4, 2, built, spared)
    assert field.sevii_wall_cell(fm, 1, 0, built, spared), 'the cliff behind the gate stands'
