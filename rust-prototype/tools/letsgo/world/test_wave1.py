"""Wave 1's things on a made-up zone each: what the made model carries for the game to draw them (reports: wave1-maker). No Let's Go data."""
from test_make_zone import draws


def material(tmp_path, shader, maps, **kw):
    j, _ = draws(tmp_path, shader, [(slot, 'p%d' % k) for k, slot in enumerate(maps)], **kw)
    (m,) = j['materials']
    return j, m, [None if t < 0 else j['images'][j['textures'][t]['source']]['name'] for t in m['extras']['lg']['tex']]


def test_water_carries_its_four_wave_pictures_its_normal_map_and_its_scroll(tmp_path):
    maps = ['WaterNetTex01', 'WaterNetTex02', 'WaterLightTex01', 'sky_tex', 'NormalMap']
    j, m, slots = material(tmp_path, 'FieldWaterShader01', maps, values={'tex01_U': 0.5, 'tex02_V': -0.25})
    lg = m['extras']['lg']
    assert lg['kind'] == 5 and slots == ['p0', 'p1', 'p2', 'p3', 'p4', None] and lg['scroll'][:4] == [0.5, 0.0, 0.0, -0.25]
    assert 'normalTexture' not in m      # the water shader reads its own


def test_the_waves_at_a_shore_are_their_own_kind(tmp_path):
    _, m, slots = material(tmp_path, 'FieldWaterShader02', ['Texture01', 'Texture02'])
    assert m['extras']['lg']['kind'] == 6 and slots[:2] == ['p0', 'p1']


def test_ice_is_a_room_s_own_picture(tmp_path):
    j, m, _ = material(tmp_path, 'FieldObjectShader_room', ['Texture01'])
    assert j['images'][j['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name'] == 'p0'


def test_tall_grass_says_its_shader_by_which_the_game_sways_it(tmp_path):
    _, m, _ = material(tmp_path, 'FieldEncGrassShader01', ['Texture01'], switches={'DiscardEnable': True})
    assert m['extras']['lg']['shader'] == 'FieldEncGrassShader01' and m['alphaMode'] == 'MASK' and m['doubleSided']


def test_a_cave_wall_lists_its_side_soil_blend_and_border_pictures(tmp_path):
    _, m, slots = material(tmp_path, 'FieldRockShader', ['GroundTex01', 'GroundTex02', 'Rock_tex', 'BlendTex', 'BorderTex'], up=0.0)
    assert m['extras']['lg']['kind'] == 2 and slots == ['p0', 'p1', 'p2', None, 'p3', 'p4']


def test_a_window_keeps_every_setting_for_the_material_code(tmp_path):
    _, m, _ = material(tmp_path, 'FieldWindowShader', ['Texture01', 'EmissionMap'], values={'Emissive_Intensity': 2.0}, switches={'EmissionMap': True})
    held = m['extras']['lg_world']
    assert held['values']['Emissive_Intensity'] == 2.0 and [x['slot'] for x in held['maps']] == ['Texture01', 'EmissionMap'] and held['maps'][1]['texture'] >= 0


def test_water_with_its_two_colours_says_to_draw_in_them(tmp_path):
    j, _ = draws(tmp_path, 'FieldWaterShader01', [('WaterNetTex01', 'n')], colors={'Base_Color1': (0.0, 0.2, 0.9, 1.0), 'Base_Color2': (0.0, 0.3, 1.0, 1.0)})
    lg = j['materials'][0]['extras']['lg']
    assert lg['water_own'] == 1 and lg['deep_color'][:3] == [0.0, 0.2, 0.9] and lg['base_color'][:3] == [0.0, 0.3, 1.0]
    assert 'water_own' not in draws(tmp_path, 'FieldWaterShader01', [('WaterNetTex01', 'n')])[0]['materials'][0]['extras']['lg']
