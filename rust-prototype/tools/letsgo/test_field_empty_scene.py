"""An emptied scene file is not listed (find-tour-route18-4-never-fitted)."""
import os
import tempfile
import import_letsgo_field as f


def test_an_emptied_scene_is_removed_and_a_kept_one_stays():
    with tempfile.TemporaryDirectory() as d:
        gone = os.path.join(d, 'route18_4.glb')
        kept = os.path.join(d, 'route18_5.glb')
        open(gone, 'wb').write(b'x')
        open(kept, 'wb').write(b'x')
        assert f.without_meshes(gone, dict(meshes=0, materials=0, images=0, skipped=[])) is True
        assert not os.path.exists(gone)
        assert f.without_meshes(kept, dict(meshes=2, materials=1, images=0, skipped=[])) is False
        assert os.path.exists(kept)
