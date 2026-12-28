"""An effect model's first picture is laid as many times across as its material says (`Tex01ScaleU`, `Tex01ScaleV`)."""
import char2glb


def test_the_first_pictures_repeat_is_taken_where_that_picture_is_the_one_drawn():
    mat = {'shader': 'FxDefault01', 'switches': {'Tex01Enable': True}, 'values': {'Tex01ScaleU': 3.0, 'Tex01ScaleV': 2.5}}
    assert char2glb.fx_tile(mat, True) == (3.0, 2.5)
    assert char2glb.fx_tile(mat, False) is None, 'another picture, or one colour'
    assert char2glb.fx_tile(dict(mat, values={'Tex01ScaleU': 3.0, 'Tex01UvIndex': 1}), True) is None, "the mesh's second coordinates are not read"
    assert char2glb.fx_tile(dict(mat, values={}), True) is None
    assert char2glb.fx_tile(dict(mat, shader='PokeBody'), True) is None
