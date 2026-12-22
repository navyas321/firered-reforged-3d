"""BUG-2cf6cddb (C4): one wall maker for a Sevii island and a Sevii cave (import_letsgo_field.sevii_wall_faces / sevii_wall_pictures).
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_sevii_wall_maker.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
import stand_in  # noqa: E402
import test_cliff_mesh as tc  # noqa: E402

LOOKS = dict(floor='f', wall='m', top='t', wall_height=2.9, wall2='m2', ledge='l')


def cave(n=7):
    fm = dict(id='m', tiles=['.' * n for _ in range(n)], connections=[], warps=[], props=[], behaviors=[0] * (n * n), cells=[0] * (n * n))
    cells = {(x, z) for x in range(2, 5) for z in range(2, 5)}
    return fm, (lambda x, z: (x, z) in cells), cells


def _planes(tris):
    """how many different planes (by facing x or z) the walls' triangles lie in"""
    return len({(round(t[0][0], 2) if abs(t[0][0] - t[1][0]) < 1e-6 and abs(t[0][0] - t[2][0]) < 1e-6 else None) for t in tris})


def test_a_cave_takes_the_donors_cliff_pieces_with_relief_and_a_donor_without_them_takes_terraces(monkeypatch):
    fm, is_wall, cells = cave()
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: tc.donor())
    made, meshes = f.sevii_wall_faces('m', fm, lambda x, z: 0.0, dict(LOOKS), is_wall, 'donor.glb')
    tris = [t for ts in meshes.values() for t in ts]
    assert tris, 'a cave with a donor that has cliff pieces is made of those pieces, not of one flat face per side'
    assert len({round(v[0], 3) for t, _ in tris for v in t}) > 6, 'the sides have relief: their triangles do not lie in one plane'
    assert made['floor'] and made.get('top'), 'the floor and the lids are made_faces'
    # a donor with no cliff piece: the terraces, no error
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: [])
    looks = dict(LOOKS, band_height=0.95)
    made2, meshes2 = f.sevii_wall_faces('m', fm, lambda x, z: 0.0, looks, is_wall, 'donor.glb')
    assert meshes2 == {} and made2['wall'] and made2.get('wall2') is not None
    # to its end (R3): the pictures are named for what was made
    faces_out, pictures, rates = {'floor': made2['floor']}, {}, {}
    monkeypatch.setattr(stand_in, 'material_picture', lambda path, mat, dest: dest)
    monkeypatch.setattr(stand_in, 'picture_rate', lambda faces, mat: 1.0)
    monkeypatch.setattr(stand_in, 'named_picture', lambda path, mat, dest: dest)
    assert f.sevii_wall_pictures(made2, meshes2, looks, 'donor.glb', [], 'w', 'a_b', faces_out, pictures, rates) == {}
    assert faces_out['wall'] and set(pictures) >= {'wall', 'top'} and set(rates) == set(pictures)


def test_a_ladder_shaft_reaches_made_faces_through_the_one_maker(monkeypatch):
    fm, is_wall, _ = cave()
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: [])
    made_a, _ = f.sevii_wall_faces('m', fm, lambda x, z: 0.0, dict(LOOKS, band_height=0.95), is_wall, 'd.glb')
    made_b, _ = f.sevii_wall_faces('m', fm, lambda x, z: 0.0, dict(LOOKS, band_height=0.95), is_wall, 'd.glb', shafts={(0, 0)})
    assert made_b != made_a, 'the shafts reach made_faces through the one maker'


def test_a_caves_lids_wear_the_donors_ceiling_where_it_has_one_and_its_walked_cells_have_none(monkeypatch):
    # Q2 (BUG-2cf6cddb): no ceiling over the cells one walks on (the lids are the blocked cells' only); those lids wear the donor's tenjo picture where it draws one.
    tri = ((0.0, 3.0, 0.0), (1.0, 3.0, 0.0), (0.0, 3.0, 1.0))
    assert stand_in.ceiling_material([('floor01_x', tri), ('tenjo01_com', tri), ('tenjo02_com', tri), ('tenjo02_com', tri)]) == 'tenjo02_com'
    assert stand_in.ceiling_material([('floor01_x', tri)]) is None
    monkeypatch.setattr(stand_in, 'material_picture', lambda path, mat, dest: 'picture of ' + mat)
    monkeypatch.setattr(stand_in, 'picture_rate', lambda faces, mat: 2.0)
    pictures, rates = {'top': 'cliff top'}, {'top': 1.0}
    f.sevii_ceiling_lids({'floor': [1], 'top': [1]}, pictures, rates, 'tenjo02_com', 'd.glb', [], 'x.png')
    assert (pictures['top'], rates['top']) == ('picture of tenjo02_com', 2.0)
    pictures, rates = {'top': 'cliff top'}, {'top': 1.0}
    f.sevii_ceiling_lids({'floor': [1], 'top': [1]}, pictures, rates, None, 'd.glb', [], 'x.png')
    assert pictures['top'] == 'cliff top', 'a donor with no ceiling keeps the cliff top'
    # the lids are the blocked cells' (the walked cells' floor is not roofed): none is centred over a walked cell
    fm, is_wall, cells = cave()
    monkeypatch.undo()
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: [])
    made, _ = f.sevii_wall_faces('m', fm, lambda x, z: 0.0, dict(LOOKS, band_height=0.95), is_wall, 'd.glb')
    assert made['top']
    assert all(1.0 < v[0] < 5.6 and 1.0 < v[2] < 5.6 for q in made['top'] for v in q), 'no lid reaches the walked ground away from the blocked block'
