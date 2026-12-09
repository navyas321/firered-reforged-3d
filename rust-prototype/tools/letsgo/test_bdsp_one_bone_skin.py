"""A mesh with one bone index per vertex and no bone weights: each vertex is held whole by the bone its index names (bdsp_unity.one_bone_skin).

The check over the real HERACROSS (pm0214) needs your own Brilliant Diamond RomFS (FIRERED_BD_ROMFS: the folder holding Data\\StreamingAssets)
and is skipped without it. Its nine renderers with no bone weights: the four wing pieces (LWingA/B, RWingA/B, one feeler-C bone each), their
four (Depth) copies (left out by their material, BD-8) and BodyBSkin (bone 0 LFeelerB for its left half, bone 1 RFeelerB for its right).

usage: python -m pytest tools/letsgo/test_bdsp_one_bone_skin.py
"""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROMFS = os.environ.get('FIRERED_BD_ROMFS', '')


def test_each_vertex_is_held_whole_by_the_bone_its_index_names():
    import bdsp_unity as bu
    joints, weights = bu.one_bone_skin('BodyBSkin', [(1,), (0,), (1,)], 2)
    assert joints == [(1, 0, 0, 0), (0, 0, 0, 0), (1, 0, 0, 0)]
    assert weights == [(1.0, 0.0, 0.0, 0.0)] * 3


def test_two_indices_without_weights_or_an_index_past_the_bones_is_an_error():
    import bdsp_unity as bu
    with pytest.raises(ValueError, match='vertex 1 names 2 bones and the mesh holds no bone weights'):
        bu.one_bone_skin('BodyBSkin', [(1,), (0, 1)], 2)
    with pytest.raises(ValueError, match='vertex 0 names bone 2 of 2'):
        bu.one_bone_skin('BodyBSkin', [(2,)], 2)


def test_heracross_reads_with_its_wings_and_feelers_on_their_own_bones():
    if not ROMFS:
        pytest.skip('FIRERED_BD_ROMFS is not set')
    import bdsp_unity as bu
    row = next(r for r in bu.read_catalog(ROMFS) if r['AssetBundleName'] == 'pm0214_00_00')
    sk, meshes, materials, chosen, report = bu.read_kind(ROMFS, row)
    by = {m['name']: m for m in meshes}
    for name in ('pm0214_00_00_LWingASkin', 'pm0214_00_00_LWingBSkin', 'pm0214_00_00_RWingASkin', 'pm0214_00_00_RWingBSkin'):
        assert by[name]['joints'] == [(0, 0, 0, 0)] * 19, name
        assert by[name]['weights'] == [(1.0, 0.0, 0.0, 0.0)] * 19, name
    feelers = by['pm0214_00_00_BodyBSkin']
    assert len(feelers['joints']) == 406
    assert feelers['weights'] == [(1.0, 0.0, 0.0, 0.0)] * 406
    # glTF's x is Unity's turned (bdsp_reader.convert_vertex: x -> -x), so Unity's left half (LFeelerB's) is glTF x > 0. Every vertex on
    # bone 0 lies on that side; every vertex on the other side (glTF x < 0, 192 of them) is on bone 1; bone 1's other 11 sit on the middle line.
    on0 = [p for j, p in zip(feelers['joints'], feelers['pos']) if j == (0, 0, 0, 0)]
    on1 = [p for j, p in zip(feelers['joints'], feelers['pos']) if j == (1, 0, 0, 0)]
    assert (len(on0), len(on1)) == (203, 203)
    assert all(p[0] > 0 for p in on0)
    assert sorted({j for j, p in zip(feelers['joints'], feelers['pos']) if p[0] < 0}) == [(1, 0, 0, 0)]
    assert sum(1 for p in on1 if p[0] < 0) == 192
    # The (Depth) copies draw nothing (MitakeDepthOnly, no colour picture): no mesh of theirs is written.
    assert sorted(n for n in by if n.endswith('(Depth)')) == []
    assert sorted(d['renderer'] for d in report['materials'] if d['material'] == 'MitakeDepthOnly') == [
        'pm0214_00_00_LWingASkin(Depth)', 'pm0214_00_00_LWingBSkin(Depth)', 'pm0214_00_00_RWingASkin(Depth)', 'pm0214_00_00_RWingBSkin(Depth)']
