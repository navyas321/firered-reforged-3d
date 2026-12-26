"""A field effect's part takes a colour picture: a flow map (`_n`) holds how the other pictures move, red and green only, and drawn as
the colour it makes a yellow sheet."""
from moves import bd_particles


def _tree(*names):
    return dict(m_SavedProperties=dict(m_TexEnvs=[[slot, dict(m_Texture=dict(m_PathID=i + 1, name=name))] for i, (slot, name) in enumerate(names)]))


def test_a_flow_map_is_never_a_part_s_colour_picture():
    name = lambda env: env['m_Texture']['name']
    said = []
    tree = _tree(('_Texture0', 'fxpt_3_flow804_n'), ('_Texture1', 'fxpt_3_water01'))
    assert name(bd_particles.colour_env(tree, name, 'base', said.append)) == 'fxpt_3_water01' and not said
    tree = _tree(('_Texture1', 'fxpt_3_water01'), ('_Texture0', 'fxpt_3_water02'))
    assert name(bd_particles.colour_env(tree, name, 'base', said.append)) == 'fxpt_3_water02', 'its bound one, where that is a colour picture'
    assert bd_particles.colour_env(_tree(('_Texture0', 'fxpt_3_flow804_n')), name, 'wave', said.append) is None
    assert said == ['world: the fall part wave has a flow map alone: left out']


def _part(**over):
    from test_move_particles import system
    return bd_particles.emitter('made', system(), **over)


def test_an_emitter_says_its_renderers_order_number():
    """Unity draws the part with the lower number over (FLAME WHEEL's black band, -5, over its gold one)."""
    assert _part(renderer={'m_RenderMode': 0, 'm_SortingFudge': -5.0})['order'] == -5
    assert 'order' not in _part(renderer={'m_RenderMode': 0, 'm_SortingFudge': 0.0})


def _material(**colours):
    return {'m_SavedProperties': {'m_Floats': [['_DestColor', 10.0]],
                                  'm_Colors': [[k, dict(zip('rgba', v))] for k, v in colours.items()]}}


def test_a_picture_power_among_the_materials_colours_is_read():
    """The file keeps `_TexRgbPowRef` among the colours, its first number the one that counts."""
    e = _part(material=bd_particles.numbers_of(_material(_TexRgbPowRef=(2.0, 1.0, 1.0, 0.0))))
    assert e['picture_power'] == 2.0
    assert 'picture_power' not in _part(material=bd_particles.numbers_of(_material(_TexRgbPowRef=(1.0, 1.0, 1.0, 0.0))))


def test_a_scroll_among_the_materials_colours_is_said():
    assert 'picture scroll' in _part(material=bd_particles.numbers_of(_material(_UvScroll1=(0.5, 0.0, 0.0, 0.0))))['unread']
