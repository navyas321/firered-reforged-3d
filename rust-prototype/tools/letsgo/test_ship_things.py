"""The boats of the made world: Let's Go's one ship (the hull of the S.S. ANNE's leaving), made as two things: the liner the two screens
show, bow west as FireRed's ship sails, and the SEAGALLOP, half as long, with its bow where a model's front is (+z), so the object that
moves by script turns as it walks."""
import glob
import json
import math
import os
import re

import pytest

import import_letsgo_things as things

# The model's own frame: 200 long on x (the bow at -x), 40 wide on z, off its origin.
CORNERS = [(100.0, -5.0, 30.0), (300.0, 60.0, 70.0), (100.0, 0.0, 70.0)]


def made(monkeypatch, name):
    seen = {}
    monkeypatch.setattr(things.gfbmdl, 'load', lambda d: {'meshes': [None], 'groups': []})
    monkeypatch.setattr(things, 'decode_vertices', lambda mesh: (3, [CORNERS]))
    monkeypatch.setattr(things.gf2glb, 'convert', lambda src, texdir, out, **kw: seen.update(kw, src=src))
    length, yaw, sink = next((l, y, s) for n, l, y, s in things.SHIPS if n == name)
    info = things.ship_model(__file__, 'textures', 'out.glb', length, yaw, sink)
    return seen, info


def world(seen, point):
    """Where `point` of the model lands: place (turn, then move) inside root (scale), in cells."""
    (px, py, pz), yaw = seen['place']
    x, y, z = point
    tx, tz, scale = seen['root']
    turned = (x * math.cos(yaw) + z * math.sin(yaw), y, -x * math.sin(yaw) + z * math.cos(yaw))
    return (tx + scale * (turned[0] + px), scale * (turned[1] + py), tz + scale * (turned[2] + pz))


def test_the_ferry_is_four_cells_long_its_bow_at_the_front_and_its_middle_on_its_cell(monkeypatch):
    seen, info = made(monkeypatch, 'ferry')
    bow, stern = world(seen, (100.0, 0.0, 50.0)), world(seen, (300.0, 0.0, 50.0))
    # 0.12, not 0.3 (BUG-5e1a7b96): the lowest row of portholes is 0.22 up the model, and a waterline over it read as a ship sinking
    assert bow == pytest.approx((0.0, -0.12, 2.0), abs=1e-6), "the bow at +z, the water line under the lowest portholes"
    assert stern == pytest.approx((0.0, -0.12, -2.0), abs=1e-6)
    assert max(info['size']) == pytest.approx(4.0)


def test_the_liner_is_eight_cells_long_its_bow_west(monkeypatch):
    seen, info = made(monkeypatch, 'liner')
    assert world(seen, (100.0, 0.0, 50.0)) == pytest.approx((-4.0, 0.0, 0.0), abs=1e-6)
    assert world(seen, (300.0, 0.0, 50.0)) == pytest.approx((4.0, 0.0, 0.0), abs=1e-6)
    assert max(info['size']) == pytest.approx(8.0)


def test_the_ferry_s_water_line_is_under_its_lowest_porthole():
    """One model stands at every harbour and at Cinnabar: its root on the water, so its line alone says whether the portholes are over it
    (BUG-5e1a7b96: at 0.3 up the model, over the lowest row, she read as sinking). The lowest porthole of Let's Go's hull is 0.22 cells up."""
    sink = next(s for n, _, _, s in things.SHIPS if n == 'ferry')
    assert 0 < -sink < 0.22 - 0.05, "the line a hand under the portholes, the hull's foot in the water"


def test_the_game_asks_for_the_models_the_maker_makes():
    """The two screens' ship and the SEAGALLOP's boat are named by the keys the maker writes them under."""
    def named(source, name):
        with open(os.path.join(things.ROOT, 'src', source), encoding='utf-8') as f:
            return re.search(name + r': &str = "([^"]+)"', f.read()).group(1)
    assert named('ss_anne_screen.rs', 'LETS_GO_SHIP') == things.model_key('liner')
    assert named('people_models.rs', 'BOAT_KEY') == things.model_key('ferry')


def unrowed(names, rows):
    """The things of `names` no row of the people's recipes names: Setup on an update has no reason to make them."""
    said = ' '.join(r.get('changes', '').lower() for r in rows)
    return [n for n, word in names if word not in said]


