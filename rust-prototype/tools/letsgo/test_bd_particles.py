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


def test_a_mesh_particle_keeps_its_points_colours():
    pos, uv, tris = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)], [(0, 1, 2)]
    # the sun's dome: white points, its rim's alpha nothing (Unity keeps them in bytes)
    mesh = bd_particles.mesh_of(pos, uv, tris, [(255, 255, 255, 0), (255, 255, 255, 255), (255, 0, 0, 51)])
    assert mesh['alpha'] == [0.0, 1.0, 0.2]
    assert mesh['colour'] == [[1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 0.0, 0.0]]
    # shares of one, as some files keep them
    assert bd_particles.mesh_of(pos, uv, tris, [(1.0, 1.0, 1.0, 0.5)] * 3)['alpha'] == [0.5] * 3
    # whole everywhere, or no colours at all: the made mesh says neither
    for none in ([(255, 255, 255, 255)] * 3, None, []):
        got = bd_particles.mesh_of(pos, uv, tris, none)
        assert 'alpha' not in got and 'colour' not in got


def test_a_renderer_says_how_its_mesh_stands():
    def said(**renderer):
        e = {'unread': set()}
        bd_particles.renderer_said(e, dict({'m_RenderMode': 4}, **renderer))
        return e.get('stands')

    assert said(m_RenderAlignment=0) == 'view'
    # in the world or by its own transform: as before. A billboard faces the view by itself.
    assert said(m_RenderAlignment=1) is None and said(m_RenderAlignment=2) is None and said() is None
    assert said(m_RenderMode=0, m_RenderAlignment=0) is None


def test_a_mesh_part_shaped_by_a_flow_map_or_a_mask_is_left_out_with_a_line(monkeypatch, capsys):
    """Such pictures only shape each other, and a mesh here is drawn with one: a mask drawn as the colour lays black teeth on the fall."""
    from types import SimpleNamespace
    import bdsp_unity
    go = lambda n: {'m_PathID': n}
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n))] for i, n in enumerate(('x_n', 'y_mask_01', 'z_m'))]
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='base')), obj(3, dict(m_Name='splash'))], 'Transform': [],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go(2), m_RenderMode=4, m_Materials=['worn'])), obj(13, dict(m_GameObject=go(3), m_RenderMode=0, m_Materials=[]))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go(2))), obj(23, dict(m_GameObject=go(3)))]}
    worn = obj(30, dict(m_SavedProperties=dict(m_TexEnvs=envs)))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            return worn if pointer == 'worn' else SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name']))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    assert [e['name'] for e in bd_particles.field(b'prefab')] == ['splash']
    assert capsys.readouterr().out == 'world: the fall part base is shaped by a flow map or a mask: left out\n'
