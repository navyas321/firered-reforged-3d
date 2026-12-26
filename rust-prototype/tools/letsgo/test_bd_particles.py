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