def test_each_thing_a_place_names_is_made_by_the_people_s_stage_and_has_a_row_in_its_recipes():
    tools = os.path.dirname(os.path.abspath(things.__file__))
    with open(things.TABLE, encoding='utf8') as f:
        table = json.load(f)
    named = sorted({r['object'] for r in table['kinds'].values() if r.get('object')})
    exhibits = [r['name'] for r in table['exhibits'].values()]
    assert set(named) <= {n for n, _ in things.THINGS} | {s[0] for s in things.SHIPS}
    recipes = os.path.join(tools, '..', '..', '..', 'installer', 'recipes', 'letsgo_people')
    rows = [json.load(open(p, encoding='utf8')) for p in glob.glob(os.path.join(recipes, '*.json')) if not p.endswith('_group.json')]
    words = {'ferry': 'boat', 'fossil': 'fossil', 'amber': 'amber'}
    wanted = [(n, words.get(n, n)) for n in named] + [(n, 'exhibits') for n in exhibits]
    assert exhibits and not unrowed(wanted, rows), unrowed(wanted, rows)
    assert unrowed([('kite', 'kite')], rows) == ['kite']
    with open(os.path.join(recipes, '_group.json'), encoding='utf8') as f:
        assert 'import_letsgo_trainers.py' in json.load(f)['stages']
    with open(os.path.join(tools, 'import_letsgo_trainers.py'), encoding='utf8') as f:
        assert 'import_letsgo_things.main(romfs)' in f.read()


def test_the_ship_is_made_to_take_let_s_go_s_object_shading(monkeypatch):
    seen, _ = made(monkeypatch, 'liner')
    assert seen['shade'] is True


def material(shader, **said):
    """A source material of one still picture, its ramps named as Let's Go's files name them."""
    return dict(name=shader, shader=shader, maps=[('Texture01', 0), ('ShadowToonTable', 1), ('lightToonTable', 2)],
                switches=said.get('switches', {}), values=dict(Shadow_Min=0.0), colors=said.get('colors', {}))


def converted(tmp_path, monkeypatch, mats, **how):
    """The converter run to its end on a made-up model of one triangle a material: the made file's materials."""
    from PIL import Image
    for name in ('white', 'ramp', 'light'):
        Image.new('RGBA', (4, 4), (255, 255, 255, 255)).save(tmp_path / (name + '.png'))
    tri = [(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (0.0, 0.0, 100.0)]
    model = dict(textures=['white', 'ramp', 'light'], materials=mats, bones=[dict(name='hull', parent=-1, trans=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1))],
                 groups=[dict(mesh=i, material=i, bone=0) for i in range(len(mats))], meshes=[dict(attrs=[], data=b'', polys=[dict(material=i, faces=[0, 1, 2])]) for i in range(len(mats))])
    monkeypatch.setattr(things.gf2glb.gfbmdl, 'load', lambda d: model)
    monkeypatch.setattr(things.gf2glb, 'decode_vertices', lambda mesh: (3, {0: tri, 1: [(0.0, 1.0, 0.0)] * 3, 3: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]}))
    source = tmp_path / 'in.gfbmdl'
    source.write_bytes(b'x')
    out = tmp_path / 'out.glb'
    things.gf2glb.convert(str(source), str(tmp_path), str(out), **how)
    raw = out.read_bytes()
    said = json.loads(raw[20:20 + int.from_bytes(raw[12:16], 'little')])
    return {m['name'].split('|')[0]: m for m in said['materials']}


def test_a_thing_s_faces_turned_from_the_light_take_the_material_s_own_shade_colour(tmp_path, monkeypatch):
    """The S.S. ANNE's side turned from the light was lit by nothing but the sky's ambient, near black, where Let's Go's program gives it
    the picture times the material's Shadow_Color."""
    hull = material('FieldObjectShader_Emission', switches=dict(LightDir_Hilight=True, AutoShadow=False),
                    colors=dict(Shadow_Color=[0.128, 0.258, 0.271], lightColor=[0.9, 0.9, 0.9]))
    lamp = material('FieldObjectShader_Emission', colors=dict(EmissionColor=[1.0, 0.9, 0.5]))
    deck = material('FieldObjectShader', switches=dict(AutoShadow=True), colors=dict(Shadow_Color=[0.23, 0.36, 0.39], ShadowColor=[0.2, 0.3, 0.4]))
    hull['name'], lamp['name'], deck['name'] = 'hull', 'lamp', 'deck'
    mats = converted(tmp_path, monkeypatch, [hull, lamp, deck], shade=True)
    lg = mats['hull']['extras']['lg']
    assert (lg['toon'], lg['tint'], lg['deep_color'], lg['shadow']) == (1, 1, [0.9, 0.9, 0.9], [0.128, 0.258, 0.271])
    assert lg['tex'][3] >= 0 and lg['tex'][4] >= 0 and lg['tex'][3] != lg['tex'][0], "the shade ramp and the light ramp, in their slots"
    assert 'toon' not in mats['lamp']['extras']['lg'], "a glowing lamp keeps the lighting that draws its glow"
    assert mats['deck']['extras']['lg_world']['switches']['AutoShadow'] is True, "and AutoShadow where the material says so"
    plain = converted(tmp_path, monkeypatch, [hull])['hull']['extras']
    assert 'toon' not in plain['lg'] and 'lg_world' not in plain, "no other made file changes"
